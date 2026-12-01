F-253 slice 4 pass 1: 5 defects, 6 smells, 4 nitpicks.

Commit 686d4bfe, `git diff HEAD^ HEAD`: canvas.rs, volume.rs, bin/ocelli.sh and the plan. Checked against the slice 4 extract, the brief's eight amendments and slice 3b pass 8's nitpicks.

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 203 passed, 15 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter) | exit 0, 15 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh gate gpu` | exit 0, the volume arm ran 15 rows |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0 |
| `bin/ocelli.sh wasm-volume`, `bin/ocelli.sh wasm` | exit 0, exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Volume 4,397,181 bytes against baseline 4,364,767 and ceiling 4,583,005. Main 2,228,801 bytes against baseline 2,207,285 and ceiling 2,317,649. These match the handoff |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` | exit 0 |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0, 661 passed |
| `node examples/folder-viewer/tests/browser/mpr.mjs` (bounded 600 s) | exit 0. The viewer pid 27153 had exited by the time the suite ended |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root.

## Mutations and probes, each restored with `git checkout` of volume.rs only

| # | Mutation or probe | Result |
|---|---|---|
| 1 | `shown_max_mm`'s tier C gate disabled | red, `the_facts_record_layout_is_fixed` (an existing host row) |
| 2 | the plane commit also clears `cell.slab_stamp` (`volume.rs:2736`) | **green across all 218 rows, ignored rows included, see D4** |
| P1 | slab on series A, construct series B into the same cell, then the same slab with another blend on B | the cell keeps A's `slab` and `slab_stamp` after the replace. B's request answers 1 with `slab_sample_calls` 1 to 1, so no grid is computed for B. See D5 |

canvas.rs compiles only for wasm32, so its mutations can only be judged by reading. The implementer's M1a to M5 match the rows they name.

## Defects

**D1. A window change on a slab cell leaves the plane row's VOI stale, so thickness 0 draws the plane under the old window.** `glue::set_window` now calls `set_voi` only on the row that holds the surface, through `with_volume_surface_row` (`volume.rs` near 6553). `glue::show_plane` calls `set_voi` only when `needs_chain` is true (`volume.rs` near 6487). `needs_chain` is set true only by `link_cell` and cleared by every plane draw (`volume.rs:2521`, `2739`). The sequence is plane at window W1, slab, window W2, then thickness 0. The move back puts the surface on the plane row, `needs_chain` is false, and `show_ortho` draws under W1 while `cell.window` and the facts reply name W2. That is the quietly wrong pixel class. The fix is either a move back from the slab row that forces the chain, or `set_window` updating both rows of a cell that holds a slab row. A row should fail on today's code, and it needs a seam host tests can drive, for example a function that decides `needs_chain` from the move.

**D2. The recovery leaves `surface_on_slab` true after binding the surface to the plane row.** `volume_rebind_surface` binds the re-created surface to `row.id`, the plane row (`canvas.rs` near 680), and never resets `surface_on_slab`. `install_recovered` had cleared every `surface_bound` (`graph.rs:5228-5235`). A slab cell that lost its device therefore has the surface on its plane row while the table says it is on the slab row. The effects:
- The admitted re-show's `MoveToSlab` calls `volume_move_surface(viewport, true)`, which returns early because `on_slab == to_slab`. The slab then draws on a row with no surface, so the canvas shows nothing.
- `resize_bound` and `with_volume_surface_row` both pick the slab row, so `reconfigure_surface` refuses `NotAttached`.
- The next plane draw's `volume_move_surface(viewport, false)` calls `move_surface(slab, plane)`, and the slab row is not bound, so `GraphError::SurfaceNotAttached` refuses every later plane draw.

AC18's "re-shown as the slab" fails in the browser. The fix is to set `surface_on_slab = false` at the bind step. No row exists anywhere that reaches this.

