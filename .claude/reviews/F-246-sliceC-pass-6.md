F-246 slice C pass 6: 1 defects, 1 smells, 1 nitpicks.

# F-246 slice C, independent review, pass 6

Commit d074cda2, fix round 5, read as `git diff d074cda2^ d074cda2` against
.claude/reviews/F-246-sliceC-pass-5.md and "Lead rulings after slice C
review pass 5" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report. The probes ran from
scratch copies of interpolation.mjs in rev-f246c-p6 whose rows are verbatim
up to the inserted probe, against the release viewer built from this tree.
Each mutation was applied to page.html in the worktree, the release viewer
rebuilt, the scratch suite run, and the file restored with
`git checkout -- examples/folder-viewer/src/page.html`. The `target/` at
the worktree root that the vitest run left was removed.

## Pass 5 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed for invert, the overlay toggle, a refused window choice, a scroll and invert then scroll. Open for the drag end, D1 below | Probes below |
| D2 | Closed in the refused state. The cleared state is D1 below | Refused drag end: corner "WW 268.8  WL 119.47  manual" over the drawn 268.8 and 119.47. Mutations M3 and M4 go red |
| N1 | Closed | README.md:190-191, use.html:733 and more.html:157 all say the side is the new ratio over the ratio the kept frame was drawn at |

## Probes, the suite's fixture, cell 0 Linear zoomed to 6456 square

- **Invert during the refusal.** The suite's new row, green. After the clear the drawn bytes are the inverted blend.
- **A window choice during the refusal.** Ratio 2, key "2". No request goes out, the corner stays "WW 256  WL 128  Window 1", the drawn window. Ratio 1: status empty, the painted key matches the state's key, nothing redraws because nothing changed. Correct.
- **Invert then scroll during the refusal.** Ratio 2, invert, ArrowDown. View index 2, painted 1, sentence shown. Ratio 1: painted 2, key matches, the centre and quarter bytes 229 and 77 equal `linearByte` of image 3 at the file window with the invert reflection. Correct.
- **The drag end, cleared state, held 3 s.** `paintedKey === cacheKey(...)` false, `owedDraw` false, `draftWindow` and `overrideWindow` null, `windowWord` "Window 1", `activeRow` the Window 1 row, the drawn grey 268.8 and 119.47, the corner "WW 268.8  WL 119.47  manual". D1 below.
- **Loop check.** Pumps counted by wrapping `pumpMain`. Ratio 2 with no control change, then 2 s idle and 20 pointer moves: one pump, one status write, zero preview requests over the whole hold. No loop.

## Defects

**D1. The drag end made while a refusal holds is never drawn when the refusal clears, because the painted key the live reply records does not name the grey it drew.**
page.html:7078 writes `vp.paintedKey = cacheKey(image, vp)` at adopt time from the viewport's state. For the live drag reply (`applyGrey` at page.html:9907) that state has the draft standing, which `cacheKey` never reads, and the ratio that holds when the delayed reply lands, not the ratio the request was sent at. In the mid-drag row the reply was asked at ratio 1, extent 6456, window 268.8 and 119.47, and adopted at ratio 2, so `paintedKey` names the file window at the over-cap 12912 extent. At the drag end the refused `chooseWindow` marks the draw, the next layout's honour runs the pump, the pump's mark at page.html:6820 compares `paintedKey` with the ratio 2 file-window key, they match, and the mark is cleared. When the ratio returns to 1 the key now differs but no mark stands, so `honourOwedDraw` at page.html:8725 is a no-op, and the extent check at page.html:8728 sees 6456 against 6456. Nothing draws. Result, held for 3 s: the controls name Window 1, the window list marks Window 1 active, and the pixels are the drag window, which no commit drew, under "manual". This is the ruling's "a window change ... each mark it ... a cleared refusal draws what the controls now name", and its D2 half "a cleared refusal that draws a new window repaints the corner with it". The row's comment at interpolation.mjs:1508-1511 says "The refusal cleared without a draw ... the refused commit left the committed window standing, so the drawn grey stays". That is false: the drawn grey is the draft's, and the committed window is the file window, which is not drawn. The cleared assertion at interpolation.mjs:1522-1523 rebuilds the corner from `shownWindow` and `paintedWindowWord`, the same two inputs `paintOverlays` now reads, so it holds whether or not the owed draw happens. Fix: record the key the request was built under, not the state at adopt time. The pump already captures `key` before its send. The live path should pass the key of the view it asked, the draft as the override and the extent derived at the send, to the adopt, and `adoptGrey` should store that. Then the drag end's refusal and the cleared layout both see the mismatch and draw the file window. The cleared-state row should then assert the file window is drawn: the painted key equals the state's key, the reply's window is 256 and 128, and the corner reads "WW 256  WL 128  Window 1".

