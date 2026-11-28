F-203 slice D pass 7: 2 defects, 1 smell, 2 nitpicks.

Verdict: not clean.

Reviewed HEAD 7e8e7232 (fix round 6) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-6.md` and "Lead rulings after slice D review pass 6" (`.claude/plans/F-203-design.md:2070-2075`). This is a review only and nothing was fixed. Every mutation was applied in place, run, and restored with `git checkout` of that one file. `pkg-volume` was rebuilt after the Rust mutation and again after its restore. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` was written at the worktree root.

Browser evidence came from the standing `mpr.mjs` and from scratch probes in `rev-f203c-d7`, built on the pass 6 copy of `mpr.mjs`'s fixture and helpers (`lib.mjs`):
- `probe-keys.mjs`: a real rectangle mark drawn on the stack image and left selected, then coronal, then oblique, then a click on `.mpr-angle-x` and the keys Backspace, Delete, `-`, `2`, `5`, ArrowUp, ArrowUp, ArrowDown and Enter, with `deleteSelected` wrapped to count calls. Then the field is blurred and Backspace is pressed on the page as a control.
- `probe-ink.mjs`: the same mark, then oblique, reading the ink layer and the marks panel.
- `probe-fp.mjs`: the angle row's own keystrokes, with the bitmap's extent, nonzero count and hash read before and after.
- `mpr-reduced.mjs`, `mpr-angle.mjs` and `mpr-n1.mjs`: HEAD's own `mpr.mjs` with only the tier row and the angle row, only the angle row, and only the tier row, so a mutation reruns the row it targets.
Each viewer was stopped by the PID it printed.

## The round's fixes

- **Pass 6 D1, a typed angle commits.**
  - `typingTarget` admits `number` (`page.html:12490`).
  - Measured in `probe-keys.mjs` with a mark selected (`selected` 1, one mark) and the field focused:
    - Backspace and Delete edited the field, `deleteSelected` ran 0 times and the mark stayed.
    - `-`, `2`, `5` typed `-25`. The zoom stayed `fit,0,0,20.17` and no window message went out.
    - ArrowUp, ArrowUp, ArrowDown stepped the field to -24, -23, -24. `mprIndex` stayed 16. Each step fired `change` and sent its own plane, `[4,-24,0,16]`, `[4,-23,0,16]`, `[4,-24,0,16]`.
    - After Enter the facts grid was 49 by 101.
  - Control: with the field blurred, the same Backspace ran `deleteSelected` once and the mark count fell to 0. So the probe can see the shortcut, and the fix is what stopped it.
  - The page's other number inputs are `#spline-scale` (`page.html:1106`) and the waveform line width (`page.html:6253`). Both used to lose their digits to `chooseRow` too, so for both the change is a fix. What a reader will notice is N1.
  - Mutation: restoring the old `typingTarget` in `page.html` turns the angle row red at "the 30 degrees typed into the horizontal field sent the oblique plane message carrying the angle, D1". So the row goes red with `typingTarget` restored, as the ruling asks. Of the row's "unchanged" assertions, only the window message and window row watch that path, see D1.
- **Pass 6 S1, each canvas-table rejection has its own name.**
  - `ResizeRejection` (`canvas_rejection.rs:19-41`) carries the table's six causes. `canvas.rs` constructs each one at its own site (`canvas.rs:138`, `150`, `154`, `165`, `169`, `178`, `187`).
  - `resize_surface_refusal` and `surface_error_refusal` (`volume.rs:466-508`) match on the type, not on a string. Only `ExtentUnavailable` maps to `oversize-surface`. `NotAttached` and the table's missing row share `no-surface`, which is the same cause.
  - Codes 49 to 58 are new. `code()` now has 57 arms over codes 2 to 58 with no duplicate, and `REFUSAL_NAMES` has no duplicate key.
  - `Display` gives the same strings the export returned before, so `resizeOffscreenCanvas`'s page callers see no change.
  - No `unsafe` and no `wasm_bindgen` in the new module. `scripts/unsafe_allowlist_check.py` is clean. The module is gated `render-worker` plus `any(test, wasm32)`, the same gate as `volume` (`lib.rs:88`), and `volume-worker` enables `render-worker` (`Cargo.toml:181-182`).
  - `SurfaceError::Create` comes only from `create_surface`, and the resize never calls `create_surface` (`graph.rs:2530-2551`, `gpu.rs:365-391`), so code 58 cannot be reached from the resize. It does no harm.
  - Mutations: mapping `FormatDiffers` to `oversize-surface` turns the Rust test red at `volume.rs:7049`, left "oversize-surface", right "surface-format". Spelling `REFUSAL_NAMES` 52 `tier-c-nodevice` turns both vitest rows red. What the host test cannot reach is S1.
