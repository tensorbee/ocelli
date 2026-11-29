F-284 slice B pass 5: 2 defects, 1 smell, 3 nitpicks.

HEAD 6c9f4921, fix round 5, on c55aa225's rulings, worktree `ocelli-wt/f284`.
I reviewed it against `.claude/reviews/F-284-sliceB-pass-4.md`, the
acceptance rows in `.claude/scratch/F-284-sliceB-extract.md` and every
"Lead rulings after slice B review pass" section of
`.claude/plans/F-284-design.md` (lines 1289 to 1353). I read page.html by
grep and bounded ranges only. Each mutation and each probe was applied
alone, the suite run on its own, and the file restored with `git checkout`
of that file.

## Defects

| ID | Finding |
|----|---------|
| D1 | **The keyboard still changes the view during a held sculpt, so the stale extent lets a push leave the picture, and a slice step lets the drag edit a mark on an image no longer shown.** The ruling for pass 4 D2 says "a sculpt drag holds the view, as a move drag does". Round 5 guards the wheel only. `onKey` (page.html:12283-12340) checks `sculpt` only inside the undo chord branch (:12278). The view keys after it have no gesture guard: ArrowDown and ArrowUp (:12285-12292), Space (:12295), `+` and `-` (:12301-12306, `zoomCentre` at :12341), `0` fit (:12310), `\` one to one, Shift+R reset (:12320), and `o` rotate, `h` and `v` flip (:12329). Reproduced in the browser on the current tree, two probes in marks-history.mjs, each restored. Probe 1: in the S5 edge row, press `-` three times at drag step 4, then keep driving the cursor along image row 24 toward column 140 in the current view. Every later step reads the ring past the right edge, step 4 at x 128.34 and step 22 at x 137.34 on the 128 column image, because `sculpt.extent` was captured at the press (page.html:10087) in client px against a larger image rectangle. README:729-731, use.html:875 and more.html:155 ("a push cannot move a freehand contour outside the picture") are false for this path. Probe 2: in the new hold row, press ArrowDown mid-drag. The view moves to image index 1, `synthetic-1.dcm`, while `sculptMove` (page.html:10106) keeps pushing the note found by `sculpt.key`, the image 0 mark, which went from 17 to 24 points while not shown, and `sculptEnd` then commits it. The user sees a drag that does nothing and a hidden mark reshaped, the quietly wrong edit. Fix: return early from the view and slice keys while `move`, `grip`, `drag` or `sculpt` is held (one guard after the chord branch, as :12278 does for undo), and extend the hold row with a `-` press and an ArrowDown mid-drag. Reading `imageExtentClient(vp)` per move as well would also cover a window resize or Shift+F full screen, which no guard can hold. |
| D2 | **The hold row's "no point leaves the picture" assertion cannot fail, and its comment names a mechanism the row does not exercise.** marks-history.mjs:994-997 says that with the guards blind to the sculpt "the Control wheel zooms mid-drag, the captured extent goes stale against the shrunken image and the push lands points past the edge". The row's wheels are `deltaY -240` (:1042-1043), which `onWheel` clamps to -10 and turns into a factor of exp(0.1), a zoom in: under mutation B1 below the image's client width went from 675.2 to 824.7 px. A zoom in makes the stored extent narrower than the image, so the clamp can only hold points further inside. And the ring is drawn at columns 30 to 38, rows 60 to 68 (:1009-1013), with the cursor moved 10 client px, about 2 image px, so no push can come near any edge whatever the extent. Under B1 and B2 the row went red only on the view comparison. The loop at :1055-1058 is decoration, which is what the ruling's "asserts ... no point leaves the image" was meant to rule out. Fix: draw the hold row's contour against an edge, as the S5 row does, zoom out (positive `deltaY`) and drive the cursor in the current view toward the edge, so that with the guard removed the point check goes red on its own, and correct the comment to the direction the row uses. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **The `sculpt` added to the wheel's `held` set (page.html:9002) is untested.** `held` is read only when the wheel lands on a cell other than the active one (:9003-9008) and on the remote branch (:9013). The suite's sculpt rows run in a single cell layout, so neither is reached. Mutation B3, `sculpt` removed from `held`, keeps marks-history.mjs green. The behaviour is right: without it a wheel over another cell would make that cell active, `sculptMove` would then return on `vp.cell !== sculpt.cell` (:10105) and the drag would silently stop pushing. A later edit that drops it has no row to catch it. Fix: a two cell case in the hold row that wheels over the other cell mid-drag and asserts the active cell and the push are unchanged, or a comment at :9002 saying the line is not covered. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | docs/lld/public-api.md:381 says `sculptExternal` "refuses a non-finite press or a ring of fewer than three points with null". The code also refuses a ring holding a non-finite or missing point (sculpt.ts:961-965). Add "or a non-finite ring point". |
| N2 | sculpt.ts:1060-1065, the N2 comment says a point clamped onto the edge "reads a fraction of a client px past it in image space". The measured excess was 6.06e-6 image px (pass 4, B2), about 3e-5 client px, and the sentence mixes the two spaces. "Reads past it by float rounding, about 1e-5 image px on the synthetic" says what was measured. |
| N3 | sculpt.test.ts:1486-1487, 1492 and 1501 pass the literal `true` where the press is NaN or the ring too short or holds a NaN, and the comment at :1480-1484 says it is "the side sculptExternal gives for the same press on the intact ring". For a NaN press there is no same press. The rows are right, because each refusal fires before `external` is read (sculpt.ts:1016-1041), so the value is irrelevant. Saying that is clearer than claiming a provenance. |

## Pass 4's findings

| Pass 4 | Status | Evidence |
|--------|--------|----------|
| D1 | Closed | public-api.md:381 now names `sculptExternal` and `SculptExtent`, says side and extent are required, the side is read once at the press, the clamp runs before the spacing drop, and lists the non-finite or crossed extent refusal. True against sculpt.ts:1007-1076. F-284 is in the F-IDs line, Last updated is 2026-11-28. See N1 |
| D2 | Partly closed, see D1 and D2 | Ctrl+wheel and plain wheel are held (page.html:9002, 9042, 9050), and B1 and B2 go red. The keyboard is not held, reproduced above. There is no pan path during a held sculpt: the pan tool is a separate mode and the left press is captured by `wrap.setPointerCapture` (:10099). A held wheel is the same behaviour a move drag already has, and it changes no other drag, because the three edits add `sculpt` only |
| S1 | Closed | `external: boolean` and `extent: SculptExtent` are required (sculpt.ts:1013-1014), the `undefined` paths are gone, and the only non-test caller passes both (page.html:10112). Each A2b row passes `pressSide(ring, x, y)`, which is `!ringContains` of the same ring and press, so each row decides exactly as the removed fallback did and tests what it tested. `UNBOUNDED` (sculpt.test.ts:21) is used only by the A2b rows, whose coordinates stay within plus or minus 40 client px, so the clamp never moves a point there. Every row meant to test the clamp passes a real extent: the edge drag row (:1589, 128 x 5.2753 by 96 x 5.2753, with `false`, the internal side `sculptExternal` gives for (125, 24) inside the 118 to 126 loop) and the four extent refusals (:1509-1528). See N3 |
| S2 | Closed | Both comments (sculpt.test.ts:1579-1587, marks-history.mjs:896-903) say the 1 client px2 guard is a measured tolerance on this drag, with 0.6054 and the headroom |
| N1 | Closed | page.html:13749-13755 states the null entry's reliance where the `continue` is. I rechecked the chain from pass 4 and it holds |
| N2 | Closed | sculpt.ts:1060-1065. See N2 above for wording |

## Mutations and probes, each alone

| Change | Suite | Result |
|--------|-------|--------|
| M1 sculpt.ts: `const outside = !ringContains(working, x, y)`, the press's side ignored | sculpt.test.ts | Red, "expected 1466.77 to be greater than or equal to 2089.20", the edge drag row |
| B1 page.html:9042: `sculpt` removed from the Ctrl+wheel guard | marks-history.mjs | Red, "a wheel during the sculpt drag moved the view", origin 342.38 to 204.53 |
| B2 page.html:9050: `sculpt` removed from the plain wheel guard | marks-history.mjs | Red, the same message, index 0 to 2 |
| B3 page.html:9002: `sculpt` removed from `held` | marks-history.mjs | Green, S1 |
| P1 marks-history.mjs: `-` three times at S5 step 4, cursor tracked in the current view | marks-history.mjs, current page | "drag step 4 left the picture: x runs 118.0000033 to 128.3398", rising to 137.34, D1 |
| P2 marks-history.mjs: ArrowDown mid hold row | marks-history.mjs, current page | view to index 1, the image 0 contour 17 to 24 points while hidden, D1 |

## Verified clean

- `npx vitest run packages/core/src/sculpt.test.ts`: 45 passed.
- `npx vitest run examples/folder-viewer`: 569 passed, 8 files.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npm run build --workspace packages/core`, then marks-history.mjs on its
  own under the 900 s bound: exit 0, and again exit 0 after every
  mutation and probe was restored.
- `python3 scripts/prose_check.py`: OK, 2103 files.
- `bin/ocelli.sh gate docs`: all green.
- Duplicate top-level declaration scan of page.html: exit 0.
- No `target/` at the worktree root. git status is as found apart from
  this report. Two viewer processes still run that I did not start, PID
  4969 from `ocelli-wt/f284/target/release` (started 08:14 today, its
  directory now gone) and PID 7879 from `ocelli-wt/target-f284-rev`
  (started 27 Nov 19:56). I left both. Nothing of mine is running.

Verdict: not clean. D1 needs the view and slice keys held during a sculpt
like the wheel, with the hold row pressing them. D2 needs the hold row to
put the ring against an edge and zoom out, so its point check can fail.
