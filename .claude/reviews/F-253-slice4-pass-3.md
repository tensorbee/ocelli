F-253 slice 4 pass 3: 1 defect, 2 smells, 4 nitpicks.

This pass reviews fix round 2, ec861da2 (`git diff HEAD^ HEAD`). It is checked against pass 2 and the "Lead rulings after slice 4 review pass 2, 2026-12-01" section of the plan. Scratch is in `.claude/scratch/glm/rev-253-s4-p3` (`battery.sh`, `mut.py`, `probe_plane.rs`, the logs).

## Checks run on the tree under review

`crates/ocelli-wasm/pkg` was deleted before the build, so the main wasm figure below comes from this tree.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 220 passed, 20 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter) | exit 0, 20 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` (volume-worker) | exit 0 |
| `bin/ocelli.sh gate gpu` | exit 0, the volume arm ran 20 rows |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0 |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0, fresh `pkg/` |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Main 2,229,038 (baseline 2,207,285, ceiling 2,317,649). Volume 4,399,355 (baseline 4,364,767, ceiling 4,583,005) |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` | exit 0 |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs` (bounded 600 s) | exit 0, and no viewer process was left running |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root. No added line has an `as` cast or `unsafe`. The wgpu calls were checked against wgpu 30.0.1 in the registry:
- `Texture::create_view` is at `api/texture.rs:107`, and `TextureView` has only `texture`, `as_webgpu` and `as_custom`, so pass 2's D1 is fixed correctly.
- `Device::create_texture` is at `api/device.rs:294`, and the D2 row's `TextureDescriptor` carries the eight fields.

## Mutations and probes, each restored with `git checkout` of that file only

| # | Mutation or probe | Result |
|---|---|---|
| M1 | `commit_plane_drawn` also clears `slab_stamp` | red, the replacement sagittal/axial row and `a_slab_then_a_plane_...` |
| M3 | `prepare_plane_draw` reads `needs_chain` as false | **red** (it was green in pass 2), the D1 window row |
| MD2 | `draw_slab_order` applies `set_view` before `show_slab` | red, `a_refused_slab_request_leaves_the_next_tick_s_pixels_the_held_ones` |
| MGATE | the commit's `is_cpu` gate is forced true | red, `a_gpu_cell_s_commit_names_the_graph_s_held_plane_never_the_request` |
| MBLEND | `blend_row_tick` skips `set_slab_blend` | red, the S4 blend row |
| MPVOI | `draw_plane_order` skips `set_voi` | red, the D1 window row |
| MS3 | `refusal_restores` answers `None` for `Move { to: Slab }` | red, two machine rows, including the new S3 row |
| MROWS | `move_rows` swaps the plane-to-slab pair | red, the first-move machine row |
| P1 | Real adapter, `draw_plane_order` on a 4 by 2 readback target. A 4 by 2 all-255 plane draws under its own fit, then a 2 by 4 request with a different fit is refused by `show_ortho`, then one tick | see D1. Held pixel (0,0) is `[255,255,255,255]`. The refusal is `PlaneIncomplete`, and the tick submits. Pixel (0,0) is then `[0,0,0,255]`, the held plane letterboxed under the refused camera. `held_plane` still names the held stamp, axial 2.0 |

## Defects

**D1. On the plane path, the request's camera still reaches the graph before admission, so a refused plane shows the held plane at the refused geometry.**

The lift moves the plane draw into the new `draw_plane_order` (`volume.rs:6201`). That function still runs `set_voi`, then `set_view`, then `show_ortho`. The recovery's `reshow_gpu` (`volume.rs:7120`) runs the same order.

`show_ortho` refuses and keeps the last texture in two cases:
- AC12's `OversizePlane`, for example a sagittal or coronal plane of a long stack past `max_texture_dimension_2d`, which is 2048 on tier B's downlevel profile.
- `PlaneIncomplete`.

In either case the camera is already written and marked dirty. Probe P1 shows the next tick of the graph drawing the held plane under the refused request's fit. AC12 says "The last plane stays and nothing is downsampled", and the facts name the held plane, but the canvas draws it at the refused plane's extent and spacing. This is pass 2's D2 on the plane path, the same quietly wrong geometry. D2's ruling states the rule generally: "A request's camera reaches the graph only when its draw is admitted".

The order is F-203's and predates F-253. However, this round wrote the function, and it is the one the glue and the rows now share. The fix:
- `draw_plane_order` runs `show_ortho` before `set_view`, as `draw_slab_order` does. The fixer should first check that `upload_stored_present` does not rewrite the camera lane from `state.camera`.
- `reshow_gpu` goes through `draw_plane_order`, which also closes S1 below.
- A GPU row in P1's shape is added. It must be red with the old order.

If the lead rules this out of F-253's scope, it needs a carried story, because AC12's refusal is user-reachable.

## Smells

**S1. Ruling S1 is half met. The S1 row's graph half is still a re-typed copy, and the recovery has a third copy of the plane order.**

`a_refused_reshow_leaves_the_plane_drawn_on_the_plane_row` (`volume.rs:15708`) still calls `graph.show_ortho` and `graph.tick` directly (`15868`). The ruling says "the graph halves of the S1 and S4 rows go through the same function". The S4 row now calls `blend_row_tick` and goes red under MBLEND. The S1 row calls nothing that ships.

The driver it stands in for is `reshow_gpu`, the wasm32 copy of `reconfigure_surface`, `set_voi`, `set_view`, `show_ortho`, tick and `held_frame`. It is a third copy of the plane order, after `draw_plane_order` and the old glue. Routing `reshow_gpu` through `draw_plane_order` (its `reconfigure_surface` call stays outside the order) and having the row call it closes this and covers D1's recovery half.

**S2. The S2 and S3 rows pin the machine's answer, not the glue's placement, and the S2 row's doc claims a red it cannot reach.**

The rows do not reach the placement either ruling is about:
- **S2.** `a_rebind_step_failing_after_the_bind_leaves_the_flag_false` (`surface_state.rs:531`) calls only `after_rebind` and `move_plan`. Its doc says "Red when the transition waits for the whole loop" (`528`). The transition's placement is in `volume_rebind_surface` (`canvas.rs:810-824`), and that module compiles only for wasm32. Moving the reset back after the loop leaves every host row green.
- **S3.** `the_reshow_failure_asks_the_plan_its_own_move_gave` pins `refusal_restores` (red under MS3). It does not cover the driver's best-effort arm (`volume.rs:6754-6765`), where a refused move back is discarded, the refusal is pushed and the fallback draws. Changing that arm back to `?`, or dropping the `moved` check, leaves every row green. The ruling says "A refused move back still pushes the refusal and still draws the plane fallback, with a row".

The code itself reads correctly. The rebind order is Configure, Bind, RebindStored, RebindSlabRow (`volume.rs:1242`), so the reset now sits where the bind happens. The driver keeps `moved` from `MoveToSlab` and asks it.

To close this, either:
- lift the rebind step loop and the re-show failure arm into host-compiled functions over a narrow seam, as the draw orders were lifted, or
- get a lead ruling that accepts slice 5's `slab.mjs` as their coverage, with the S2 doc's red claim corrected.

## Nitpicks

**N1.** `glue::show_slab`'s doc (`volume.rs:7010-7013`) still gives the old order, "`set_voi` with the cell's chain, `set_view` with the fitted camera, `show_slab` with the staged image, and one tick, the plan's order". The plan and `draw_slab_order` now say `show_slab` before `set_view`.

**N2.** The D2 row's held hand value (`volume.rs:15414-15416`, and the message at `15518`) cites PS3.3 C.11.2.1.2.1, which is correct because the slab row's neutral window is `fn_kind` 0, LINEAR (`voi.wgsl:42`). It then states LINEAR_EXACT's threshold, "255 is above c + w/2 = 0.5". LINEAR's upper threshold at c 0 and w 1 is c - 0.5 + (w - 1)/2 = -0.5. The pixel is ymax either way.

**N3.** `bin/ocelli.sh:697` says "the volume module's 15 ignored GPU rows". The arm runs 20, two of them added by this round. Slice 3b's ruling asked slice 4 to update the count when it adds rows. A command that prints the count would not go stale.

**N4.** `volume_move_surface` gains two `unreachable!` panics in wasm32 glue (`canvas.rs:523` and `531`). One is the `None` from `move_rows`. The other is the `_` arm, needed because the `(SurfaceRow, SurfaceRow)` pair does not encode that the rows are distinct. Matching `MovePlan::Move { to }` directly, with the source being the other row, removes both.

## Ruling items confirmed

- **D1.** `placeholder_views` returns the view it was handed. `bin/ocelli.sh wasm` and the unittest suite both pass from a deleted `pkg/`.
- **D2.** `draw_slab_order` stages before it writes the camera. The new GPU row reads the held white after a refused coronal request and is red under MD2. The refusal is the extent check, which keeps the last binding, the same contract as AC14's failed upload. The plan's order sentence and its state table row are amended.
- **S1.** `prepare_plane_draw` is the one host-compiled read. `draw_plane_order`, `draw_slab_order` and `blend_row_tick` are each called by the wasm32 glue (`volume.rs` `show_plane`, `show_slab`, `set_slab_blend_gpu`) and by the rows. M3, MPVOI and MBLEND are red. The exception is the S1 row, above.
- **S2.** The reset sits at the Bind step. See S2 above for the row.
- **S3.** The driver keeps the plan `MoveToSlab` returned and asks `refusal_restores`. A refused move back no longer skips the refusal push or the fallback. See S2 above for the row.
- **S4.** The replacement row's axial read is red under M1, 8.0 against 6.0. I checked its hand arithmetic: axial per count 12 * 24 + 3 * 256 = 1,056, room 11,160 - 960, so 8 counts, S 3, 6.0 mm. The `is_cpu` row is red under MGATE.
- **Nitpicks of pass 2.** All five are done:
  - N1, the D1 row's doc now sits on it.
  - N2, the D1 row cites C.11.2.1.3.2.
  - N3, both continuations are restored.
  - N4, `move_rows` and `holds_after` are consumed in canvas.rs.
  - N5, the `holds()` rows are folded.
- **No decision found in canvas.rs wasm32 code** beyond the placements S2 names. The resize, window, move, release, rebind and re-attach sites all ask the machine.