- **Pass 6 S2, the angle row reads the bitmap.** `planeFingerprint` (`mpr.mjs:430-444`) and the two `notEqual` assertions (`:1211`, `:1243`) are present and green. They do not watch what the ruling asked for, see D2.
- **Pass 6 N1, the marker line.** `GPU_COUNT_WRAP` prints `installed` or `absent` first. `observeTier` asserts the marker before either branch, and the tier C branch keys on `absent` or on every adapter answering null. Mutation: the route pattern renamed to `**/volume-worker-renamed.js` turns the tier row red at the marker assertion, "got []". Closed.

## Defects

**D1. The angle row says the zoom, the still index and the marks are unchanged. Its keystrokes cannot change any of the three, so those assertions watch nothing.**
- The row types Backspace, `3`, `0`, Tab, then Backspace, `1`, `5`, Enter (`mpr.mjs:1158-1161`, `1217-1220`). It never draws or selects a mark, and it never presses an arrow or `-`.
- With the old `typingTarget`:
  - Backspace calls `deleteSelected` only when `selected != null` (`page.html:12424-12428`). Nothing is selected.
  - `0` calls `fitView`, and the cell is already in `fit`.
  - No key in the row is an arrow or `-`.
  - So `zoomAfter` (`:1193-1199`), the still index (`:1189-1190`, `:1235-1236`) and `noteCount` (`:1200-1202`, `:1237-1238`) would pass on the pre-fix page. Only the window row, the window message and the missing plane message actually watch the defect.
- Measured: a mutation that puts `if ((event.key === "Backspace" || event.key === "Delete") && selected != null) { event.preventDefault(); deleteSelected(); return; }` ahead of the `typingTarget` guard. That restores pass 6's mark-deleting Backspace for exactly the keys the row's message names. The angle row stays green and prints "leave ... the marks unchanged".
- The message "Backspace never reached deleteSelected" (`:1201-1202`) and the closing line's "the zoom and the marks unchanged" are claims the row cannot fail. The ruling's list, "the window row, the still index, the zoom and the marks", asks for each one to be watched.
- **Fix.**
  - Before entering oblique, draw one mark on the stack image and leave it selected. `probe-keys.mjs` shows it stays selected through coronal and oblique, and that Backspace on the page deletes it.
  - Type keys that reach each guarded branch: Backspace and Delete with that mark selected, a leading `-` (`-30`, the zoom branch), and one ArrowUp (the still index branch, and in the field it steps the angle).
  - Assert the mark count, `selected`, the zoom and `mprIndex` after each one.

**D2. The bitmap assertion stays green when the new plane is never drawn. The facts change, the page resizes the cell, and the resize alone changes the fingerprint.**
- `planeFingerprint` hashes `WxH` plus the red bytes (`mpr.mjs:430-444`). The row asserts only that it differs from the 0-degree hash (`:1211-1213`, `:1243-1245`).
- A new angle changes the facts grid, 49 by 97 to 49 by 99. The page then sends a resize (`out ["plane","status","resize","status"]`), the bitmap goes from 358 to 350 wide, and the resize glue's refit and tick (`volume.rs:3992`) redraw the held plane, whatever it is.
- Mutation: in `show_plane` (`volume.rs:4220-4261`), skip `show_ortho` and the tick on every draw after a worker's second, answering `Ok(true)`. That is "a skipped tick or a present that never lands", pass 6 S2's own scenario. `pkg-volume` was rebuilt.
  - The angle row is green and prints "S2: the redrawn bitmap left the 0-degree draw".
  - `probe-fp.mjs` shows what the reader saw. HEAD's 30-degree draw is 350 by 709 with 151,200 nonzero pixels, hash `87becb3a`. The mutant's is 350 by 709 with 228,144 nonzero pixels, hash `b3273616`: the 0-degree plane, refit to the new box.
  - Restored and rebuilt. The probe on the restored build reproduced HEAD's numbers.
- So the comment at `mpr.mjs:425-429` and `:1203-1205`, "a defect that answers new facts and leaves the canvas on the old draw ... is red here", is false for the stretched old plane.
- **Fix.** Assert something about the drawn pixels that the angle sets and a refit cannot copy. The tier row's own method is one choice: read `pixelAt` at a device position the test computes from the 30-degree facts, inside an absent region the 0-degree plane fills. The other is the nonzero fraction of the bitmap set against the facts' absent fraction, with the tolerance measured by the implementer. Then confirm the row goes red under the mutation above.