## Smells

**S1. The owed assertions do not depend on the press, and the overlay half cannot fail on its own.**
During a ratio refusal the state's key carries the over-cap extent, so `vp.paintedKey !== key` at page.html:6820 is true with no control change at all. Probe: ratio 2 with nothing pressed leaves `owedDraw` true, and it still stands after the clear with the keys matching. So "the refused invert leaves the draw owed" (interpolation.mjs:1552) and "the refused overlay toggle leaves the draw owed" (:1567) hold without either press. The overlay half also runs after the invert, so its cleared draw is the invert's. Mutation M5, the overlay toggle's `showIndex` re-ask removed: every overlay refusal assertion stays green, and the run goes red only at the restore leg's 20 s `waitForFunction` timeout at :1617, not at a named overlay assertion. A later change that drops the toggle's re-ask during a refusal would be caught by an unnamed timeout or not at all if the restore changes. Fix: run the overlay toggle row on its own from a fresh refusal with the invert untouched, assert after the clear that `paintedKey` equals the state's key with the mask flag it names, and assert owed against a control taken before the press rather than as a bare true. The stale mark that a no-change ratio refusal leaves standing is harmless today (ArrowDown after it sent two requests, the draw and one prefetch, no duplicate), but it is the same imprecision and would be removed by D1's fix plus clearing the mark when the honour finds the keys equal.

## Nitpicks

**N1. The layout derives the display request twice on every layout.**
page.html:8723-8731 now builds `cacheKey`, which calls `displayRequestFor`, and then calls `displayRequestFor` again, for every shown viewport with a grey, where the old code did one derivation in the matched case. It is cheap arithmetic and a string, and the probe saw no extra pumps or requests from it, but deriving once and passing the result into the key would keep the two from diverging. During a refusal the honour's pump and the next frame's `syncDisplayDraw` can both run the same synchronous refusal for one layout, which is idempotent.

## The implementer's two reports

- **The additive layout.** An exclusive branch on the key would skip the extent check whenever the key differs, and a plain zoom always changes the key because the key carries the target extent, so the zoom never re-asked and the leg hung. Additive is correct. `honourOwedDraw` is a no-op without the mark and `pumpMain` sets `mainBusy` synchronously, so the frame's `syncDisplayDraw` does not start a second request while the honoured pump is in flight. The redundant work is N1.
- **Reset as the restore.** Reset clears the invert by F-280's rule and the row asserts that and the uninverted fit bytes, so it hides nothing in this slice. The free-zoom flood is the pre-existing prefetch of up to three neighbours at the 41.7 megapixel target on every state change. `schedulePrefetch` aborts the previous set client side, and the invert-then-scroll probe drew the inverted image at the zoom correctly, so the restore at fit does not mask a draw defect. The server-side cost of aborted 41.7 megapixel renders is outside this round.

## Mutations

Each applied to page.html, the viewer rebuilt, the scratch suite run up to the new-series row, then the file restored:

- M1, the pump mark reverted to `vp.paintedImage !== image`: red, "the refused invert leaves the draw owed".
- M2, the layout honour reverted to the image compare alone: red, "the cleared refusal draws the state the controls name".
- M3, `paintOverlays(vp)` removed from the refused `chooseWindow`: red, "the refused commit repaints the corner to the window the draw used", actual "WW 313.6  WL 89.6  manual".
- M4, the corner word reverted to `windowWord(vp, image)`: red, same assertion, actual "WW 268.8  WL 119.47  Window 1".
- M5, the overlay toggle's `showIndex` removed: red only at the restore wait timeout, S1.
- M6, the refused `chooseWindow`'s mark line removed: green. The pump's mark at page.html:6820 covers every ratio refusal, so this line has no row of its own, and D1 shows the mark it sets is lost anyway.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c`:

- `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `interpolation.mjs` with the release viewer: green, 31 cases, 50 s.
- `view-tools.mjs`: green, 40 s.
- `python3 scripts/prose_check.py`: clean over 2120 files.
- The duplicate declaration scan of page.html: clean.

Verdict: not clean. Invert, the overlay toggle, a refused window choice, a scroll and invert then scroll all draw what the controls name after the clear, and the refused corner names the drawn window. D1: the drag end made during a refusal is never drawn, because the live reply records a painted key that names neither its draft window nor the ratio it was asked at, and the new cleared-state row asserts the wrong outcome.
