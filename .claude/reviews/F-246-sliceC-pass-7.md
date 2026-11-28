F-246 slice C pass 7: 1 defects, 1 smells, 2 nitpicks.

# F-246 slice C, independent review, pass 7

Commit 5ee661ff, fix round 6, read as `git diff 5ee661ff^ 5ee661ff` against
.claude/reviews/F-246-sliceC-pass-6.md and "Lead rulings after slice C
review pass 6" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report. The probes ran from
scratch copies of interpolation.mjs in rev-f246c-p7 whose rows are verbatim
up to the inserted probe and which stop after the cap-refusal-overlay case,
against the release viewer built from this tree. Each mutation was applied
to page.html in the worktree, the release viewer rebuilt, the scratch suite
run, and the file restored with
`git checkout -- examples/folder-viewer/src/page.html`. The `target/` at the
worktree root that the vitest run left was removed.

## Pass 6 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed | Drive and mutations below |
| S1 | Closed | Mutations M5 and M6 below |
| N1 | Closed | page.html:8737-8746 derives `display` once and passes it to `cacheKey` and the extent check |

## D1, driven

The suite's own mid-drag row, with a probe after its cleared assertions:
the drag starts at ratio 1 with every reply held 1.5 s, the ratio goes to
2 mid-drag, the live reply lands under ratio 2, the drag ends inside the
refusal, the ratio returns to 1. Probe after the clear: `vp.grey.center`
"128", `vp.grey.widthText` "256", extent 6456 square, draft and override
null, `owedDraw` false, corner "WW 256  WL 128  Window 1", `windowWord`
"Window 1", painted image 2, and the drawn bytes at the centre and the
quarter point 242 and 138, equal to `linearByte` of image 2 at the file
window [128, 256]. The committed window is drawn, numbers and name in the
corner match the drawn grey, and the draw lands on the first poll after the
ratio change.

The other routes that now pass a key to the adopt:

- **A reply for a superseded request.** The pump drops it at `moved()` before
  any adopt (page.html:6827-6830), so its captured key is never stored. A live
  reply whose draft was overtaken by a newer move is still adopted under its
  own captured key, which names the older draft it drew, and the tail's
  re-ask paints the newer one. Correct.
- **The plain zoom re-ask.** The layout's extent check reaches the pump through
  `syncDisplayDraw`, and the pump captures `key` at page.html:6797 after the
  series wait and adopts it synchronously after `moved()` is false, so the key
  is the state's key. The linked-zoom, resize and cap rows are green.
- **The video commit branch.** Video derives no display request
  (page.html:7209), so the extent tail is empty and `cacheKey(image, trial)`
  reads the trial's frozen window and invert. See N1 for the one global it
  re-reads.
- **The page-remote route.** `adoptGrey` returns before the key is written
  when `remoteOwns(vp)` (page.html:7031), and the remote rows are green.
- **The showIndex hit and the refused drag repaint.** Both read the key in the
  same synchronous turn as the `takeGrey` they adopt, so it is the key the
  grey was cached under.

## Mutations

Each applied to page.html, the viewer rebuilt, the scratch suite run, then
the file restored:

- M6, the refused `chooseWindow` mark at page.html:9425 removed: red, "the
  cleared refusal draws the committed window the controls name". The
  unmutated draw lands on poll 0, so this is a missing draw and not the 30 s
  ceiling. The mark is proven needed, as the ruling asks.
- MC, `adoptGrey` reverted to `vp.paintedKey = cacheKey(image, vp)`: red at
  the same assertion. The D1 fix is what the row tests.
- MD, the live key built without the draft, `cacheKey(image, vp)` at
  page.html:9924: red, "the cleared refusal draws the file window's width",
  actual '268.8'.
- M5, the overlay toggle's `showIndex` removed: red, "the overlay toggle's
  re-ask redraws the mask the controls name", a named overlay assertion,
  with the invert row cleared before the overlay row starts.

## Defects

