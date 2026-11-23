# F-280 independent review, pass 6

Tree e0cd0cb16d978b51b30c325fc4db47ad7af996fb over pass 5's 2003f308c95a7ae754ca44c1d2f4ed2be6bbeb16. Bounded to the fix of pass 5's D1. Read-only, by `git diff` between the two trees and `git show e0cd0cb1:path`. Nothing was run. The coordinator's green run (results13.txt, vitest-region-13.log) is taken as given for what it covers.

The diff is exactly three files: page.html (+64 -8), window.mjs (+164), page-region.test.ts (+11 -2, GLM's N1 plus the coordinator's `honourOwedDraw` stub and assertion). Nothing else moved, tests/preview.rs and the plan included.

## Check 1, every ending of a yielded-to choice

The mark is `vp.owedDraw`, raised inside `supersededByChoice`, honoured by `honourOwedDraw(vp)` (no-op while `vp.trialInFlight`) and by a self-honour after `pumpMain`'s loop. Per site:

| Ending | Honours |
|---|---|
| `chooseWindow` commit, non-video (`commit()` then `showIndex`) | Yes. The trial's grey is cached, so `showIndex` paints through `applyGrey` and `adoptGrey` clears the mark. The trailing `honourOwedDraw` is then a no-op, or joins the busy pump on a miss |
| `chooseWindow` commit, video (`applyGrey`, `showIndex` or `publishVideoGrid`) | Yes, `adoptGrey` (7131 for the grid). `!accepted` honours |
| Refusal, `still()` true, non-abort error | Yes, catch honours after the notice |
| Abort, or a fetch that resolves with `still()` false | Yes, both exits honour |
| Superseded by a newer choice | Only by the newer choice's own exits, and see D1 |
| `applyRegion` no core, `fetchRegion` error, `ONE_VALUE` | Yes, all three. The two `if (!still()) return` exits rightly do not, because the newer change owns the draw |
| Reset | Yes, through `chooseWindow`. Its undrawable branch bumps with no pump to yield |
| Render catch, real `FileChanged` or decode error under a moved epoch | Yes. The pump breaks with the mark. With no trial it self-honours at once. With a trial, the trial meets the same fault, its catch honours, and the re-asked render reaches `showFault`. Tile mode keeps its `FileChanged` arm |
| Trial refused before the render's reply | Yes, the post-loop self-honour, the case GLM's trace names |

Other epoch bumps were checked: `remotePrepareActivation` ends in `remoteOwns`, so the re-run breaks at once. `showIndex`'s colour-kind and undrawable bumps move the image, so `supersededByChoice` is false. `remoteChooseWindow` never runs a local pump.

## Check 2, one fact, AC15 and paintedKey

AC15 holds: it counts `paintTiles` per tile, `paintTiles` is called only from `showIndex` and the series wait, and the owed re-ask goes through `applyGrey`, which draws the main canvas (`drawGrey`), not a tile. `paintedKey` and its three clearing sites are untouched. The mark is cleared in `adoptGrey`, which both `applyGrey` and the grid's tile zero reach, so tile mode clears it. `blankViewport` carries both fields, so `resetViewports`' `Object.assign` resets them. The re-run cannot loop, because the mark is cleared before each re-ask and re-raised only by a new bump. Two holes, D1 and D2.

## Defects

**D1. `trialInFlight` is one boolean for a viewport that can hold two trials.** Trial T1 (preset A) sets it, a newer T2 (preset B) sets it again, and T1's reply clears it at `vp.trialInFlight = false` while T2 is still asking. T1's `!still()` exit then calls `honourOwedDraw`, which sees the mark and no trial, and calls `pumpMain` for the pre-trial state with T2's request already on the wire. That is the slice 12 race the yield exists to prevent, and it contradicts the new comment "While a trial is in flight the re-ask waits". If the re-ask lands first it paints the old window (correct pixels) and T2 paints again. If T2 lands first, its commit aborts the re-ask, which `continue`s at T2's key, hits the cache and paints T2's grey a second time. It needs a pump yield (a step or invert miss) then two choices inside one reply, so rapid preset keys after ArrowDown. The rule: the wait must belong to the newest trial, for example a trial records its `choice` as the flight owner and clears it only while it is still the owner, so a superseded trial's exit leaves the mark to the newer one.

**D2. A trial-first commit at an unchanged key leaves a second paint.** The mark can be raised after the commit has painted. `resetView` from an inverted view at the file window, on a miss (a frame first drawn inverted), sends the render and, since the no-join rule, the trial for the same key. If the trial replies first, the commit's `showIndex` paints from cache and clears the mark, then aborts `mainAbort`. The render's catch finds `moved()` true by the epoch only, `supersededByChoice()` true because the key equals the committed key, raises the mark and breaks. No trial is in flight, so the pump self-honours, `fetchGrey`'s `takeGrey` hits and `applyGrey` paints the same grey again with its layout, histogram and sentence work. Any choice that commits the state it started from does the same. Slice 12 broke there with one paint. Pixels are identical, but check (2)'s count of one fails on that path. The rule: the yield raises the mark only when no accepted paint already shows this token, image and key, for example by comparing `vp.paintedImage` and the key of the last `adoptGrey`.

