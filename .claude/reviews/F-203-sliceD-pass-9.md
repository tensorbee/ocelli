F-203 slice D pass 9: 1 defects, 2 smells, 0 nitpicks.

Verdict: not clean.

Reviewed HEAD 0703cc4d (fix round 8) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-8.md` and "Lead rulings after slice D review pass 8" (`.claude/plans/F-203-design.md:2085-2090`). This was a review only. Every mutation was applied in place, run, and then restored with `git checkout` of that one file. `pkg-volume` was rebuilt after each `volume.rs` mutation and once more after the last restore. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` was written at the worktree root.

The browser mutations ran in `rev-f203c-d9/angle.mjs`, which is HEAD's own `mpr.mjs` with `main` cut down to `observeObliqueAngles`, bounded with `with-timeout.sh`.

## The round's fixes

- **Pass 8 D1, re-ruled. Closed.** The row now asserts the field's own value and each shortcut's own observable (`mpr.mjs:1210-1240`, `:1277-1302`, `:1319-1327`). Each key alone was let past `typingTarget` (`page.html:12410`), and each run went red at an assertion naming that key:

  | Key let past `typingTarget` | Red at |
  |---|---|
  | Backspace | "the N2 refusal line never appeared after the Backspace" |
  | Delete | "the N2 refusal line never appeared after the Delete" |
  | `-` | "the leading - landed in the field, the type=number field's own badInput" |
  | ArrowUp | "the ArrowUp stepped the field to -29 and its change sent the oblique plane message" |

  The `angleRowUnchanged` helper and the zoom and still index claims are gone. The N2 branch (`page.html:12430-12433`) returns without `preventDefault`, so under the Backspace mutation the field still edits and the refusal line is what catches it, as the comment says. There is one weakness left, see S2.
- **Pass 8 D2. Not met**, see D1 below. The `ocelli-render` change compiles, is formatted, and keeps the existing callers working. `present_plane` is now generic over the upload's answer, and the `tests/ortho.rs` and `tests/oblique.rs` callers still pass. The render module measured 2,228,008 bytes against a ceiling of 2,317,649. The only failure in `pin_and_size_check.py --with-size` was the absent `ci/wasm-volume-size.json`.
- **Pass 8 S1. Behaviour closed, test weak.** `volume.rs:2276-2284` now pushes a presented event on every drawn frame, with `None` (`NO_PLANE_MODE`) when no record answers. `volume-worker.js:513-521` forwards it with no plane fields, and `volumeEvents` (`page.html:15460-15470`) re-asks the readout on it. The new vitest case goes red when `volumeEvents` skips an event whose `mode` is not an integer. The Rust half is not pinned, see S1.
- **Pass 8 N1. Closed.** `waitPlaneReport` compares against `Math.fround` of the message's angle (`mpr.mjs:1116-1117`).

## Defects

**D1. The draw report is still the request echoed back. `show_ortho`'s answer is the request's own extent, so the extent check cannot fail, and a skipped `show_ortho` whose answer is built from the request stays green.**
- **Where the answer comes from.** `show_ortho` passes `image.width` and `image.height` into `upload_stored_present` (`graph.rs:4325-4334`). That function returns `upload.width()` and `upload.height()` (`graph.rs:3304-3307`), and `Upload::from_extent` stores its arguments unchanged (`graph.rs:505-524`). So `OrthoUploaded` is always `image`'s own extent.
- **Why the check cannot fail.** `PlaneStamp::uploaded` compares that answer against the same `image` (`volume.rs:673-675`). At `volume.rs:4483` it returns `Some` whenever `show_ortho` returned `Ok`. The stamp it yields is the request's `PlaneStamp`, not anything the graph holds.
- **The type gives no protection.** `OrthoUploaded` has public fields (`ortho.rs:98-103`), so any path can build one.
- **The two consequences.**
  - A `show_ortho` that uploads the wrong samples at the requested extent still reports the requested angle.
  - A redraw path that skips `show_ortho` and builds its answer from `image` reports the request, which is pass 8's D2 again.
- **The mutations, both in `show_plane` after the worker's second draw, with `pkg-volume` rebuilt each time:**
  - Skip `show_ortho` and answer `OrthoUploaded { width: image.width, height: image.height }`. `angle.mjs` stays **green** and prints "D2: the draw tick's report names the committed angle". This is the ruling's own case, a skipped `show_ortho` with the tick kept.
  - Skip `show_ortho` and answer `OrthoUploaded { width: 0, height: 0 }`. `angle.mjs` goes red at `waitPlaneReport` (`mpr.mjs:1269`). That only shows the extent comparison runs, not that the answer names the uploaded plane.
