F-253 slice 4 pass 2: 2 defects, 4 smells, 5 nitpicks.

Fix round 1, part A fdd53798 and part B 91926bf8, `git diff fdd53798^ HEAD`. Checked against pass 1 and the "Lead rulings after slice 4 review pass 1, 2026-12-01" section of the plan. Scratch is in `.claude/scratch/glm/rev-253-s4-p2`.

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 220 passed, 18 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter) | exit 0, 18 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` (volume-worker) | exit 0 |
| `bin/ocelli.sh gate gpu` | exit 0, the volume arm ran 18 rows |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0 |
| `bin/ocelli.sh wasm-volume` | exit 0, volume 4,399,483 bytes |
| `bin/ocelli.sh wasm` | **exit 1, E0599 at `canvas.rs:1137`, see D1** |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Volume 4,399,483 against baseline 4,364,767 and ceiling 4,583,005. The main figure, 2,228,801, is the stale `pkg/` from pass 1 (19:14), because this tree cannot build it |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` | **exit 1**. `test_unreachable_injections.InjectionTable` setUpClass fails because `npm pack` hits the same E0599. The "FAIL: wasm path scan" lines in the log are the suite's own negative cases |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs` (bounded 600 s) | exit 0. Viewers 9364 and 10376 had both exited by the end. The suite leaves its ignored `crates/ocelli-wasm/target/volume-trap-probe`, as it did before this round |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root. No added line has an `as` cast or `unsafe`. Every wgpu call matches wgpu 30.0.1 (`create_texture`, the eight `TextureDescriptor` fields in `wgpu-types-30.0.1/src/texture.rs:508-528`, `create_view` on a `Texture`), except the call D1 names.

## Mutations and probes, each restored with `git checkout` of that file only