## Smells

**S1. The `chooseWindow` exit honours have no red control.** Both browser controls abort the trial before releasing the render, so the mark is raised after every exit has run and only the post-loop self-honour is exercised. Removing the four `honourOwedDraw` calls in `chooseWindow` turns nothing red, yet without them a render that yields while the trial is in flight, followed by that trial's refusal, leaves the old frame on screen. The vitest pins `applyRegion`'s no-core site only. One control would close it: hold the trial's own request too, release the render first, wait for its reply to land, then abort the trial. The same golds apply.

## Check 3, the two window.mjs controls

The golds derive from the plan and fixture, not the page. WINDOW1 centre 40 width 400 under PS3.3 C.11.2.1.2.1 gives y = ((40 - 39.5) / 399 + 0.5) * 255 = 127.819, so 128, and HU -800 clamps to 0. INVERSE under C.11.6 gives 255 - 127.819 = 127.181, the largest n with n <= 127.681 is 127, and 0 becomes 255. Red against slice 12: in control 1 the yield leaves ct-0 painted while `viewIndex` is 1, so `paintedImage === currentImage` fails. Control 2's image is unchanged, so `painted` stays true there, and the greys 128 and 0 against 127 and 255 carry the red. Both observe the post-loop path only (S1).

## Check 4, entry point and census

The added lines write none of `.overrideWindow =`, `.draftWindow =`, `.activePreset =`, `.windowIndex =` or `.windowChoice =`. The census block in tests/preview.rs (the `expected` table near 9744 and the totals loop) is byte-identical and still exact. `chooseWindow` stays the one entry point, `still()` is unchanged, and the pump's pinned `ensureSeriesWindow` before `fetchGrey(image, vp, { owner: vp, purpose: "render",` order holds.

## Check 5, GLM's amendment text

The first bullet is pass 5's S1 text and is accurate. The second is accurate to the code, except for "once no trial is in flight", which D1 makes false when trials overlap, and it omits the D2 condition. GLM's handoff claim that "the slice-12 wire race is not recreated" is false under D1. Its tree hash d20b0ed0 predates the coordinator's test edit, which explains the difference from e0cd0cb1. Text for the 2026-11-20 implementation amendment, true once D1 and D2 land:

> - **A trial never joins a pending job.** `fetchGrey` gives a `purpose: "trial"` call no `inflight` join, so a trial asks under its own request, controller and `still()` even when a render is already asking the same key. A joined trial inherited the render's guard and signal, and its own epoch bump dropped it uncommitted with the copy it owed. A trial whose key equals a pending render's on a cache miss therefore sends a second `/preview`, a Reset from an inverted view at the file window among them.
> - **The render yields to a newer choice.** When `pumpMain` drops a reply only because the choice epoch moved, with the load token, index, image and key unchanged, it stops instead of asking again, so no request for the pre-choice state follows the trial's own.
> - **The choice the render yielded to owes the draw on every ending.** The yield raises a per-viewport owed-draw mark, unless an accepted paint already shows that state. Any accepted paint clears it. The entry point's commit pays it by its own draw, and its refusal, abort and superseded exits, `applyRegion`'s three refusal returns and the render after its loop re-issue the draw once the viewport's newest trial is no longer in flight, so a refused choice never leaves a stale frame or invert on screen (D1 of review pass 5, D1 and D2 of review pass 6).

Compatibility's first sentence (plan line 277), replacing "Reset from an inverted view can paint the old window uninverted before the reset window commits, adding one `/preview` on a cache miss.":

> On a cache hit Reset paints the old window uninverted at the reset geometry at once, before the reset window commits. On a cache miss Reset adds one `/preview`: the render's request for that state is sent and its reply is not drawn, because the render yields to the reset's trial, unless the trial ends without a commit, when the owed draw paints it.

The Performance line (442) and the code-standards line (194) repeat the old transient and should cite Compatibility rather than restate it.

## Check 6, nothing else moved

Three files. The slice 12 no-join hunk, `resetView`, `copyWindow`, window-link.mjs and every earlier control are byte-identical.

## Nitpicks

**N1.** In the page-region copy case `chooseWindow` is a stub, so `expect(mismatched.windowChoice).toBe(4)` cannot fail. The kind skip is proved by `toHaveBeenCalledExactlyOnceWith(target, ...)` alone. The assertion is harmless but its comment overstates it.

## Verdict

e0cd0cb1 is **not ready to compose**. The owed draw repairs pass 5's D1 on every single-trial ending, the two controls are correctly derived and red against slice 12, and the census and AC15 hold. Two holes remain in the mark: a superseded trial releases the wait for a newer one (D1), and a commit that lands before the yield leaves a second paint (D2). Fix both, add the S1 control, and land the amendment text above. A bounded pass 7 on that diff suffices.

2D/1S/1N
