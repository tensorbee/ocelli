F-246 slice C, pass 5: 2 defects, 0 smells, 1 nitpick. Verdict: not clean.

# F-246 slice C, independent review, pass 5

Commit 80b1bafa, fix round 4, read as `git show 80b1bafa` against
.claude/reviews/F-246-sliceC-pass-4.md and "Lead ruling after slice C
review pass 4" at the end of .claude/plans/F-246-design.md, then the whole
slice as `git diff 20e5d5a0..HEAD` over the viewer, README.md and
bin/ocelli.sh against the plan's state transitions and display geometry
contract. Review only. No tracked file was changed apart from this report.
Every mutation was applied to the served page text only, through a
Playwright route over `/` in a scratch copy of interpolation.mjs whose rows
are otherwise verbatim, so the worktree was never edited. The copy ran
green unmutated as the control. The probes ran from a scratch directory
against the release viewer built from this tree. The `target/` at the
worktree root that the cargo tests left was removed.

## Pass 4 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed | `requestGrey` refuses at `page.html:7748` before any header is built, and it is the only writer of the display headers (`:7781-7783`) and the only caller of `postPreview` (`:7794`). Its callers: `fetchGrey` (`:7671`, `:7688`), which serves the thumbnail (`:5928`, `PLAIN_VIEW`, no `interpolation`, so `displayRequestFor` returns null), the pump (`:6820`, also checked at `:6804`), the video tile (`:8164`, video derives none) and the window trial (`:9440`, checked at `:9372`); then directly the prefetch (`:7925`), the still tile (`:8167`) and the live drag (`:9866`, checked at `:9850`). Every path derives the same `view` the headers are built from, so none can send an over-cap Linear request. The prefetch at ratio 2: the new row is green, and with the chokepoint removed it goes red, "the scroll's prefetch sends no display request over the cap". |
| D2 | Closed for the scroll | The mark at `:6815` and the layout's honour at `:8710`. Mark forced false: red, "the cleared refusal draws the image the scroll named". Layout honour removed: red, same assertion. The loop question below. A held change on the image already drawn is not covered, D1 below. |
| S1 | Closed | `scheduleLive`'s guard (`:9850`) removed: red, "the mid-drag refusal names the sentence at the live tail's re-ask". The fixed delay is judged below. |
| N1 | Closed | `enterOneToOne`'s comment (`:9099-9106`) matches `copyZoom`'s refusal at `:15450-15451`. |
| N2 | Closed | README, Use and More now state the refused ratio's layout. N1 below on one word of it. |

## The loop question, D2's honour

`honourOwedDraw` (`:6913`) does not ask the cap, so a layout during a held
refusal with the mark standing clears it and runs the pump, which refuses
and sets it again. That cannot recurse: `pumpMain` sets `mainBusy`
synchronously before its loop (`:6735`), the layout's honour runs only when
`!vp.mainBusy && !vp.liveBusy` (`:8708`), and the pump's tail waits on the
refusal (`:6895-6896`). Probe at ratio 2 with the mark standing after an
ArrowDown: over 2 seconds idle and then 20 pointer moves over the canvas,
zero status-line mutations and zero preview requests. The tail's refusal
check is load-bearing: removed, the row goes red, "the cleared refusal
draws the image the scroll named", painted 0, because the pump's tail
re-asks into the same synchronous refusal and the mark is lost.

## S1, the fixed 1500 ms route delay

From `liveBusy` true to the ratio change returning took 117, 123 and 130 ms
over three runs, against the 1500 ms hold. I then injected a stall before
`changeRatio` in a scratch copy. At 1.6 s and at 3.4 s the unmutated row
stayed green, and with the `scheduleLive` guard removed it stayed red,
because the tail's re-ask still reaches the guard after the ratio change.
So the delay does not make the row flaky under the load I could simulate,
and it does not let it pass vacuously. A deterministic hold, a route that
awaits a promise the row resolves after `changeRatio`, would drop the wall
clock and costs a few lines, but I record no finding against it. The row
has a weaker assertion than its name, D2 below.

## Probes

The suite's own fixture: the 32x32 ramp A series of four images, cell 0
committed Linear, zoomed twice by 4 to the 6456 square target, active,
ratio 1 to 2 through CDP with a clipped capture as `changeRatio` does.

- **The prefetch at ratio 2.** The new row and its mutation, above. No
  request over 8192 by 8192 reached the wire in any probe.
- **Invert during the refusal.** Ratio 2, the sentence shows, the toolbar
  invert is pressed. `vp.invert` true, the button active, no request, the
  centre byte 244. Ratio back to 1, 3 seconds: status "", `paintedKey`
  still not `cacheKey(currentImage(vp), vp)`, centre 244, not inverted. D1.
- **The overlay toggle during the refusal.** Same sequence: after the
  clear `paintedKey` does not match the key either. The ramp has no
  overlay, so nothing visible changes, but the same path drops the redraw.
- **The mid-drag row, request log.** Exactly one windowed request goes out
  through the row, centre 119.47 width 268.8 at 6456. The moves after it
  draft 313.6 and 89.6, which the tail's re-ask refuses. D2.

## Defects