**D1. A state change at a large Linear extent puts three neighbour renders on the wire before the visible draw, and the server serves them first, so the frame the user asked for lands after three speculative renders.**
`showIndex` calls `schedulePrefetch(vp)` at page.html:6710 before it takes
the hit or starts `pumpMain` at page.html:6713-6721, and `schedulePrefetch`
at page.html:7934-7946 asks every uncached neighbour at the viewport's own
display extent. An invert, an overlay toggle or a window commit changes
every neighbour's key, so all three miss. Probe, the suite's fixture, cell 0
Linear at 6456 square, ratio 1, no refusal, the invert toggle pressed: four
mode 1 requests at 6456 by 6456 go out within 4 ms, and their replies return
at 5.6 s, 11.0 s, 16.4 s and 21.8 s. The painted key matched the state's key
only at about 22 s, so the visible draw was the fourth served. The same toggle
with the draw first would show in one render, about 5.5 s here. This is not a
test artefact: none of the four was aborted, so Playwright's `route.fetch`,
which does not cancel on a client abort, plays no part, and a real browser
sends the same four requests in the same order. It is the cause of the 50 s
the implementer reports: round 6 moved the reset to the end of the overlay
row, so the un-invert, the mask toggle and its restore now run at the zoom
and each pays the flood (the timed probe below). The flood predates round 6,
because it began when the slice gave the prefetch the display request, but
it is the slice's behaviour, and at source size the same order cost nothing.
cornerstone3D 5.8.2 prefetches decoded source images, whose cost does not
grow with the zoom, so this is a slowdown against the floor. Fix: put the
visible draw on the wire first, by scheduling the prefetch from the pump
after its request is sent or after the accepted paint, and add a row that
toggles invert at the zoom and asserts the first reply served is the draw's
own (its headers carry the invert and the current index's frame), or that the
draw lands before any neighbour reply.

## Smells

**S1. The four new wait loops allow 30 s for a draw the probe measured at about 21 s on this host.**
interpolation.mjs:1519, 1637, 1698 and 1718 poll 300 times at 100 ms. Timed
unmutated run: the cleared drag draw on poll 0, the mask clear on poll 53, and
the un-invert redraw and the mask restore both on poll 204, each one D1's
flood. A host one and a half times slower than this one turns those two rows
red with a message that names a missing draw, and the next reviewer will
read it as a product defect. The comments at :1517, :1635, :1696 and :1716
name the flood as the reason for the ceiling, which writes D1 into the suite
as expected behaviour. Fix: D1's fix brings each of these draws to one render,
and the ceilings then go back to the 100 poll loops the other rows use. Until
then, the ceiling should be derived from a measured render time, not fixed.

## Nitpicks

**N1. The video commit branch's key is re-derived at the reply, not captured at the send.**
page.html:9546-9549 says the key is "the same derivation fetchGrey made at
the send", but `cacheKey(image, trial)` runs after the await and reads the
page-wide `showPresentationMask`, which `trial` does not freeze. An overlay
toggle during a video window trial does not end the trial, because `still()`
does not read the mask, so the commit records a key with the new flag over
bytes drawn with the old one. The pump the toggle started re-asks after the
commit changes the window, so the screen converges, and the old code read
the same flag. Capturing `cacheKey(image, trial)` before `fetchGrey`, the way
`scheduleLive` now does, would make the comment true.

**N2. The cleared drag row's comment names a wait it does not have.**
interpolation.mjs:1517-1518 says the draw queues behind the neighbour
prefetch renders, but the honoured draw goes through `pumpMain` with no
prefetch and landed on poll 0. The comment fits the three later loops only.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c`:

- `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `interpolation.mjs` with the release viewer: green, 32 cases, 100 s.
- `view-tools.mjs`: green.
- `python3 scripts/prose_check.py`: clean over 2121 files.
- The duplicate declaration scan of page.html: clean.

Verdict: not clean. Every pass 6 finding is closed: the painted key is the
key the request was built under, the drag end made during a refusal draws
the committed window with a matching corner when the refusal clears, each
new assertion goes red under its own mutation, and the refused
`chooseWindow` mark is proven needed. D1: the 50 s the suite gained is a
product defect, the visible draw served after three neighbour renders at the
display extent, and S1 is the suite's ceilings sized to it.
