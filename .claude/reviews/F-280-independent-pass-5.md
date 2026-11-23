# F-280 independent review, pass 5

Tree 2003f308c95a7ae754ca44c1d2f4ed2be6bbeb16 over 12995175e60c459898a65883c58c288bd1a0c05e. Read-only, by `git diff` between the two trees and `git show 2003f308:path`. Nothing was run. The coordinator's green run (results12.txt) is taken as given for what it covers.

The diff is exactly three files: page.html (+30 -4), window-link.mjs (+4 -1), page-region.test.ts (+12 -6). Nothing else moved.

One correction to the brief. The page change is not in `resetView`. `resetView`, `chooseWindow` and `copyWindow` are byte-identical to 12995175. The slice changes two other functions: `fetchGrey` no longer lets a `purpose: "trial"` call join a pending `inflight` job, and `pumpMain` breaks instead of re-asking when a reply is dropped only because the choice epoch moved (`supersededByChoice`). The review below is of those two mechanisms.

## Check 1, the entry point, the commit rule and F-274's contract

No window field is written by the slice. The added lines contain no `overrideWindow =`, `activePreset =`, `windowIndex =`, `windowChoice =` or `draftWindow =`, so the tests/preview.rs census (the `copy.contains("vp.overrideWindow =")` family near line 532) counts the same writes as on 12995175. `chooseWindow` stays the one entry point and `still()` is unchanged.

F-274's contract holds and is now reached. Reset still sends `{ index: 0 }`, a plain request at the file state. The copy still fires inside the commit, and for a monochrome source at the file state `copyWindow` takes the `shown` arm and sends `fileWindowNumbers`' pair and function, from manual, propagate false. The repair is causal and correct: on 12995175 the reset trial at an unchanged file state had the pump's key, joined the pump's job, inherited the pump's `current` guard and `mainAbort` signal, and its own choice bump falsified that guard, so the trial died uncommitted and no copy was sent. The no-join rule is the plan's own ownership row ("An identical repeated request is a fresh attempt at a new epoch, not a no-op claim") and the 2026-11-20 amendment's own-controller bullet carried to its conclusion. A pump that later joins the trial's job gets an AbortError when the trial is superseded, and the pump's existing AbortError arm re-asks, so the reverse join is safe.

## Check 2, window-link.mjs

Only `held-reset-copy-at-commit` moved, and it is the D9 replacement case the plan's Writes list names. No F-274 control was edited. The edit is a correct observation fix: `fileId` matches `${name}.dcm`, the `resetHeld` fixture writes `WL-R0` and `WL-R1`, and no file named `WL-R.dcm` exists in that folder (the `WL-R` at line 300 is the `kind` folder's RGB file), so on 12995175 the copied-request filter was structurally empty. Cell 1 does not move, so `WL-R0` frame 0 is the right target file. The case still rejects the wrong implementation it names: a gesture-time copy sends 40 over 400 LINEAR on `WL-R0` with window headers and fails both the pair and the SIGMOID assertions. The source's own plain trial carries no window-center header and is filtered out.

## Check 3, page-region.test.ts

Correct. The sandbox gets a recording `chooseWindow`, the `showIndex` binding is dropped, and the case asserts exactly one call with `target`, `{ override: { center: -380, width: 840, fn: "LINEAR", from: "manual" } }` and `{ propagate: false }`, which is `copyWindow`'s `win` arm as written. The source keeps `from: "region"`, `target.invert` is still asserted, and the `[[true, false], [false, true]]` parameterisation is kept. The routed shape matches AC18's pin.

## Check 4, AC15 and paintedKey

No paint path is added. The slice removes paints, never adds one, so `paintTiles`' `paintedKey` memo and its three clearing sites are untouched. See D1 for what removing a paint costs.

## Defects

**D1. The pump yield leaves the screen at a state older than the viewport names when the choice it yielded to ends without a commit.** The new comment rests on "a refused trial leaves the shown image alone, so the pump yields". That premise holds only when the shown image already is the state the pump was asked to draw. It is not when the pump was started by a change that is not a window choice and is still in flight when a choice bumps the epoch:

