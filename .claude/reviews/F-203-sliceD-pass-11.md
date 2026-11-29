F-203 slice D pass 11: 0 defects, 2 smells, 0 nitpicks.

Verdict: not clean. No defect, the product draws and reports the right plane in every path I traced and drove. The two smells are both evidence gaps the implementer called unreachable, and both can be reached.

Reviewed HEAD 1f4a52a1 (fix round 10) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-10.md` and "Lead rulings after slice D review pass 10" (`.claude/plans/F-203-design.md:2098-2102`). This was a review only. Every mutation was applied in place, run, and restored with `git checkout` of that one file. `pkg-volume` was rebuilt after each `volume.rs` mutation and again after the last restore, and the restored probe ran green. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` exists at the worktree root.

## The round's fixes

- **Pass 10 D1. Closed.**
  - `CellPlane` carries `stamp` beside its image (`volume.rs` `CellPlane`). `plane_draw` builds it from the request and stores it with `cell.held`. `reshow_entries` reads `cell.held`'s stamp, never `cell.drawn`. `reshow_draw` writes `entry.stamp` back with the re-resolved image. `cell.request` and `cell.held` are set together (`volume.rs:2231`, `:2235`, `:2664-2665`) and cleared together (`volume.rs:2001-2002`), so the new `continue` on a missing `held` drops no cell the old code drew.
  - `reshow_gpu` uploads under `Some(draw.stamp)` and reports `graph.held_plane(id)` read inside its closure. The resize glue and `set_window` do the same and route through `report_redraw` and `report_drawn`. The tier C arms still read `cell_drawn`, which is correct, because a tier C draw always answers `Slot(request)` and so `cell.drawn` always equals the held stamp there.
  - I traced the drift case pass 10 named. A GPU draw whose tick presents no texture leaves `cell.held` and the graph's `held_plane` both at the new plane, so a later resize, window change or recovery reports the plane the texture holds. A draw whose tick reports device loss leaves `cell.held` old and the graph new, and the recovery's `install_recovered` then clears the graph's identity before the re-show uploads the old plane under its own stamp. Both stay consistent.
  - `the_reshow_entry_names_the_plane_the_cell_holds_not_the_last_presented` pins the entry's stamp to the held plane's under a simulated drift.
- **Pass 10 D2. Closed in code, its evidence is incomplete, see S1.** `held_plane` clears at registration (`graph.rs:2271`), in `rebind_stored` (`graph.rs:2734`) and in `install_recovered` (`graph.rs:4850`), the three places `stored_uploaded` is cleared. The docs at `graph.rs:1124-1131` and `:4371-4375` now name them. With `graph.rs:4850` removed, `the_recovered_graph_names_no_plane_until_the_next_upload` goes red at `volume.rs:9101`.
- **Pass 10 S1. Closed as ruled.** `report_drawn` takes a `DrawnFrame` and builds the event in the same function that pushes it. Removing the call at `volume.rs:2263` goes red in `three_cpu_cells_draw_their_own_planes_from_one_residency`. Gating that call on `!matches!(frame, DrawnFrame::Gpu(None))` stays green (157 of 157), the same host limit as before, because the GPU arm is `unreachable!` off wasm32. That gate needs a pattern match over an enum built one line earlier rather than a filter on an `Option` already in hand, so I do not raise it again.

## Smells

**S1. The rebind clear is observable, and the test that should pin it does not. Removing `state.held_plane = None;` at `graph.rs:2734` stays green.**
- **Why the implementer's test cannot see it.** `the_recovered_graph_names_no_plane_until_the_next_upload` (`volume.rs:9062`) calls `install_recovered` first, which already cleared the identity, so the rebind has nothing left to clear.
- **Why it is not structurally unobservable.** `rebind_stored` (`graph.rs:2672`) has no precondition that the slot was dropped. It only needs a registered row with a stored extent and format. It recreates the stored texture zero-initialised on a live graph as well.
- **The test that goes red.** I added a throwaway `--ignored` test: register a volume row, `show_ortho` with `Some(first)`, call `rebind_volume_row` with no `install_recovered`, and assert `held_plane(id) == None`. It passes at HEAD. With `graph.rs:2734` removed, it fails with `left: Some(PlaneStamp { mode: 4, index: 16.0, horizontal: 0.0, vertical: 0.0 })`, `right: None`.
- **Why it matters.** A later change that calls `rebind_stored` outside recovery, for example to change the format, could drop the clear and nothing would go red. The zeroed texture would then be named as a plane. The ruling asks that the accessor never names a plane the texture does not hold.
- **Fix.** Add that rebind-only assertion, either to the new test before its `install_recovered` step or as its own `--ignored` test.