**D3. A refused slab draw on a cell already showing a slab moves the surface off the held slab.** `glue::show_slab`'s error arm calls `volume_move_surface(viewport, false)` unconditionally (`volume.rs` near 6655). For a cell already on its slab row, the earlier `volume_move_surface(viewport, true)` was a no-op, so a refusal from `set_voi`, `set_view` or `show_slab` (AC14's failed upload) still moves the surface to the plane row. The plane row's dirty camera then draws its stale pre-slab plane on the next tick, while the worker still holds the slab and the controls name it. The state table says "Refusal keeps the last drawn slab". The ownership rule moves the surface back only after the request's own move. A later blend change then ticks the slab row, which holds no surface. The fix is to move back only when this call moved, for example by having `volume_move_surface` report whether it moved.

**D4. Amendment 2's "GPU rows" open no device and do not pin the plane path.** `a_slab_then_a_plane_names_the_current_maximum_and_the_same_slab_refuses` and `a_sagittal_plane_reports_its_maximum_at_index_2_and_index_0` reach `gpu_session` nowhere. They set the plane success arm's state by hand through the new `held_named_plane_state`, which writes `cell.slab = None` and leaves `slab_stamp` standing itself. The ruling asked them to pin the plane path's `slab_stamp` preservation, and mutation 2 shows nothing does. The production commit at `volume.rs:2736` can clear the stamp and every row stays green. The ruling is the CLAUDE.md rule that tests derive from the specification, not from re-typing the implementation. The plane commit is unreachable on the host for a GPU cell (`unreachable!` at `volume.rs` near 2711), so the fix is to lift the commit into a host-callable function, as `commit_reshow_slab_stamp` was lifted, and have the rows call it. Both rows also carry `#[ignore = "needs a real GPU adapter"]`, which is false. That keeps them, and the N3 admitted-clear assertion inside the first, off the CI floor. The hand values do check out:
- **4.0.** The room is 9,216 - 672 - 672 = 7,872, which buys 6 counts, S 2 and 4.0 mm.
- **The refusal with code 62.** The same slab costs 8,160 + 672 + 672 = 9,504, which is more than 9,216.
- **The 2.0 mm admit.** The request costs 3,936 + 1,344 = 5,280.
- **The sagittal maxima.** Index 2 gives reach 1 and 2 * 1.6 = 3.2. Index 0 gives reach 0 and 0.0.

The `is_cpu` gate is pinned, but by an existing host row (mutation 1), not by these. The clone term "plane_draw passes" no longer exists, because the maximum is computed on read.

**D5. A series replace keeps the old series' slab, and the slab path then draws it under the new series.** `link_cell` clears `request`, `held` and `facts` but not `slab` or `slab_stamp` (`volume.rs:2505-2524`). The blend-change and equal-request tests in `slab_draw` compare mode, index, offsets and thickness but not the residency (`volume.rs:3007-3020`). Probe P1 shows a slab request on the new series admitted with no grid computed. On wasm32 that is `set_slab_blend` retagging the old series' binding and ticking it. An equal request short-circuits and answers with the old series' `slabFacts`. That breaks the lifecycle row of the state table ("No stale slab is drawn or adopted"). The state is slice 3a's, but slice 4 is what turns it into pixels. The fix is for `link_cell` to clear `slab` and its mirror, or the tests to compare the residency. A host row is possible, and P1 is its skeleton.

## Smells

**S1. The refused re-show row draws the plane itself.** `a_refused_reshow_leaves_the_plane_drawn_on_the_plane_row` calls `graph.show_ortho` and `tick` in the test body, on a row it registered. It never runs `reshow_plane_step` or `reshow_gpu`. Its slab row registration is unused. Only `slab_reshow_steps(false).is_empty()` and the worker's state clear touch production code. The pixel half proves `show_ortho` works, not that the fallback draws.

**S2. Item 4: no canvas-loop behaviour is tested anywhere.** I checked the alternatives. The native rows cannot reach `TABLE`, and canvas.rs is wasm32-only. `mpr.mjs` sends no `slab` message, and `slab.mjs` is slice 5 and 6's. The following are therefore untested by any row or suite today:
- the mode-change moves in `show_plane` and `glue::show_slab`
- the move-back on refusal (D3)
- resize on the surfaced row
- `with_volume_surface_row` for the window change (D1)
- the `RebindSlabRow` arm and the `surface_on_slab` bookkeeping across recovery (D2)
- the table's slab-row reuse, which is AC15's "later requests reuse it"
- the `ensure_device` ceiling set

