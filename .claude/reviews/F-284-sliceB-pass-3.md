# F-284 slice B, review pass 3: 1 defect, 2 smells, 3 nitpicks, verdict not clean

HEAD 68994832, fix round 3, on 3e70686d's rulings, worktree `ocelli-wt/f284`.
I reviewed it against `.claude/reviews/F-284-sliceB-pass-2.md`, the
acceptance rows in `.claude/scratch/F-284-sliceB-extract.md` and "Lead
rulings after slice B review pass 2" at the end of
`.claude/plans/F-284-design.md`. I read page.html by grep and bounded ranges
only. Each mutation below was applied alone with a scratch script, the
suite run on its own, and the file restored from a backup with its md5
checked. The built `packages/core/dist/sculpt.js` was mutated the same way.

## Defects

| ID | Finding |
|----|---------|
| D1 | **The S5 clamp runs after the push, so at the edge it bites the region inward and leaves points closer than minSpacing, both on AC2's rejected list.** `sculptMove` (page.html 10084-10091) clamps the ring `sculptPush` returned, after `dropBelowSpacing` ran inside the push. I captured the row's own edge push (marks-history.mjs, the S5 block): the 17 point loop from x 118 to 126 comes back as 40 points with x from 118 to 128, so the clamp holds. But the ring now has a notch at the edge: (127.8206, 23.4759), (127.5069, 24.0839), (127.8206, 24.5241) lie on a circle centred at (128.090, 24.000), radius 0.589 image px. Once the boundary sits clamped on x 128, the cursor centre past the edge is outside the ring, so the next push takes the external arc and pushes the contour back into the picture while the user drags outward. That is "an internal press taking the external arc" and a region shrunk, which AC2 rejects. The clamp also collapses neighbours onto the edge: (128, 24.6228) and (128, 24.675) are 0.052 image px apart, 0.28 client px at scale 5.2753, and another pair is 0.168 image px, 0.88 client px. AC2 rejects "inserting points closer than minSpacing 1". The row cannot see either, because its expected area is the returned ring's own shoelace, so any shape that stays within 0 to 128 passes. The ruling fixes the extent and is silent about order, so whether the clamp goes into the push before the spacing drop, or the push is refused once the cursor leaves the image, is a lead choice. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **For a spline, the clamp does not keep the label to image only, and README and use.html say it does.** `note.points` of a spline are its control points, and the clamp holds those. The evaluated Catmull-Rom or Cardinal ring overshoots its control polygon. Take controls (120, 20), (128, 22), (128, 26), (120, 28): the tangent at (128, 22) is (P2 - P0) / 2 = (4, 3), so the curve leaves x 128 between the two edge controls. The area label is then the evaluated ring's, so part of it is outside the picture. "So a push cannot move a contour outside the picture and the label measures only image" (README 729-731, use.html 875) holds for the freehand only. The fix is either a narrower sentence or a lead ruling on the evaluated ring. |
| S2 | **conformance.mjs retires the null-entry observation but keeps its guard, against the ruling and against saveMarks' handling.** The header says no async step remains between the loop's openFiles test and a refusal that returns null. I checked that against the code and it holds: `fetchChecks`' only yield before `ensureFile` is the settled `loadLibrary()`, and `ensureFile`'s abort needs a `/file` post still in flight for a shown file. Mutation: the null-entry `if (generation !== currentGeneration) continue;` (page.html 13721) turned to `break` stays green (exit 0). The ruling says "the guard it watched is kept only if another path reaches it". saveMarks removed its guard for the same reason. The pump keeps its guard, and the comment at 13718-13720 still describes it as a live case. Either remove it or note at the guard that nothing reaches it, so the two retirements agree. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | Pass 2's N2 is only half closed. Nine waits in marks-history.mjs share the name "the mark count never reached the walked number", seven share "the save's status line never settled", and the rejection's stack holds only the timer, not the call site. The D2 revert below fails with that shared sentence and no line. A distinct name per wait would make the failure name its premise. |
| N2 | marks.mjs keeps the old JSDoc for `observePendingSaves` above the new retirement note (around 836-848), so two doc blocks sit over nothing and the first one, in the present tense, describes a held write that no longer exists. |
| N3 | The `observeReplacedPart` comment says the S4 revert fails at "the redo's rebuild". Measured, it goes red one step earlier, at "the replacement did not drop the rectangle alone": with the touched set limited to emptied images, the load's own rebuild brings the rectangle back. The row is red, and the comment names the wrong step. |

## The D1 ruling

- **marks.mjs, pending saves, retired.** The claim holds against the code.
  `readFolder` (page.html 5336-5344) awaits `loadLibrary()` and
  `loadMarksModule()` before `beginOpen`. `openSynthetic` and the pageshow
  restore both open through `readFolder`, so a mark only exists once
  `marksModuleLoad` has settled. `saveMarks`' remaining
  `await loadMarksModule()` is then a settled promise, and only a microtask
  runs before the synchronous snapshot, so no click, pagehide or open can
  land in between. No later await follows in `saveMarks`. The header
  records the retirement and its reason, and the guard is removed because
  nothing reaches it. N2 is the leftover doc block.
- **conformance.mjs, check hand-off, held.** The new stale row holds the
  check's own `/conformance` POST and releases it with `route.abort()`. That
  rejects with a TypeError, not an AbortError, so `fetchChecks` returns
  `{ error }` and the left-generation `continue` at page.html 13727 is the
  one that runs. Mutation: that `continue` turned to `break` goes red,
  "stale: the fourth open's report was never asked for". The null-entry
  `continue` is the retired half, which is S2.