- **Why the new host test proves nothing.** `the_draw_report_names_only_the_extent_the_upload_answered` (`volume.rs:10042`) sets `held` to 49 by 97 against a 2 by 2 image. No code path can produce that answer, because a real answer is the image's own extent.
- **These claims are false:**
  - The comments at `volume.rs:665-672`, `:681-686`, `:2183-2185`, `:2268-2275`, `:4429-4431` and `:4477-4482`.
  - The comments at `graph.rs:3237-3240` and `:4293-4297`, and at `ortho.rs:92-96`.
  - The comments at `mpr.mjs:1104` and `:1265-1268`, which say the report is "derived from what the graph uploaded, not from the request".
  - The ruling's "the row goes red".
- **Fix.** The plane's identity has to go into the graph with the upload and come back out of the graph after the tick.
  - Make the identity something the upload stores: an opaque plane token, such as the draw nonce or the `PlaneStamp` itself, passed into `show_ortho` and stored on the viewport's slot by `apply_upload_decision`.
  - After the tick, read that identity back through a graph accessor, for example `held_plane(id)`. Report what the accessor answers instead of `plane`.
  - Under the first mutation above, the graph then still holds the 0-degree token and the row goes red. Give `OrthoUploaded` private fields, or drop it, so the answer cannot be built outside the graph.
  - Add a host GPU test (ignored on the floor like its neighbours) asserting that the held identity after two `show_ortho` calls is the second one's.

## Smells

**S1. Nothing pins S1's "every drawn frame lands an event" at the push site. Putting the push back inside `if let Some(reported)` stays green everywhere.**
- Mutation: `volume.rs:2281-2284` restored to push only when the report is `Some`. `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib` passes 154 of 154. No browser row can see it, because a correct run never produces an unmatched draw.
- The host test `every_drawn_frame_reports_and_an_unmatched_one_reports_no_plane` (`volume.rs:10011`) only exercises `drawn_report` (`volume.rs:720-728`), which is a two-arm match. It does not touch the decision to push.
- The vitest case pins the page half only.
- **Fix.** Move the push into a worker method that takes the report and always pushes, for example `report_drawn(viewport, id, cell_index, report)`. Add a host test that calls it with `None` and reads the ring record's mode back as `NO_PLANE_MODE`, and one with `Some` that reads the angles back. Then the mutation above has a test to turn red.

**S2. The delete keys' only observable depends on the mark still being selected when they fall, and the row asserts the selection only on the stack image, before the mode changes.**
- `mpr.mjs:1169-1170` asserts `selected !== null` before `coronal` and `oblique`. N2's refusal line is written only `if (selected != null)` (`page.html:12425`).
- Suppose a later change clears the selection on entering an MPR mode. Pass 8 measured exactly that in a 2 by 1 layout, where activating the MPR cell cleared it. Then the Backspace and Delete bypass mutations write nothing and the row passes. That is pass 8's D1 come back.
- The comment at `mpr.mjs:1152-1157` says the selection is what makes the refusal line live, but nothing checks that it is live at the keys.
- **Fix.** After `angleInput.click()` at `mpr.mjs:1210`, and again before the vertical field's Backspace at `:1323`, assert `selected === selectedBefore`, with a message naming it as the delete keys' precondition.

## Mutations

| Mutation | Run | Result |
|---|---|---|
| Backspace alone past `typingTarget`, `page.html` | `angle.mjs` | red, the Backspace's N2 line assertion |
| Delete alone past `typingTarget` | `angle.mjs` | red, the Delete's N2 line assertion |
| `-` alone past `typingTarget` | `angle.mjs` | red, the leading `-` badInput assertion |
| ArrowUp alone past `typingTarget` | `angle.mjs` | red, the ArrowUp's -29 step assertion |
| `show_plane` skips `show_ortho` after the second draw, answer built from `image`, `volume.rs`, `pkg-volume` rebuilt | `angle.mjs` | **green**, D1 |
| `show_plane` skips `show_ortho` after the second draw, answer 0 by 0, `pkg-volume` rebuilt | `angle.mjs` | red at `waitPlaneReport` (`mpr.mjs:1269`) |
| the push at `volume.rs:2284` moved back inside `if let Some` | `cargo test --lib` | **green**, S1 |
| `volumeEvents` skips an event with no integer `mode`, `page.html` | vitest `page-volume.test.ts` | red, "re-asks the readout on every presented event, the unmatched one included, S1" |

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | 288 pass, 140 ignored, 0 fail |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 154 lib (5 ignored), plus 5 and 4, all pass |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 1 only for the absent `ci/wasm-volume-size.json`. Render 2,228,008 against a ceiling of 2,317,649, and decode, video and mpeg2 also inside their ceilings |
| `npx vitest run examples/folder-viewer` | 653 pass in 11 files |
| `npm run lint` | exit 0 |
| `npx tsc --build --force` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 1500 s | exit 0, the angle row, the focus and marks row and D8 green |
| `python3 scripts/guard_census.py` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2137 files |
| `cargo fmt --all --check` | clean |
| duplicate declaration scan of `page.html` | no duplicates, exit 0 |