- `showIndex` to an uncached frame, then a preset, a typed window or Reset before the reply. `supersededByChoice` is true (same token, index, image and key), the pump breaks, and the new frame is never painted by the pump.
- An invert press (the cache key carries invert) followed by a choice before the reply.
- `resetView` itself: `showIndex` then the synchronous bump in `chooseWindow`, so the reset's geometric and invert draw is always yielded.

Each is drawn by the commit's `showIndex`. Nothing draws it when the choice ends otherwise. `chooseWindow`'s catch with `still()` true and a non-abort error only repaints for the drag path and only from cache. `applyRegion` bumps the epoch and then has three refusal returns (no core, `fetchRegion` error, `ONE_VALUE`) that draw nothing. The pump's catch now also breaks on a real fault under `supersededByChoice`, so a `FileChanged` or decode error that `showFault` used to show becomes a window notice over the old frame. On 12995175 the pump's `continue` re-asked and painted in every one of these. The result is canvas pixels that disagree with `vp.viewIndex` or `vp.invert` until the next draw, the quietly wrong class, undeclared, and contrary to the ownership row's "A refusal leaves the last usable window", which speaks of the window and not of a stale frame or invert. It is racy and unobserved. No control exercises it.

The rule the fix needs, without prescribing its shape: a choice the pump yielded to must re-issue the draw on every ending, not only on commit, the way `releasePaintHold` already does for the stored-default trial. One form is a per-viewport owed-draw mark set at the yield and cleared by any accepted paint, with `chooseWindow`'s refusal branch and `applyRegion`'s refusal returns calling `pumpMain(vp)` while the mark stands. The implementer should confirm that F-274's refuse case and AC5, AC6 and AC12 still read the last request they expect, because the re-asked old state lands after the refused trial's request.

## Smells

**S1. The plan amendment does not state either mechanism, and Compatibility is now inexact.** Since `resetView` bumps the epoch synchronously after its `showIndex`, the declared transient "can paint the old window uninverted" no longer paints. The request is still sent and is no longer drawn. The no-join rule also adds a duplicate `/preview` whenever a trial's key equals a pending render's on a cache miss, a Reset at an uninverted file state included, which Compatibility's "adding one `/preview`" covers only for the inverted case. Text for the 2026-11-20 amendment, as two bullets:

> - **A trial never joins a pending job.** `fetchGrey` gives a `purpose: "trial"` call no `inflight` join, so a trial asks under its own request, controller and `still()` even when a render is already asking the same key. A joined trial inherited the render's guard and signal, and its own epoch bump dropped it uncommitted with the copy it owed. This adds one `/preview` on a cache miss whenever a trial's key equals a pending render's, a Reset at the file state among them. Compatibility's first sentence is superseded in its count and stays as written.
> - **The render yields to a newer choice.** When `pumpMain` drops a reply only because the choice epoch moved, with the load token, index, image and key unchanged, it stops instead of asking again, because the choice's commit re-issues the draw. Reset's transient is therefore a request without a paint: the old window is still asked for and is no longer drawn. A choice that ends without a commit re-issues the draw it displaced (D1 of review pass 5).

The last sentence lands with the D1 fix and is false until then.

## Nitpicks

**N1.** The page-region case has one target, so "one call per same-kind target" is shown for one target only. A mismatched-kind target in `shownViewports` would prove the skip in the same sandbox. It is F-279's case and the original had the same scope.

**N2.** GLM's handoff says it ran no build, test or browser, and its open question 2 is right that the release viewer embeds `page.html`. The coordinator's results12.txt is the only runtime evidence for the six repairs, and it is green.

## Verdict

2003f308 is **not ready to compose**. Checks 1, 2, 3, 4 and 6 are clean, and the two mechanisms correctly repair the six failures. The pump yield is a regression against 12995175 on every path where a non-window draw is in flight when a choice refuses (D1). Fix D1, or have the lead declare it in the amendment, and add the S1 text. Then a bounded pass 6 on the D1 diff alone suffices.

1D/1S/2N
