F-246 slice C, pass 2: 3 defects, 2 smells, 2 nitpicks. Verdict: not clean.

# F-246 slice C, independent review, pass 2

Commit 2157e67a, fix round 1, read as `git show 2157e67a` against
.claude/reviews/F-246-sliceC-pass-1.md and "Lead rulings after slice C review
pass 1" in .claude/plans/F-246-design.md. Review only. Every mutation below
was restored with `git checkout`, the probes ran from a scratch directory
outside the worktree against the release viewer built from this tree, and no
tracked file was changed apart from this report. A `target/f216-runs`
directory that `cargo test` created at the worktree root was removed, and so was the one the gate created.

## Pass 1 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed | `adoptGrey` (`page.html:7023`) commits a Nearest trial on the source-size reply. Probe: Linear then Nearest reads select "0", interpolation 0, trial null, backing 32x32. Mutation red at its own row. |
| D2 | Code closed, row vacuous | `loadSeries` resets the pair (`page.html:5985`). Probe: Linear on series 1, then series 2, reads select "0". The suite's row cannot see it, D3 below. |
| D3 | Not closed | The refusals and the hide hold, the "never draws from the target raster" half does not, D2 below. |
| D4 | Not closed | The zoom gesture refuses before the scale changes. Two other paths still blank the cell, D1 below. |
| D5 | Closed | The retryable branch re-queues the same trial (`page.html:4159`) and the four `page-remote.test.ts` rows drive `remoteChooseInterpolation` and the restore through the real queue and RAF flush. Mutation: removing the re-queue turns the retry row red. The race row, N1 below. |
| D6 | Closed | The colour leg now waits for the trial's publish to change the checksum and asserts a channel-wise border blend. Pass 1's worker mutation is red at `interpolation.mjs:1440`. |
| S1 | Code closed, unpinned | `chooseWindow`'s trial view carries `rotation`. S1 below. |
| S2 | Closed | AC1's 2x2 fixture draws 139 at target 1x1 on the real canvas (`interpolation.mjs:1111` onward). Hand check: 0.25 * (0 + 100 + 200 + 255) = 138.75, byte 139, PS3.3 C.11.2.1.3.2's identity LINEAR_EXACT 127.5/255. |
| S3 | Closed | `layoutViewport` sets `pixelated` at every extent. Screenshot probe of a 256x256 one-pixel checkerboard drawn Nearest at scale 0.5 and 0.37: every device pixel is 0 or 255, none between, so the browser adds no smoothing under minification. |
| S4 | Closed | `page-video.test.ts` drives the real `chooseInterpolation` to "Not available on a video frame." with no pump call. |
| N1 | Closed | Three interior sample points, pixel equality across rotation and flip, the linked viewport's bytes, and three blended points in the zoomed raster. |
| N2 | Closed | The readout's value is asserted as 2 * (column - 1). |

## Defects

**D1. The cap refusal covers the zoom gesture alone, so two reachable paths
still blank the cell.** The check sits in `zoomAt` (`page.html:9771-9790`)
and nowhere else, while `chooseInterpolation` (`:6946`) and `copyZoom`
(`:15274`) both raise the display target without it. Probe on a 32x32 ramp
in a 2x2 grid at DPR 1, fit 12.61:

- Nearest cell zoomed three times by 4 to scale 504.4 (Nearest sends no
  display request, so `zoomAt` admits it), then Linear chosen: target
  16140 square, the cell reads fault "the display target is larger than this
  preview will draw", stage hidden, select back to "0". The last usable
  frame is gone.
- Cell 1 committed Linear at fit, cell 0 Nearest, zoom link on,
  `zoomCentre(cell 0, 4)` three times: cell 1 takes scale 504.4 through
  `copyZoom`, then reads the same fault with its stage hidden, still
  select "1".

By reading, one to one under Linear on a frame whose device extent passes
8192 by 8192 and a DPR change in free zoom reach the same fault, not probed.
The ruling is "A Linear request over the capacity limit refuses before any
geometry changes ... the cell keeps its last usable frame", the state table's
row is "Unsupported source/mode or overlarge target: No configuration or
canvas mutation", and More's "A refusal keeps the committed mode and the
last usable frame" and README's and Use's "each keeping the last usable
frame" are false for both paths. The fix is the one derivation
`displayRequestFor` checked at every point that commits a target, the choice
and the link included, not at the gesture alone.

**D2. The lens guard reads the mode, not what the grey holds, so the lens
draws from the target raster while a Nearest trial is in flight.**
`renderLens` (`page.html:11007`) refuses when the trialled or committed mode
is Linear. Choosing Nearest from a settled Linear sets `interpTrial = {mode:
0}` at once while `vp.grey` stays the Linear target raster until the
source-size reply lands. Any `renderLens` in that window passes the guard
and paints `lensSource(vp)`, which is the raster, through source
coordinates. Probe, stored (8x + 5y) mod 256 on 32x32 under the identity
window, lens placed at image point (16.5, 16.5), stored (8 * 16 + 5 * 16) mod
256 = 208: placed under Nearest the centre reads 208, under Linear it is
hidden, and in the same task as the Nearest choice a `zoomAt` by 1.05, a
real wheel or key zoom's path through `layoutViewport`, shows the lens with
centre 4. It reads 208 again once the reply lands. The ruling's "It never
draws from the target raster" does not hold. The suite cannot see it: with
the whole guard removed, view-tools.mjs's `discUnchanged` still prints true
(only `hiddenUnderLinear` goes red), because it reads a disc that was never
redrawn rather than a disc drawn after the switch. A guard on the grey
itself, `vp.grey.sourceWidth != null`, beside the mode would close it.

