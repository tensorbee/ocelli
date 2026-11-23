# F265 geometry browser preflight, pass 2

**0D / 0S / 4N** in the local-route AC15 and AC16 geometry observer after the pass 1 repairs. The defect and the three smells are closed in substance, and the one numeric bound the repair introduces was re-derived here rather than taken from the comment. The registration line at `bin/ocelli.sh:352` is correct.

Reviewed composition tree `ae7f7d6ec2e90a77d0aa6fa7d794fb454663e4ac` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-geometry.mjs`, SHA256 `142ec7b9badcb50f184230680c534ef5b5bdd7462d9bf4e8c01ca2d9fcbcb725`, 349 lines, read as the diff from the pass 1 blob plus surrounding code. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. The receipt `results-after-review.json` and `waveform-geometry-repair-run5.log` were read, not rerun.

## The pass 1 repairs, checked

D1, exact grid position. `columnRedCentres` at lines 111 to 121 sums the red channel of red-only pixels over the four columns `floor(x) - 1` to `floor(x) + 2`, subtracts the same sum of a control column twelve pixels to the right, and takes the red-weighted centre. Line 148 asserts it within 0.02 of the plan formula. The bound is derived, not fitted. With `R` the line's red level, 127 for a major and 63 for a minor, and per-row rounding errors `e1, e2` of at most one half, a line split with coverages `c1 + c2 = 1` has centre error `(c1 e2 - c2 e1) / R`, at most `0.5 / R`, so `0.0079` for a minor and half that for a major. The same rounding applies to every row of a column because every row has the same coverage, so the errors do not average out, which is why the bound is per column and not per row. The horizontal rows crossed by a vertical line composite the two reds, but they scale both columns alike, and the trace and baseline rows are excluded in the line columns and the control column alike, so neither biases the centre. The run 5 log's residuals are 0.005 at 239.52, 0.008 at 179.04, 0.003 at 418.56 and 0.007 at the minor 143.712, all within `0.5 / 63`. A line one column off misses by one pixel, a half-pixel snap by at least 0.26, so both wrong implementations of pass 1 now fail. The control column at `floor(x) + 12` is mid-gap at every pitch in use, 23.95 and 47.9 px. Closed.

S1, width 3 versus 2.5. Line 235 asserts the two edge rows of the width 3 stroke read 127 or 128. The plateau is at integer row 90 and rows 88 and 91 are black, since the amplitude minors sit at 78 and 102, so a half-covered white edge over black is 127.5 under either rounding, a quarter edge is 64 and a three-quarter edge is 191. A width 2 stroke has no edge row. Closed. The one-pixel edges read 112 and 113, reported at 215 to 217 and in the log, not pinned, with the reason stated. Chromium's thin-line coverage is outside the plan and the file says so.

S2, strokes inside the frame. Every stroke carries `inRaf` from a wrapper that sets and clears the flag around the callback (171 to 180), and `strokesInRaf` is asserted at 232 and 312. Closed, with N3 below.

S3, the post-layout geometry. Lines 324 to 333 assert the owner extent equals the real canvas, the canvas is narrower, the plateau is at 0.6 of the narrower lane and the view equals the batched view. Closed, with N4 below.

## N1. The `majors` lists compare the test's formula to literals

Stands from pass 1 and is now harmless. The `centres` field is the measurement and the `majors` list is documentation of the view. One comment would prevent a reader taking the latter for the former.

## N2. The pan expectation mirrors the implementation's operation order

Stands from pass 1. Line 297 writes `50 * span / width`, the product's order at page.html 5450. Equal here, worth the comment.

## N3. `strokesInRaf` is asserted on two of the five redraw snapshots

Lines 232 and 312 assert it after the width change and the batched zoom. The grid toggle, the single zoom and the pan snapshots carry the field and do not assert it. Cheap to add.

## N4. The post-layout time grid is not measured at the new width

Lines 324 to 333 show the view persisted and the plateau redrew at the new lane height. The grid columns at the narrower width, which was the point of the pass 1 challenge, are not measured. By reading, `preflightWaveform` recomputes `timeGridPx` from `deviceWidth` and `span` on every call (waveform.ts 1055 to 1060), so it holds, and `assertTimeGrid` at the new width with the held view would make it observed.

## What holds

Everything in pass 1's "what holds" still holds. The four author-side false starts in the receipt were the author's own goldings, two on the thin-line edge values and one on which view to compare after the layout, corrected without touching the product. The AC16 placement clause is now observed to the 8-bit quantisation bound, which is as exact as a pixel read can be.
