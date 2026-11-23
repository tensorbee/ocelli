# F-280 independent review, pass 7

Tree 340dde29340a127b5dfb8c0e9f6944eb9f60bedc over pass 6's e0cd0cb16d978b51b30c325fc4db47ad7af996fb. Bounded to pass 6's 2D/1S/1N. Read-only, by `git diff` between the two trees and `git show 340dde29:path`. Nothing was run. The coordinator's results14.txt (every Rust check, clippy, tsc, vitest and every browser suite green) is taken as given, and window.log carries the new control's row: view 1, `WW 400  WL 40  WINDOW1`, greys 128 and 0, held 1, refused 1.

The diff is exactly three files, 153 insertions and 19 deletions: page.html, window.mjs, page-region.test.ts. The plan, tests/preview.rs and window-link.mjs did not move.

## Check 1, the wait belongs to the newest trial

`vp.trialInFlight` is now `null` or a choice epoch. `chooseWindow` sets it to its own `choice` with no await between the epoch bump (8155) and the tag (8192), so a newer trial's tag is always written before any older trial's ending can run. Both post-fetch sites release only under `vp.trialInFlight === choice` (8198, 8225). `honourOwedDraw` and the pump's post-loop self-honour both wait on `!== null`. `windowChoice` is absent from `blankViewport`, so the epoch is monotonic per record across `resetViewports`, and no stale trial can find its own number in a later trial's tag. The reset nulls the tag and the mark together.

Two overlapping trials, T1 at c1 and T2 at c2, with the pump yielded and the mark raised:

| Ending | Result |
|---|---|
| T1 ends first, any way (stale reply, refusal, abort) | Tag is c2, so no release. `honourOwedDraw` returns on the tag. Nothing on the wire |
| T2 commits | Releases, commits, `showIndex` paints, `adoptGrey` clears the mark. The trailing honour is a no-op |
| T2 refused or aborted with `still()` true | Releases, notice, honours once. The pump re-asks the committed state, correct |
| T2 superseded by T3 | T3 wrote c3 synchronously, so T2's ending is a no-op and the wait passes to T3 |
| T2 ends before T1 | T2 releases and pays or honours. T1 then finds tag null and the mark already cleared, so it does nothing |
| T1 superseded by a bump that sends no trial (applyRegion's own bump, Reset's undrawable branch, a kind change, `remotePrepareActivation`) | Tag still c1, so T1 releases and honours. No newer trial is on the wire, so this is the right owner |

The last row puts one extra request for the pre-choice state on the wire while a region read is pending. It is sent before the region's own trial and answers a different key, so "no request for the pre-choice state follows the trial's own" still holds. Not a finding. Pass 6's D1 is closed.

## Check 2, the mark only over an unpainted state

`supersededByChoice` raises the mark only when `!(vp.paintedImage === image && vp.paintedKey === key)` (6036). `paintedKey` is written in `adoptGrey` as `cacheKey(image, vp)` beside `paintedImage` (6175), cleared beside it in `showFault` (7746), and carried by `blankViewport`. I checked every `adoptGrey` caller for drift between the grey's state and the vp state it is keyed under. The pump's `applyGrey` runs synchronously after the `moved()` check, so `key` still names the state. The video commit runs `commit()` before `applyGrey(trialGrey)`. `publishVideoGrid` runs `publication.commit()` before tile zero's `adoptGrey` (7153 to 7154). The drag refusal repaint and `showIndex` take the grey by the current key. So the key always names what was drawn.

Reset from an inverted view at the file window on a miss: if the trial lands first, the commit paints K and records it, the render's reply then yields with `paintedKey === K`, no mark, one paint. If the render lands first, `paintedKey` is still the inverted key, the mark is raised under the trial's tag, and the commit's cache-hit paint clears it. Also one paint. If the trial is refused, the honour (or the self-honour, if the refusal came first) paints the cached render reply once. AC15 counts `paintTiles` per tile, and none of this reaches `paintTiles`, so its count of one is intact. Pass 6's D2 is closed.

## Check 3, the new S1 control

`observeOwedDrawAfterRefusalWithTrialHeld` holds the header-less ct-1 step render, presses `2` (Lung), and holds the Lung trial's route behind its own gate. It releases the render first, waits for its terminal receipt, then releases the trial into `route.abort()`. The abort reaches the page as a network failure rather than an `AbortError`, so the trial takes the refusal branch with `still()` true, names FETCH_REFUSAL, releases its own tag and honours. The asserts are `viewIndex === 1`, `paintedImage === currentImage`, the `WINDOW1` corner, `EXPECTED[3]`'s 128 and 0 and the sentence. Those greys follow from PS3.3 C.11.2.1.2.1 with centre 40 width 400: y = ((40 - 39.5) / 399 + 0.5) * 255 = 127.819 gives 128, and HU -800 clamps to 0. That is the committed file window the refused trial leaves, which is the state the viewport names.