## The S5 ruling

`clampToImageExtent` (packages/core/src/sculpt.ts 942-965) clamps x to 0 to
columns and y to 0 to rows, refuses non-finite input and a negative extent,
and copies. `sculptMove` passes `vp.imageWidth` and `vp.imageHeight`. The
unit row's hand values are right. By hand, on the row's captured ring: the
shoelace of the 40 returned points is 66.3131 px², times 0.7 x 0.5 = 0.35 mm²
per px under PS3.3 10.7.1.3, giving 23.2096 mm². The label reads
"23.21 mm²". The drawn loop was 63.99999 px², 22.40 mm². x runs from 118 to
128, three points sit on x 128, and none are past it. Mutation: the clamp
replaced by the raw ring goes red, "the push left the picture: x runs 118 to
140.99". The clamp's interaction with the push is D1, and the spline case is
S1.

## Pass 2's findings, each fix reverted once

| Pass 2 | Revert | Result |
|--------|--------|--------|
| S1 | the undo button handler's `historyLocked()` cut to `draft` | Red, "undo ran during a live drag" |
| S2 | dist `sculptPush` returns `spaced` without the reverse back | Red, "the counter-clockwise push returned the ring wound the other way: drawn sign -1, pushed sign 1" |
| S2 | dist `const reversed = false` | Red, "the counter-clockwise push grew the region from 100.00 to 107.92, the far-side arc" |
| S3 | `commitMarks` dropped from `chooseColor` | Red, "the recolour committed 0 entries, not one" |
| S4 | `filtered` back to `!kept.length && list.length` | Red, "the replacement did not drop the rectangle alone" (N3) |
| S5 | the clamp removed | Red, see above |
| S6 | docs | README 725-736 and use.html 875 and 978 now name the S7 difference with its reason, the clamp, and that Undo and Redo need the build and say so. Not a red row by nature. S1 bounds the clamp sentence |
| N1 | declaration | `recordGroupToMark` now returns `tracking` optional, which matches mark-documents.mjs. `npx tsc --build --force` exits 0. Not a red row by nature |
| N2 | named waits | Every marks-history.mjs wait I found is `bounded`, and none is unwrapped. See N1 above for the shared names |
| N3 | dist arc stepping changed to exact 0.25 rad steps with the remainder last | Red, "an arc gap measured 0.2500007313674315 rad". A float that lands just below 0.25 would pass, and `sculpt.test.ts` remains the exact check |

S1, S2, S3, S4 and S6 of pass 2 are closed. N1, N3 and N4 are closed. S5's
clamp is in, and its effects are D1 and S1 here. N2 is partly closed (N1).

## Pass 1's D2 revert, reported green by the implementer

I could not reproduce green. I restored the exact pre-bafd1f4d text in the
refresh, `if (!module.SAVED_KINDS.includes(note.type)) continue;` before the
report assignment. marks-history.mjs went red in 42 s, twice. With a scratch
call site added to `bounded`, the failing wait is marks-history.mjs 1270,
the redo-to-full after the kinds save. That is the same wait pass 2 measured
at 1111, moved down by round 3's insertions. With `observeKinds` removed from
`main` as well, the named row `observeUnsavedKind` goes red on its own, "the
rebuild left 2 marks, not the angle, the length and the probe". The control
without the D2 revert only reports "the kinds row did not run". Neither row
was weakened in rounds 2 or 3: round 3 only wraps the waits of
`observeUnsavedKind` and the kinds walk in `bounded`, with their predicates
unchanged. The implementer's green was probably a different revert or a
stale tree. N1 is why the red does not say where.

## Anything else in the diff

- **The sed-style repair of the page.evaluate closings.** I found no
  `bounded(` call whose `waitForFunction` argument was pushed out into
  `bounded`'s `ms` slot (no `}), arg)` shape) and no unwrapped
  `waitForFunction` left. Round 3's only `page.evaluate` changes are the two
  new calls. The suite passes and the walked counts it asserts are the
  `waitForFunction` arguments.
- **The orientation pins** (`signedShoelace`, the kept-index order, and
  area-shrinks for the two normalised cases) are scoped in the comment to
  this fixture, which is right.
- **The S1 change** activates the button with the keyboard during the
  captured pan, which is the honest way to reach the handler, and the
  mutation shows it does.
- `marks.mjs` drops `bounded` and `readFileSync` with the retired row, and
  no other caller is left.

## Verified clean

- `cargo test -p ocelli-folder-viewer`: 632 passed, 0 failed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: 0.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npx vitest run packages/core examples/folder-viewer`: 1831 passed, 69
  files.
- marks.mjs exit 0 (33 s), conformance.mjs exit 0 (14 s), marks-history.mjs
  exit 0 (11 s), each on its own.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, 449 s.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: OK, 2101 files.
- Duplicate top-level declaration scan: no duplicates, exit 0.
- The runs created `target/f216-runs` and `target/f245-launcher-debug` at
  the worktree root, which I removed. Every mutation and probe was restored
  (md5 checked), and git status is as found apart from this report.

F-284 slice B, pass 3: 1 defect, 2 smells, 3 nitpicks.

Verdict: not clean. D1 needs a lead choice on where the S5 clamp sits
relative to the push. S1 needs either the narrower doc sentence or a ruling
on the evaluated spline ring.