## Smells

**S1. The comments say the canvas table's rejections are pinned on the host. Only the map is. Which variant each `canvas.rs` site constructs is watched by nothing.**
- `canvas_rejection.rs:6-10` and `lib.rs:66-70` say the volume module's host map test pins "the glue's refusal map and the canvas table's own rejections ... against each other".
- `canvas.rs` compiles only for wasm32 (`lib.rs:42`). The host test builds each `ResizeRejection` by hand (`volume.rs:6982-7072`) and never reaches `resize_offscreen_canvas_checked`.
- So a later edit that makes the borrow failure at `canvas.rs:138` return `NoSurface`, or the tier C guard at `:150` return `TableBusy`, compiles everywhere and leaves every test green. No browser row drives any of the ten new codes either. This is reasoned from the gates and was not run as a mutation.
- The ruling asked for the map test only, so this is not a defect. Either narrow the two comments to "the map is pinned", or move the decision each site makes (borrow failed, tier C, row missing) into a host-compiled function in `canvas_rejection.rs` that returns the variant, with one host test per site.

## Nitpicks

**N1. Focus stays in an angle field after Enter, so the arrow keys a reader uses to step slices step the angle instead, and each step sends a plane.**
- Measured: after the commit, ArrowUp and ArrowDown changed the angle by one degree each, and each step sent `[4, h, 0, 16]` (`probe-keys.mjs`). Space no longer plays and letter tool keys do nothing until focus leaves.
- This is the browser's normal behaviour for a number field, the same as `#spline-scale` and the waveform width now have. It is new to this route because the field used to lose every key. Blurring the field on Enter would give the shortcuts back after the commit.

**N2. Backspace on an MPR cell still deletes the stack image's selected mark, which the cell does not draw.**
- In oblique the ink layer is hidden (0 by 0, `checkVisibility` false), and the marks panel still lists the rectangle (`probe-ink.mjs`).
- With focus off the field, Backspace deleted it (`probe-keys.mjs` control). `deleteSelected` (`page.html:11819-11831`) has no `mprCell` check, while the mark tools refuse on an MPR cell (`page.html:9728`).
- This is not this round's regression. The panel shows the mark, so the deletion is not invisible. It is a mark edit on a cell where marks are otherwise refused, and clearing `selected` on entry to an MPR mode, or refusing the delete there with the same status the tools give, would make the two agree.

## Mutations

| Mutation | Row | Result |
|---|---|---|
| D1 (pass 6): `typingTarget` without `number`, `page.html` | `mpr-angle` via `mpr-reduced.mjs` | red, "the 30 degrees typed into the horizontal field sent the oblique plane message carrying the angle, D1" |
| Backspace and Delete with a selection run `deleteSelected` before the `typingTarget` guard, `page.html` | same | **green**, D1 |
| `show_plane` skips `show_ortho` and the tick after a worker's second draw, `volume.rs`, `pkg-volume` rebuilt | `mpr-angle.mjs` | **green**, D2 |
| N1: the counting route renamed `**/volume-worker-renamed.js` | `mpr-n1.mjs` (tier row) | red at the marker assertion, "got []" |
| S1: `FormatDiffers` mapped to `oversize-surface` | `cargo test ... --lib the_resize_refusals` | red at `volume.rs:7049` |
| S1: `REFUSAL_NAMES` 52 spelled `tier-c-nodevice` | vitest `volume-worker.test.ts` | red, "keeps a resize rejection the vocabulary names with its own code" and "pins the refusal vocabulary the ring's codes name" |

Each was restored with `git checkout` of the one file. After the `volume.rs` restore `pkg-volume` was rebuilt with `bin/ocelli.sh wasm-volume`, and `probe-fp.mjs` on that build reproduced HEAD's 151,200 nonzero pixels. The `page.html` mutants were served by a release viewer that cargo rebuilt. The standing `mpr.mjs` run below came before every mutation.

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`, and browser runs were bounded with `with-timeout.sh`.

| Command | Result |
|---|---|
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 149 lib (5 ignored) plus 5 and 4 pass |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 900 s | exit 0, the tier row gpu 1 with 3 adapter requests and 2 device opens, the angle row green, D8 green |
| `npx vitest run examples/folder-viewer` | 650 pass in 11 files |
| `npm run lint` | clean |
| `npx tsc --build --force` | exit 0 |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/prose_check.py` | clean over 2135 files |
| `cargo fmt --all --check` | clean |
| `python3 scripts/unsafe_allowlist_check.py` | clean |
| duplicate declaration scan of `page.html` | no duplicates |
