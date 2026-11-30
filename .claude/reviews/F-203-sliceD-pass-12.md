F-203 slice D pass 12: 0 defects, 0 smells, 0 nitpicks.

Verdict: clean. Both pass 11 smells are closed, each new assertion goes red under the mutation it was written for, and the commit touches tests only.

Reviewed HEAD 5580a881 (fix round 11) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-11.md` and "Lead rulings after slice D review pass 11" at the end of `.claude/plans/F-203-design.md`. This was a review only. Each mutation was applied in place, run, and restored with `git checkout` of that one file. `pkg-volume` was rebuilt after each `volume.rs` mutation and again after the last restore, and the restored probe ran green. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` exists at the worktree root.

## The round's fixes

- **Pass 11 S1. Closed.**
  - `the_live_rebind_after_an_upload_clears_the_held_plane` (`crates/ocelli-wasm/src/volume.rs:9147`) registers a volume row and uploads through `show_ortho` with `Some(first)`. It asserts that the accessor names `first`, then calls the product helper `rebind_volume_row` (`volume.rs:3939`), which calls `rebind_stored` directly. There is no `install_recovered` anywhere in the test. It then asserts that `held_plane(id)` is `None`.
  - With `state.held_plane = None;` removed at `crates/ocelli-render/src/graph.rs:2734`, the new test fails at `volume.rs:9181` with `left: Some(PlaneStamp { mode: 4, index: 16.0, horizontal: 0.0, vertical: 0.0 })` and `right: None`. The recovery test still passes, as pass 11 found.
  - The test is `--ignored` for a real adapter, which is D-04 and matches its sibling. It passes on this host.
- **Pass 11 S2. Closed.**
  - After `waitPlaneReport(page, commitX)` for the -30 degree commit, the row clears the log, resizes the page to 1000 by 800 and waits again for `commitX` (`examples/folder-viewer/tests/browser/mpr.mjs:1294-1296`). It then clears the log, commits `presets[0]` through `chooseWindow`, asserts the commit and waits for `commitX` again (`mpr.mjs:1297-1304`).
  - Each wait matches the committed plane's mode, index and both angles as `f32`, not the last presented event, so the baseline pitfall pass 11 named does not apply. The page opens at 1400 by 900 (`mpr.mjs:341`), so the resize is a real size change.
  - With the resize redraw at `volume.rs:4245` changed to `DrawnFrame::Gpu(None)` and `pkg-volume` rebuilt, the row times out at the post-resize wait (`mpr.mjs:1296`).
  - With the window redraw at `volume.rs:2388` changed to `DrawnFrame::Gpu(None)` and `pkg-volume` rebuilt, the row times out at the post-preset wait (`mpr.mjs:1304`).
  - The limit sentences from pass 10 are gone. I found no remaining text saying that these arms cannot be reached.
- **No product code changed.** The commit touches two files. Its only `volume.rs` hunk is at line 9135, inside `mod tests` (`volume.rs:4656`). The other file is `mpr.mjs`.

## Mutations

| Mutation | Run | Result |
|---|---|---|
| `graph.rs:2734` rebind clear removed | `--ignored the_live_rebind the_recovered_graph` | red at `volume.rs:9181`, the recovery test still green |
| `volume.rs:4245` resize reports `Gpu(None)`, `pkg-volume` rebuilt | angle-row probe | red, timeout at `mpr.mjs:1296` |
| `volume.rs:2388` window reports `Gpu(None)`, `pkg-volume` rebuilt | angle-row probe | red, timeout at `mpr.mjs:1304` |
| all restored, `pkg-volume` rebuilt | angle-row probe | green |

The probe is a copy of HEAD's `mpr.mjs` in `rev-f203c-d12/probe.mjs`. Its imports are made absolute and its `main` runs only `observeObliqueAngles`, so its line numbers match the tracked file through the angle row.

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | all pass, 0 fail |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 157 lib (8 ignored), plus 5 and 4, all pass |
| the same, `--lib -- --ignored the_live_rebind` on a real adapter | 1 of 1 pass |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 1500 s | exit 0. The tier row was on gpu 1, and the angle row, N1, N2 and D8 were green, including "the resize and window redraws reported the committed plane" |
| `npm run lint` | clean |
| `cargo fmt --all --check` | clean |
| `python3 scripts/prose_check.py` | clean over 2140 files |
