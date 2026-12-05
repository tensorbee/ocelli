F-203 slice D pass 10: 2 defects, 1 smells, 0 nitpicks.

Verdict: not clean.

Reviewed HEAD d8b10200 (fix round 9) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-9.md` and "Lead rulings after slice D review pass 9" (`.claude/plans/F-203-design.md:2092-2096`). This was a review only. Every mutation was applied in place, run, and then restored with `git checkout` of that one file. `pkg-volume` was rebuilt after the `volume.rs` browser mutation and again after its restore, and the restored angle row was run green once more. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The first `mpr.mjs` run wrote a `target/` at the worktree root because its shell did not export `CARGO_TARGET_DIR`. I removed it, and none is left.

The browser mutations ran in `rev-f203c-d10/angle.mjs`, which is HEAD's own `mpr.mjs` with `main` cut down to `observeObliqueAngles`, bounded with `with-timeout.sh`.

## The round's fixes

- **Pass 9 D1. Closed for the case the ruling names. Two holes are left, see D1 and D2.**
  - `show_ortho` takes `Option<PlaneStamp>` (`graph.rs:4318-4325`). `apply_upload_decision` stores it on the slot after the texture write (`graph.rs:3458`). `held_plane` reads it back (`graph.rs:4365-4371`). `show_plane` records `graph.held_plane(id)` after a presented tick (`volume.rs:4470`), never the request.
  - `OrthoUploaded` is gone. `PlaneStamp` moved into `ocelli-render` with private fields. `PlaneStamp::new` is public, but a stamp built outside the graph cannot become a report without passing through `show_ortho`, so the answer is the graph's.
  - Pass 9's own mutation now goes red. I skipped `show_ortho` after the worker's second draw and kept the tick, then rebuilt `pkg-volume`. `angle.mjs` timed out at `waitPlaneReport(page, commitX)` (`mpr.mjs:1282`). The graph still held the 0-degree identity.
  - The new host test `the_held_plane_identity_is_the_last_upload_s_own` (`volume.rs:10125`) drives the real `show_ortho` twice on a real adapter. It passes under `--ignored`. With the assignment at `graph.rs:3458` changed to keep the first identity, it goes red at `volume.rs:10173` ("left: ... horizontal: 0.0, right: ... horizontal: -30.0").
  - The identity is still a label the caller supplies. A `show_ortho` that uploads the wrong image under the right stamp reports the right stamp. The ruling chose that design, and the row's fingerprint check ("the redrawn bitmap left the 0-degree draw") is what watches the content.
- **Pass 9 S1. Closed as ruled. The call site is still open, see S1.** `report_drawn` (`volume.rs:2676-2689`) pushes on every call. `an_unmatched_drawn_frame_still_pushes_its_no_plane_event` goes red when the push inside `report_drawn` is gated on `report.is_some()` (154 of 155 pass, that test fails). The matched-arm test pins the byte layout.
- **Pass 9 S2. Closed.** The row asserts `selected === selectedBefore` after `angleInput.click()` (`mpr.mjs:1219-1222`) and again before the vertical field's Backspace (`mpr.mjs:1336-1339`). `selected` is the note id, a primitive, so `assert.equal` compares the value. I made the page clear the selection on the MPR mode select's `change` (`page.html:14167`). `angle.mjs` went red at the first new assertion with "null !== 1".
- **The `ocelli-render` API change is sound.** `show_ortho`'s only callers are `ocelli-render`'s own tests and `ocelli-wasm/src/volume.rs`. `git grep` finds no other Rust caller, and `ocelli-native` does not call it. `PlaneStamp` replaces `OrthoUploaded` in the `lib.rs` re-export, and nothing outside the workspace named `OrthoUploaded`, because fix round 8 added it inside this slice. The render module measured 2,227,973 bytes against a ceiling of 2,317,649. The only failure in `pin_and_size_check.py --with-size` was the absent `ci/wasm-volume-size.json`.

## Defects

**D1. The recovery re-show labels the cell's newest plane with the stamp of the last plane that presented. When those differ, the graph's `held_plane` names a plane its texture does not hold, and the recovery event and every later resize and window event report the wrong plane.**
- **How the two drift apart.** On `Ok(drew)`, `plane_draw` writes `cell.request` and `cell.held` whether or not the tick presented (`volume.rs:2216-2220`). `cell.drawn` moves only through `report_drawn`, and only when `drew` is true and the record answered (`volume.rs:2241-2247`). `tick_presented` answers false for a `Submitted` tick whose surface gave this viewport no texture (`volume.rs:3910-3919`), and its own comment names that case. After such a draw, `cell.request` is the new plane and `cell.drawn` is still the old one.
- **The recovery path then mislabels.** `reshow_entries` takes `stamp: cell.drawn` (`volume.rs:2581`). `reshow_draw` re-resolves the image from `entry.request`, the new plane, and returns it with `stamp: entry.stamp` (`volume.rs:2612-2613`, `:2665`). `reshow_gpu` uploads that image under that stamp (`volume.rs:4535`). From then on the graph's texture holds the new plane and `held_plane` answers the old one. This is the case the ruling exists to exclude, an accessor answer whose texture was not the one uploaded.
- **What the page receives.**
  - The recovery's own event pushes `draw.stamp` (`volume.rs:4269-4273`), the old plane.
  - The GPU resize pushes `cell_drawn` (`volume.rs:4185`), and so does the GPU window change (`volume.rs:2371-2372`). Both report the old plane while the canvas draws the new one.
  - None of these three GPU redraws reads `held_plane`. The ruling says "the draw report reads the graph's state, never the request", and these reports read the worker's own copy.
- **The false claim.** `volume.rs:4508-4509` says "The held plane's own identity rides as `show_ortho`'s stamp". It is the last presented plane's identity, not the held plane's.
- **Fix.**
  - Keep the stamp with the plane it names. Add the request's `PlaneStamp` to `CellPlane`, set it where `cell.held` is set (`volume.rs:2220`, `:2639`), and pass `cell.held`'s own stamp into the re-show's `show_ortho`.
  - Make every GPU tick that presents read `graph.held_plane(id)` inside its `with_volume_graph` closure and report that. That covers the resize, the window change and `reshow_gpu`, and it means `draw.stamp` and `cell_drawn` are no longer GPU report sources.
  - Then route those events through `report_drawn` as well (see S1).

**D2. `held_plane` survives `install_recovered` and `rebind_stored`, which recreate the stored texture zero-initialised. So "the accessor never names a plane the texture does not hold" (`graph.rs:3248-3250`) is false.**
- **Probe.** I added a throwaway `--ignored` test to `volume.rs` and removed it afterwards. It calls `show_ortho` with `Some(first)`, then `install_recovered`, then `rebind_volume_row`. `held_plane` answered `Some(first)` after each step, and the tick answered `Unavailable`. So nothing reports the stale identity today. The only thing protecting it is `stored_uploaded` keeping the row out of the tick.
- **Why it matters.** The protection lives in a different flag from the identity. Suppose a later change schedules a rebound row, or a caller reads `held_plane` outside a presented tick, for example to choose what to re-show. Then the accessor names a plane that the zeroed texture does not hold.
- **Other false or incomplete docs.**
  - The `held_plane` doc (`graph.rs:4361-4364`) lists when it answers `None` and leaves out recovery.
  - The `SlotState::held_plane` doc (`graph.rs:1124-1128`) says only a stack upload clears it.
- **Fix.** Clear `held_plane` wherever `stored_uploaded` is cleared, at `graph.rs:2266`, `:2726` and `:4836`. Alternatively, make `held_plane()` answer `None` unless `stored_uploaded` is true. Add a host GPU assertion after `install_recovered` and `rebind_stored` to the existing `the_recovery_rebind_does_not_refuse_stored_needs_rebind` (`volume.rs:8866`).

## Smells

**S1. The push decision is pinned inside `report_drawn` but not at its one call site. Gating the call on the report stays green everywhere, which is pass 9's S1 mutation moved up one line.**
- Mutation: `volume.rs:2247` became `if report.is_some() { self.report_drawn(viewport, id, cell_index, report); }`. `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib` passes 155 of 155.
- No browser row can see this mutation, because a correct run never produces an unmatched draw. A host test cannot reach the GPU arm either, because it is `unreachable!` off wasm32 (`volume.rs:2203-2205`).
- The caller still holds the computed `Option<PlaneStamp>`, so filtering on it is the natural edit.
- **Fix.** Fold `drawn_report` into `report_drawn`, so the call passes the decision's inputs `(cpu_slot, take_graph_drawn(draw), stamp)` and never a report it could filter. The host tests then call `report_drawn(.., false, None, request)` and read `NO_PLANE_MODE` back. Route the redraw pushes through the same method once D1's fix gives them a graph-read report.

## Mutations

| Mutation | Run | Result |
|---|---|---|
| `show_plane` skips `show_ortho` after the second draw and keeps the tick, `volume.rs`, `pkg-volume` rebuilt | `angle.mjs` | red at `waitPlaneReport(page, commitX)`, `mpr.mjs:1282` |
| `graph.rs:3458` keeps the first identity (`if state.held_plane.is_none()`) | `--ignored the_held_plane_identity` | red at `volume.rs:10173` |
| the push inside `report_drawn` gated on `report.is_some()` | `cargo test --lib` | red, `an_unmatched_drawn_frame_still_pushes_its_no_plane_event` |
| the call at `volume.rs:2247` gated on `report.is_some()` | `cargo test --lib` | **green**, S1 |
| the MPR select's `change` clears `selected`, `page.html:14167` | `angle.mjs` | red at the S2 assertion, "null !== 1" |
| probe: `show_ortho(Some(first))`, `install_recovered`, rebind | throwaway `--ignored` test | `held_plane` still `Some(first)`, D2 |

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | 288 pass, 140 ignored, 0 fail |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 155 lib (6 ignored), plus 5 and 4, all pass |
| the same, `--lib -- --ignored` on a real adapter | 6 of 6 pass, the new held identity test included |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 1 only for the absent `ci/wasm-volume-size.json`. Render 2,227,973 against a ceiling of 2,317,649, and decode, video and mpeg2 also inside their ceilings |
| `npx vitest run examples/folder-viewer` | 653 pass in 11 files |
| `npm run lint` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 1500 s | exit 0, the angle row, the focus and marks row and D8 green |
| `python3 scripts/guard_census.py` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2138 files |
| `cargo fmt --all --check` | clean |