`the_slab_ceiling_follows_the_adapters_3d_limit` calls `set_slab_max_from_context(x)` and then reads x back. It does not pin the device-open site, so amendment 1's "a row each" is met only for recovery. The slice 5 brief should name each of these as a `slab.mjs` obligation. D2 and D3 show that reading alone was not enough.

**S3. Amendment 1's last clause is not addressed or reported.** "The facts index reads the graph's held stamp, not the request". `slab_facts` still writes `held.index`, the worker's request field (`volume.rs` near 3297). The two agree today because the commit follows the draw. The amendment and the handoff should still say which rule holds.

**S4. A blend change draws a frame and lands no presented event.** `set_slab_blend_gpu` ticks and discards whether the tick presented. That breaks the S1 pass 8 rule that every drawn frame lands one event, which the slab draw and the window change both keep.

**S5. An admitted re-show whose show fails has no plane fallback.** After `MoveToSlab`, a `reshow_slab_gpu_draw` error returns `error.name()` from the recovery driver. The surface stays on the slab row with nothing staged. The scope sentence "A slab the rebuilt device refuses shows the plane with that refusal named" covers only the admission refusal.

**S6. Re-attaching an existing row drops the slab row id.** `attach_with_context` reuses `existing` but writes `ViewportRow { slab: None, surface_on_slab: false }`. A cell whose slab row is registered loses track of it, which leaks one of the 8 graph slots, and the old surface can stay on that row. Whether F-203's worker ever re-attaches a bound viewport is not visible from this diff. Either state why it cannot happen or keep the id.

## Nitpicks

**N1.** Row docs still describe the removed fold: `volume.rs:15356` ("pre-draw charge lifted out of the fold"), `15439` ("folds its own pre-draw charge out", although 1,536 is the full sum), `16013-16014`, and the assertion text at `16120`. At `15449` "the clone term read from the wrong stamp" is the clone at 0. The 3,072 and 2,016 sentences and every "the glue" are gone.

**N2.** `placeholder_source` re-implements the source half of canvas.rs's `placeholder_views`, which is `cfg(not(feature = "volume-worker"))`. There are now two copies of the same 1 by 1 `R32Float` descriptor. The wgpu calls (`create_texture`, the `TextureDescriptor` fields, `create_view` with the default descriptor) match wgpu 30.0.1, the version Cargo.lock pins. No `as` cast and no `unsafe` was added.

**N3.** `install_recovered_sets_slab_max` reads `context.caps()` rather than `recovered.caps`. They are the same today, because the rebuild writes `rebuilt.caps()` into the context (`gpu.rs:481`). Using the value the install consumes would make the one source explicit.

**N4 (for the lead).** The plan diff touches only the sentence N4 named (`F-253-design.md:373-375`). The sentence just before it still defines `held` as the bytes "every slab binding in the graph still keeps ... times `Bs`". Since pass 3 S1, `held` also charges each retained image.

## Ruling items confirmed

- **Item 1.** `ensure_device` sets the ceiling from `context.caps().max_tex_3d`. That value comes from `adapter.limits().max_texture_dimension_3d` (`probe.rs:792`), and the device is opened with `required_limits: adapter.limits()`. The recovery sets it through `install_recovered_sets_slab_max`, with a real row. The 256 floor holds before a device opens.
- **Item 5.** `reshow_slab` sets no mirror. `reshow_slab_gpu_draw` commits only after `glue::show_slab` returns `Ok`, and the amended host row pins the admission half.
- **Item 6.** `held` is the sum of `cell_held_bytes` in both admissions and in `shown_max_mm`, and the glue keeps no sum.
- **Item 7.** `grep -c '#\[ignore'` gives 15, and the gate's run prints 15 passed. Two of the 15 need no adapter (D4).
- **Item 8.** The allow is gone and its doc is true (`slab_image_bytes` reads the constant). N3's assertion exists. The plan touches only the named sentence.
- **Other checks.** `rebind_steps(held_slab)` takes `row.slab.is_some()` and the loop runs to its end, which matches the corrected doc. `register_volume_slab_row` maps `CapacityExhausted` to `SlabCapacity`, and the AC15 row fills 8 and refuses the ninth. The slab draw runs `set_voi`, `set_view`, `show_slab` and the tick in the plan's order, before the worker commits.