**D1. A change on the drawn image made while a refusal holds is never
drawn when the refusal clears.** The round's mark is
`vp.owedDraw = vp.paintedImage !== image` (`:6815`), and its comment says
"A break on the image already drawn owes nothing". But invert
(`:4551` then `showIndex`) and the overlay toggle (`:4605`) change the key
of the image already drawn, the pump refuses at `:6804`, and nothing is
owed. When the ratio returns to 1 the layout's else branch (`:8712-8716`)
compares extents alone, the kept 6456 raster matches the re-derived 6456,
and no request goes out. The N1 clear (`:8691`) then empties the status
line. Result: the invert button is active over pixels that are not
inverted, with no sentence, until something else redraws. This breaks the
display geometry contract's "DPR/geometry changes recompute that extent
and invalidate the layout even when extent happens to match", the state
table's "No configuration or canvas mutation" for an overlarge target, and
the documents' "the sentence leaves the status line when the refusal no
longer holds" read as recovery. The ruling's "the cell draws the image it
now names" has to mean the state it now names. `supersededByChoice`
already makes the right test (`paintedImage === image && paintedKey ===
key`, `:6775`). No row presses invert or the overlay toggle in a refused
state.

**D2. The refused drag commit leaves the corner naming a window that was
never drawn. After the clear, the drawn numbers sit under the file
window's name.** In the mid-drag row the one live reply drew c119.47
w268.8. The later moves wrote the draft 313.6 and 89.6, the tail's re-ask
refused, and on pointer up the drag end clears the draft and calls
`chooseWindow` (`:10289-10290`), which refuses at `:9372` and returns false
without repainting the corner. So at `dragEnd`, ratio 2, the corner reads
"WW 313.6  WL 89.6  manual" over pixels at 268.8 and 119.47. The row's
"the refused commit keeps the drawn window the corner names" compares the
corner with the corner at `midDrag`, both reading the draft, and never
with `vp.grey.widthText` and `vp.grey.center`, so it is green while false.
After the row returns the ratio to 1 the corner repaints to "WW 268.8  WL
119.47  Window 1": the live window's numbers under the name of Window 1,
which is 256 and 128. `overrideWindow` is null, `paintedKey` does not match
the key, nothing redraws after 3 seconds, and the next ArrowDown draws at
256 and 128. README, Use and More say "a refused window keeps the drawn
window the corner names", which is false in both states. The second state
shares D1's cause, no draw owed for a key change on the drawn image. The
first is the refusal path skipping the corner repaint that a refused
commit owes.

## Smells

None.

## Nitpicks

**N1. "the ratio's square of device pixels" holds only from ratio 1.**
README, Use and More: the kept frame keeps the CSS extent it was drawn at,
`grey.width / r0`, so at the new ratio `r1` each target pixel covers
`(r1 / r0)` squared device pixels. From 1.25 to 2.5 that is 2 by 2, not
2.5 by 2.5. "the square of the ratio change" would be exact.

## Whole-slice pass

Read against the plan's display geometry contract and state transitions.
Beyond D1 and D2 nothing new. `displayRequestFor` (`:7187`) matches the
contract's rounding for fit, free zoom, one to one and tiles, cache identity
(`:7136`) carries window, preset, invert, mask, mode and target extent as
the contract lists, and every guard in the slice calls the one
`displayTargetRefusal`. The tile path (`:8167`) now inherits the
chokepoint too, and its target is bounded by the tile box times the ratio.

## Mutations

All applied to the served page text in the scratch suite copy, one at a
time:

- `requestGrey` chokepoint (`:7748`) disabled: red, "the scroll's prefetch sends no display request over the cap".
- Pump mark (`:6815`) forced false: red, "the cleared refusal draws the image the scroll named".
- Layout honour (`:8710`) removed: red, same assertion.
- Pump tail refusal wait (`:6895-6896`) removed: red, same assertion, painted 0.
- `scheduleLive` guard (`:9850`) disabled: red, "the mid-drag refusal names the sentence at the live tail's re-ask". Also red with 1.6 s and 3.4 s stalls injected before the ratio change.

## JavaScript arithmetic

None added. The round adds one comparison of images and calls the
existing `displayTargetRefusal`.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c-rev`:

- `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
  exit 0. The only warnings are the `ritk-codecs` dependency's four unused
  functions.
- `cargo fmt --all --check`: clean.
- `npm run lint` and `npx tsc --build --force`: clean.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `node examples/folder-viewer/tests/browser/interpolation.mjs`: green, 30
  cases.
- `node examples/folder-viewer/tests/browser/view-tools.mjs`: green.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN on the first run, 504 s, with both F-246 suites reached.
- `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean over 2119 files.
- The duplicate declaration scan of page.html: clean.

F-246 slice C, pass 5: 2 defects, 0 smells, 1 nitpick.

Verdict: not clean. All five pass 4 findings are closed, and every new
guard goes red when it is reverted, so the one chokepoint holds on every
path, the prefetch included. D1 drops an invert or overlay toggle made on
the drawn image during a refusal. The cleared sentence then sits over
pixels that are not inverted. D2 leaves the refused drag commit's corner
naming an undrawn window, and after the clear it puts the file window's
name on the live window's numbers.