| # | Mutation or probe | Result |
|---|---|---|
| M1 | `commit_plane_drawn` also clears `slab_stamp` | red, `a_slab_then_a_plane_names_the_current_maximum...` |
| M2 | `mark_plane_chain_stale` a no-op | red, the D1 GPU row |
| M3 | `plane_draw` reads `needs_chain` as false (`volume.rs:2666`) | **green across all 238 rows, see S1** |
| M4 | `link_cell` keeps `slab` and `slab_stamp` | red, the D5 row (pass 1's probe P1, now red under the mutation and green on the tree) |
| M5 | `slab_facts` reads `held.index` | red, the S3 row |
| M6 | `commit_slab_blend` drops the push | red, the S4 row |
| M7 | `reshow_slab_draw_failed` clears nothing | red, the S5 row |
| M8 | the machine's `marks_plane_chain_stale` returns false | red, the machine row and the D1 GPU row |
| M9 | `refusal_restores` answers Plane for Stay and RefusedNoSlabRow | red, two machine rows (pass 1's D3) |
| M10 | `after_rebind` returns `self` | red, the D2 sequence row (pass 1's D2) |
| M11 | `link_cell` does not set `needs_chain` | red, the D1 GPU row |
| P2 | Real adapter: a slab row over a readback target draws a 4 by 2 slab under the held fit. Then the refused-request sequence `glue::show_slab` runs: `set_view` with another fit, and a `show_slab` that refuses. Then one tick | see D2. Pixel (0,0) was background `[0,0,0,255]` under the held fit. The refusal returned Err and the next tick submitted. Pixel (0,0) was then `[255,255,255,255]`, the old slab drawn under the refused request's camera. `held_slab` still names the old stamp, 4.0 |

D1's hand values check out against PS3.3 C.11.2.1.3.2, LINEAR_EXACT, which is wire code 1 (`volume.rs:4627`). The read texel is the fixture's minimum value, 4 (`slab_pixels(4)` gives 4 + 10j + i). Under W1 (c 5, w 2), x = 4 <= c - w/2 = 4, so the output is ymin, 0. Under W2 (c 3, w 2), x = 4 is not > 4, so ((4 - 3)/2 + 0.5) * 255 = 255. No other fixture texel would give 0 under W1, so both assertions pin texel value 4.

## Defects

**D1. The render worker's wasm build does not compile.** N2 changed `placeholder_views` (`canvas.rs`, `cfg(not(feature = "volume-worker"))`) so that `source` is the `wgpu::TextureView` from `placeholder_source_view`. Line 1137 still calls `source.create_view(...)` on it, and wgpu 30.0.1's `TextureView` has no `create_view`. As a result:
- `bin/ocelli.sh wasm` exits 1.
- The unittest suite's `npm pack` fails.
- Every main-bundle consumer is built against a stale `pkg/`.

The wasm32 clippy line only covers `volume-worker`, which is why it stayed green. The implementer's battery ran neither `bin/ocelli.sh wasm` nor the unittest suite, although pass 1 listed both. The fix is to return `source` itself at line 1137. Then re-measure the main size with `--with-size`.

**D2. D3's fix exposes the held slab under the refused request's camera.** `glue::show_slab` runs `set_voi`, `set_view` and `show_slab` in that order on the slab row. `set_view` writes the camera uniform and marks the row camera dirty (`graph.rs:3241-3290`). When a later `show_slab` refuses, the graph keeps the last binding (its doc: "A failed upload drops the staged textures and keeps the last binding"). Before this round, the error arm moved the surface off the slab row. Now, on a cell already showing its slab, `refusal_restores()` is `None`, so the surface stays on a row whose camera is the refused request's while its texture and `held_slab` are the old slab's.

Probe P2 shows the next tick draws exactly that: the old slab under the new fit. Any later tick of the graph is enough, for example another cell's draw. A refused mode change shows this most plainly, for example an axial slab held and a coronal slab request whose upload fails (AC14). The worker and the facts then name the axial slab while the canvas draws it at the coronal plane's extent and spacing. That is the quietly wrong pixel class, in geometry rather than value. The ruling's "the worker, the controls and the canvas agree" does not hold.

A fix could take either of two forms:
- On a refusal that does not restore, the error arm re-applies the held slab's own camera (`fitted_camera` over `cell.slab`'s plane).
- The draw sets the view only after `show_slab` succeeds, and the plan's order is amended to match.

The camera to restore is a decision, so it belongs in the machine's answer. A GPU row in P2's shape should fail on today's code.

## Smells

**S1. The GPU rows replay the glue's draw order rather than calling it, so the D1 row does not pin the plane draw's read of the mark.** `draw_and_commit_plane` recomputes `needs_chain` itself (`cell.cpu.is_none() && cell.needs_chain`) and calls `set_voi` from that copy. M3 shows the production read in `plane_draw` (`volume.rs:2666`) can be forced to false with every row green. On wasm32 that read is the value `glue::show_plane` acts on, so D1's wrong pixel would come back. The S1 row's graph half and the S4 row's `set_slab_blend` and tick are re-typed copies in the same way.

The fix is to lift the plane draw's prepare half (request, plane, chain, camera, `needs_chain`) into a host-callable function, as `commit_plane_drawn` was lifted, and have the helper consume its answer. The same applies to the S1 and S4 rows.

**S2. D2's flag reset runs only when the whole rebind loop succeeds.** `volume_rebind_surface` applies `after_rebind` after the loop (`canvas.rs:836-842`). If `RebindStored` or `RebindSlabRow` refuses after `Bind` has bound the surface to the plane row, the `?` returns with `surface_on_slab` still true, which is pass 1's D2 state. The transition belongs at the `Bind` step, where the bind happens.

**S3. The S5 driver arm decides its move back in wasm32 code, and the doc says otherwise.** The `MoveToSlab` arm discards the plan `volume_move_surface` returns (`volume.rs:6483`). The `ShowSlab` error arm then calls `volume_move_surface(viewport, false)` unconditionally (`volume.rs:6512`). The doc on `reshow_slab_draw_failed` says "the machine's `refusal_restores` naming the move back for a move the driver's own `MoveToSlab` ran", but nothing asks it. The answer is the same today, because after D2's rebind `MoveToSlab` always moves. Still, this is the one decision the ruling moved into the machine, and it is made again in the glue. Also, a refusal of that move back returns through `?` before the refusal is pushed and before the plane fallback draws.

**S4. Ruling D4's "each goes red" and "the `is_cpu` gate ... pinned the same way" are not met, and the report says so.** The sagittal row cannot go red under M1 or the clone-term mutation, because its reach-capped maximum does not depend on the count. The implementer's arithmetic is correct. The `is_cpu` gate is still pinned only by `the_facts_record_layout_is_fixed`, and the commit's frame gate runs only with `drew` false. Either a fixture where the sagittal maximum depends on the budget, or a lead ruling that accepts the gap, would close this.

## Nitpicks

**N1.** The D1 row's doc is attached to the wrong test. The doc comment starting at `volume.rs:14686` runs straight into the S3 row's doc, so it documents `the_slab_facts_index_reads_the_graph_s_held_stamp`. `a_window_change_while_the_slab_holds_the_surface_reaches_the_next_plane_draw` (`15042`) has no doc.

**N2.** The D1 row cites PS3.3 C.11.2.1.2.1 for LINEAR_EXACT (`14701`, `15098`, `15121`). That section is LINEAR. LINEAR_EXACT is C.11.2.1.3.2, the section `ocelli-pixel/src/auto_window.rs` cites. The values are correct (see above).

**N3.** Two assertion messages lost their line continuations and carry runs of spaces: `14777` ("never              the request's 4.0") and `14787`.

**N4.** Two small decisions are still made in canvas.rs:
- `volume_move_surface` picks `(from, to)` from `to_slab` (`canvas.rs:519`) rather than from the plan's `Move { to }`.
- The re-attach writes `surface_on_slab` false in both arms (`canvas.rs:1062-1073`) rather than taking it from a machine transition.

Both agree with the machine today.

**N5.** Most machine rows (resize and window targeting) assert the same one-line `holds()` from a hand-built state. They pass M4-type mutations correctly, but four of them are the same assertion twice over. The D2 sequence row also asserts `shown.holds()` twice in a row. This is cosmetic.

## Ruling items confirmed

- **The machine.** `surface_state.rs` answers which row holds the surface, whether a request moves it, the refusal's move back, the resize and window target, the stale mark, rebind and re-attach. canvas.rs applies those answers at the resize, window, move, release, rebind and re-attach sites, with the exceptions in S3 and N4. Each transition row went red under its mutation (M8 to M10, and the implementer's M1 to M7, whose shapes match the rows).
- **D1.** `mark_plane_chain_stale` runs when the machine answers true, and the GPU row reads 255 on the adapter, red under M2, M8 and M11. `needs_chain` is now host-compiled, and `link_cell` sets it on both targets.
- **D2.** Fixed at the success path (M10 red). See S2 for the partial failure.
- **D3.** The error arm asks `refusal_restores` (M9 red). See D2 above for what the kept surface then shows.
- **D4.** Both rows open a device and drive `commit_plane_drawn`. The first goes red under M1. See S4.
- **D5.** `link_cell` clears `slab` and `slab_stamp` and calls `volume_release_slab_row`, which moves the surface back through the machine's plan before `remove`. The host row is red under M4. The release's refusal is discarded under an `allow` with a reason.
- **S1, S3, S4, S5.** Each has a row, red under M5, M6, M7 and the S1 row's own assertions. S1's graph half is re-typed (see S1).
- **S6.** There is exactly one `ViewportRow` construction (`canvas.rs:1077`). Its only in-tree caller is the volume bind at `volume.rs:6215-6216`, behind `ensure_gpu_bindable`, so F-203 never re-attaches a bound row. The plan keeps or releases the slab slot.
- **Nitpicks N1 to N4 of pass 1.** No "pre-draw charge", "wrong stamp" or fold phrasing is left. `placeholder_source` delegates on wasm32, but see D1 for the render build. The recovery reads `recovered.caps`. The plan's held sentence is corrected, and only that sentence.
