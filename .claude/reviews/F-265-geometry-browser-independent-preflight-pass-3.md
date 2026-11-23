# F265 geometry browser preflight, pass 3

**0D / 0S / 3N** in the local-route AC15 and AC16 geometry observer after the pass 2 nit N3 repair. The repair is complete and the removal of the drag's single-frame assertion is justified. Three nits stand from earlier passes, none of them a gap in what the row claims. The registration line at `bin/ocelli.sh:352` is unchanged and correct.

Reviewed composition tree `512b29089fb6076a821c972ea48cd73cee8457e9` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-geometry.mjs`, SHA256 `5520077f20626e5db62ae450bfb4c75698699c6d3573d9e9e1d4e2d3e43db46a`, read as the six-line diff from the pass 2 blob plus surrounding code. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. The receipt `results-pass2.json` and both pass 2 run logs were read, not rerun. The run 2 log's centres and edge rows are identical to the pass 2 log's, as they should be for a change that adds assertions and removes one.

## The pass 2 repair, checked

N3. `strokesInRaf` is now asserted on every snapshot: the width change at 232, grid off at 246, the single zoom at 283, the pan at 300 and the batched zoom at 312. Closed.

The drag's `frames` assertion was removed at 296 to 300 with the reason stated. The pass 2 run 1 log shows it reading 2, and a Playwright drag is a pointer down, a pointer move and a pointer up across frames, each of which may queue its own draw, so one redraw was never the claim for a drag. The plan's "one batched update per animation frame" is still observed for the drag through `strokesInRaf`, and for same-task gestures through the batched wheel at 309 to 312. Correct removal, not a weakening.

## N1. The `majors` lists compare the test's formula to literals

Stands, harmless, the `centres` field is the measurement.

## N2. The pan expectation mirrors the implementation's operation order

Stands, equal here, worth the comment.

## N4. The post-layout time grid is not measured at the narrower width

Stands as a nit with the author's reason, fewer than four interior lines at that span and width for the discriminator's precondition at 132. The view persists and the plateau redraws at the new lane height (324 to 333), and the grid recomputes from `deviceWidth` on every preflight by reading.

## What holds

Everything in the pass 1 and pass 2 "what holds" sections still holds. The AC15 and AC16 observations are complete for this file's scope: exact stroke widths from the real commands and the pixel edge rows, grid off, repeated reset, grid positions within the 8-bit quantisation bound before and after a zoom and a pan, every stroke inside an animation frame, one redraw for same-task gestures, the view in seconds persisting through a layout change, and the other cell untouched.