**D3. D2's browser row passes with D2's fix reverted.** Mutation: the three
reset lines in `loadSeries` removed. interpolation.mjs stays green, all 21
cases. The row runs after the D1 row, which leaves cell 0 committed
Nearest, so loading series #2 into it starts Nearest with or without the
reset, and the comment "Cell 0 carries the settled state from the legs
above" names a Nearest state. The same mutation under the reviewer probe,
Linear chosen first, reads select "1", interpolation 1, backing 404x404 on
the new series. The row needs a settled Linear (and ideally a pending trial)
immediately before the series change.

## Smells

**S1. S1's fix is unpinned.** Removing `rotation: vp.rotation` from
`chooseWindow`'s trial view (`page.html:9281`) leaves interpolation.mjs
green. Pass 1's mutation (forcing the trial's `interpolation: 0`) was green
for the same reason: no row asserts that a window choice under a committed
Linear sends one display request carrying the target.

**S2. README and Use do not state the lens refusal under Linear.** More
gains the sentence in its planar rotate and lens paragraph. README's
interpolation paragraph (`README.md:176-185`) and Use's sampling paragraph
(`use.html:733`) list the waveform, video, undrawable and cap refusals and
omit the lens, which is a user-visible interaction of this story's selector.

## Nitpicks

**N1. The D5 race row pins the behaviour through the choice epoch, and its
comment names the generation.** With the generation equality in the restore
(`page.html:4137`) replaced by `batch.owner.interpSent` alone, all 192
page-remote rows stay green, as the implementer reports. The newer choice
goes through `remoteNextChoice` (`:3971`), which deletes the old batch's
pending entry, and every frame step does the same (`:3061`), so an old
failure never reaches the handler and the generation comparison is
unreachable defence today. The row still pins what the amendment asks, that
an old failure racing a newer intent never rolls the selector back, since
both trials are Linear and a rollback would read 0. Its comment, "the
failed generation is no longer the newest intent", should name the epoch
that actually drops the reply.

**N2. The lens's refusal sentence stays on the status line after the lens
shows again.** Probe: after Nearest returns and the lens redraws at (16.5,
16.5) with centre 208, the status line still reads "The lens is not
available while linear display interpolation is selected, because its
sampling is nearest only."

## Mutations

- D1 commit acceptance, the `else if (vp.interpTrial && vp.interpTrial.mode
  === 0)` branch removed: red, `interpolation.mjs:956` times out waiting for
  the selector to follow Nearest, the D1 row's own wait.
- D2 series reset, the three lines in `loadSeries` removed: green, D3.
- D3 lens guard, `renderLens`'s Linear branch disabled: view-tools.mjs red,
  "hidden under Linear false", "AC2: the lens's linear-unavailable case does
  not hold". `discUnchanged` stayed true, D2.
- D4 cap order, the scale committed before the cap check: red, "the refused
  zoom changed no scale", 504.375 against 201.75.
- D5 generation guard removed: green, N1. D5 re-queue removed: red, "retries
  a retryable refusal with the same trial instead of failing the owner".
- D6, pass 1's worker mutation (mode 0 for a non-monochrome publication):
  red, `interpolation.mjs:1440` times out on the colour checksum.
- S1, `rotation` removed from the window trial view: green, S1.

## JavaScript arithmetic

None added. `DISPLAY_TARGET_CAP` compares the integer product of the extent
`displayRequestFor` already derives, and the lens and series changes are
state. The binary32 blend mirror is in the test, deriving expected bytes
from stored values.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c-rev` (the gate on
`target-f246c-rev-wasm`):

- `cargo test -p ocelli-folder-viewer`: 643 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean,
  apart from the `ritk-codecs` dependency's four unused functions.
- `cargo fmt --all --check`: clean.
- `npm run lint` and `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `node examples/folder-viewer/tests/browser/interpolation.mjs`: green, 21
  cases.
- `node examples/folder-viewer/tests/browser/view-tools.mjs`: green, the AC2
  lens-under-Linear row live.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, view-tools.mjs and interpolation.mjs both reached and passing in the arm. Its run left a `target/` at the worktree root, removed.
- `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean.
- The duplicate declaration scan of page.html: clean.

F-246 slice C, pass 2: 3 defects, 2 smells, 2 nitpicks.

Verdict: not clean. D1 leaves the cap refusal on one of three reachable
paths and the user documents false for the other two, D2 leaves the lens
drawing from the target raster for the length of a Nearest trial, and D3
leaves the new-series ruling without a row that would fail without it.