**S2. The GPU resize arm and the GPU window arm can be driven from a GPU-launched browser row on this host, and both mutations go red there. "No red evidence" is a gap that can be closed, not a limit.**
- **The probe.** I copied HEAD's `mpr.mjs` into `rev-f203c-d11/probe.mjs` with `main` cut to one extra row, and bounded the run with `with-timeout.sh`. The row:
  - launches with `GPU_ARGS`, picks series 1 and enters coronal
  - asserts the bind's `gpu === 1`
  - clears the log and calls `page.setViewportSize({ width: 1000, height: 800 })`
  - after the outgoing `resize` message, asserts every presented event for viewport 0 names the drawn plane
  - clears the log, commits `chooseWindow(viewports[0], { preset })`, and asserts the same for the window's presented event
- **On the green tree.** The draw, resize and window events all read `mode 3, index 16, 0, 0`.
- **Resize mutation.** I changed `volume.rs:4245` to `DrawnFrame::Gpu(None)` and rebuilt `pkg-volume`. The resize event dropped its plane fields and the row went red.
- **Window mutation.** I changed `volume.rs:2388` to `DrawnFrame::Gpu(None)` and rebuilt `pkg-volume`. The window event dropped its plane fields and the row went red at "the window redraw reports the held plane".
- **A pitfall to avoid.** Under the resize mutation, the last presented event before the resize was itself a layout resize's redraw with no plane. A row that compares the resize report against "the last presented event" can therefore agree with a broken baseline. The row should compare against the plane it committed.
- **Fix.**
  - Add the two assertions to `observeObliqueAngles` (`mpr.mjs:1149`) after the -30 degree commit has reported through `waitPlaneReport`.
  - For the resize, clear the log, call `setViewportSize`, then `waitPlaneReport(page, commitX)` again.
  - For the window, commit a preset and call `waitPlaneReport(page, commitX)` again.
  - The non-zero angle tells a stale plane apart from the held one, and both waits time out on a no-plane or stale report.

## Mutations

| Mutation | Run | Result |
|---|---|---|
| `graph.rs:2734` rebind clear removed | `--ignored the_recovered_graph` | **green**, S1 |
| the same | throwaway rebind-only `--ignored` probe | red, `Some(first)` against `None` |
| `graph.rs:4850` install clear removed | `--ignored the_recovered_graph` | red at `volume.rs:9101` |
| `volume.rs:2263` call gated on `!matches!(frame, DrawnFrame::Gpu(None))` | `cargo test --lib` | green, the host limit, not raised |
| `volume.rs:2263` call removed | `cargo test --lib` | red, `three_cpu_cells_draw_their_own_planes_from_one_residency` |
| `volume.rs:4245` resize reports `Gpu(None)`, `pkg-volume` rebuilt | `probe.mjs` | red, S2 |
| `volume.rs:2388` window reports `Gpu(None)`, `pkg-volume` rebuilt | `probe.mjs` | red, S2 |

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | 288 pass, 140 ignored, 0 fail |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 157 lib (7 ignored), plus 5 and 4, all pass |
| the same, `--lib -- --ignored` on a real adapter | 7 of 7 pass |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 1 only for the absent `ci/wasm-volume-size.json`. Render 2,227,973 against a ceiling of 2,317,649, and decode, video and mpeg2 inside their ceilings |
| `npx vitest run examples/folder-viewer` | 653 pass in 11 files |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 1500 s | exit 0, the tier row on gpu 1, the angle row, N1, N2 and D8 green |
| `cargo fmt --all --check` | clean |
| `python3 scripts/prose_check.py` | clean over 2139 files |