Red-capability. With the four `chooseWindow` honours removed, the render's reply yields under tag c, the mark stands, the post-loop self-honour waits, and the refusal releases the tag without honouring. Nothing pumps, ct-0 stays painted and `painted` is false. The corner and greys alone would not go red, because ct-0 and ct-1 share the window and the values. The `painted` term carries it, as in control 1. Only the catch-site honour is pinned individually. That is enough to answer S1 as written.

## Check 4, N1

The `expect(mismatched.windowChoice).toBe(4)` line is gone, the comment now says why no assertion on the stub's record could fail, and the `toHaveBeenCalledExactlyOnceWith(target, ...)` proof is kept. Closed.

## Check 5, entry point, census and slice 12

No added line writes `.overrideWindow =`, `.draftWindow =`, `.activePreset =`, `.windowIndex =` or `.windowChoice =`, and tests/preview.rs is byte-identical, so the census counts the same. `chooseWindow` stays the one entry point and `still()` is unchanged. The pump keeps `ensureSeriesWindow` before `fetchGrey(image, vp, { owner: vp, purpose: "render",`. The six slice 12 repairs are intact: the `fetchGrey` no-join hunk is outside the diff, the three `if (supersededByChoice()) break;` sites stand, window-link.mjs did not move, and the page-region routed shape changed only by N1.

## Check 6, nothing else moved

The page.html hunks are the `blankViewport` fields, the yield condition, the two wait predicates, the `adoptGrey` and `showFault` key lines, and the three tag sites in `chooseWindow`, all with comments. window.mjs adds the control, its problems function and its runner, console and problems rows. Nothing else.

## Nitpick

**N1. The control's ordering rests on transport timing rather than page state.** `hold.receipts()` resolves on Playwright's `requestfinished`, not on the pump having dropped the reply. Then `releaseTrial()` needs a CDP round trip before the page sees the failure. The page's post-body work is one `arrayBuffer` and synchronous parsing, so the render nearly always yields first. If the order ever flipped, the row would quietly test the post-loop self-honour again and stay green with the honours removed. One line before `releaseTrial()` would make the order a precondition: `await page.waitForFunction(() => activeViewport().owedDraw && !activeViewport().mainBusy && activeViewport().trialInFlight !== null)`. GLM ran nothing and no mutation run is recorded, so CLAUDE.md's "mutate, re-run, confirm red" for this control is still owed. It is one run with the catch-site honour removed. This does not block composition.

## Check 7, the amendment text

Pass 6's three bullets are now true against this tree. This is the final text, with only the third bullet sharpened to name the owner tag and the painted key:

> - **A trial never joins a pending job.** `fetchGrey` gives a `purpose: "trial"` call no `inflight` join, so a trial asks under its own request, controller and `still()` even when a render is already asking the same key. A joined trial inherited the render's guard and signal, and its own epoch bump dropped it uncommitted with the copy it owed. A trial whose key equals a pending render's on a cache miss therefore sends a second `/preview`, a Reset from an inverted view at the file window among them.
> - **The render yields to a newer choice.** When `pumpMain` drops a reply only because the choice epoch moved, with the load token, index, image and key unchanged, it stops instead of asking again, so no request for the pre-choice state follows the trial's own.
> - **The choice the render yielded to owes the draw on every ending.** The yield raises a per-viewport owed-draw mark, unless the last accepted paint already shows that image and key (`adoptGrey` records the key beside `paintedImage`). Any accepted paint clears the mark. The viewport's in-flight tag holds the choice epoch of its newest trial, and only that trial's ending clears it. The entry point's commit pays the mark by its own draw. Its refusal, abort and superseded exits, `applyRegion`'s three refusal returns and the render after its loop re-issue the draw once, and only when the tag is empty, so a superseded trial never releases a newer trial's wait and a refused choice never leaves a stale frame or invert on screen (D1 of review pass 5, D1 and D2 of review pass 6).

Compatibility's first sentence (plan line 277) is still the old text in this tree. Replace "Reset from an inverted view can paint the old window uninverted before the reset window commits, adding one `/preview` on a cache miss." with:

> On a cache hit Reset paints the old window uninverted at the reset geometry at once, before the reset window commits. On a cache miss Reset adds one `/preview`: the render's request for that state is sent and its reply is not drawn, because the render yields to the reset's trial, unless the trial ends without a commit, when the owed draw paints it.

That is true against this tree, including D2's trial-first order, where the reply is also not drawn. Line 194 already defers to Compatibility and is true as written. The Performance line (442) still says "the geometric repaint first shows the old window uninverted, then the accepted reset window commits", which is false on a miss. Replace that clause so the line reads:

> Performance: no performance claim is made. Reset from an inverted view adds one `/preview` on a cache miss, as Compatibility declares. The one-count-per-draw rule for `paintTiles` is a removal of work, not a threshold, and AC15 asserts a count, not a time. No release-build measurement is owed.

## Verdict

340dde29 is **ready to compose**, once the coordinator pastes the amendment bullets, the Compatibility sentence and the Performance line above into the plan. Pass 6's D1, D2, S1 and N1 are all closed. The census, AC15, the one entry point and the slice 12 repairs hold. The one nitpick is a test-hardening line and an owed mutation run, and neither blocks.

0D/0S/1N
