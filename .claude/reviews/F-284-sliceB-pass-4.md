F-284 slice B pass 4: 2 defects, 2 smells, 2 nitpicks.

HEAD 666867b6, fix round 4, on 934db1f5's rulings, worktree `ocelli-wt/f284`.
I reviewed it against `.claude/reviews/F-284-sliceB-pass-3.md`, the
acceptance rows in `.claude/scratch/F-284-sliceB-extract.md` and every
"Lead rulings after slice B review pass" section of
`.claude/plans/F-284-design.md` (lines 1289 to 1345). I read page.html by
grep and bounded ranges only. Each mutation was applied alone, the suite
run on its own, and the file restored with `git checkout` of that file.

## Defects

| ID | Finding |
|----|---------|
| D1 | **docs/lld/public-api.md:381 still describes the five-argument `sculptPush` and names neither new export.** The plan (F-284-design.md:1261-1264) says sculptor public surface is "documented in `docs/lld/public-api.md`, as `markNearGeometry` was". Round 4 adds `sculptExternal` and the `SculptExtent` type to `packages/core/src/index.ts:243` and `:247`, and gives `sculptPush` two new parameters. The LLD paragraph still says "the press is decided per press by containment of the cursor centre", which is now only the fallback, says nothing about the clamp before the spacing pass, and its list of null returns leaves out the new refusal of a non-finite or crossed extent (sculpt.ts:1025-1035). A consumer of the published package who reads the LLD would call the five-argument form per move and get the per-move containment the pass 3 ruling refused. Fix: extend the paragraph with the `external` and `extent` parameters, the clamp-then-space order, the extent refusal, and a sentence for `sculptExternal` and `SculptExtent`. |
| D2 | **The extent is fixed at the press in client px, so a zoom during the drag lets a push leave the picture.** `sculptBegin` stores `imageExtentClient(vp)` once (page.html:10084), and `sculptMove` clamps every later push to that stale box (page.html:10109) while it maps the ring through the current view. Nothing stops the view changing mid-drag: the Ctrl+wheel zoom is guarded by `move` only (page.html:9039), and `held` in `onWheel` (page.html:8999) leaves `sculpt` out, so `zoomAt` runs during a live sculpt. Scenario: press on a freehand two columns from the right edge, Ctrl+wheel to zoom out while dragging outward. The image's client rectangle shrinks toward the cursor, the stored box is now wider than the image, and pushed points between the new image edge and the stored edge map back through `clientToImage` to x past 128. Round 3's image-space clamp ran per move and could not do this, so it is a regression, and README:729-733, use.html:875 and more.html:155 ("a push cannot move a freehand contour outside the picture") are false for it. Found by reading the code, not reproduced in a browser. The ruling fixes the side and the radius at the press, not the extent, which is a property of the view. Fix: compute `imageExtentClient(vp)` in `sculptMove` each move, or add `sculpt` to the wheel's `held` and to the zoom guard at 9039 and 9047, which also stops a plain wheel stepping the slice under a live sculpt. Doing both is cheapest, and a browser row that zooms mid-drag and reads `maxX <= 128` would go red today. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **`sculptPush`'s `external` and `extent` are optional, so the published default is the behaviour the ruling refused.** sculpt.ts:1013-1014 and :1046. I checked every caller (`git grep`). The page is the only non-test caller and always passes both: `sculptBegin` returns when `sculptExternal` is null or the extent is null (page.html:10083-10085), so no page path reaches the containment fallback or the unclamped path. The fallbacks exist for the 20 older unit calls in sculpt.test.ts that pass five arguments. One call with no `external` decides containment at that call, which is a press for a one-shot push, so it is not a departure for a single call. But the ruling says the side "is decided once, at the press, and kept for the drag" and that `sculptPush` "takes the image extent". A later caller that drives a drag with the five-argument form compiles cleanly and gets the edge notch back, the 623 px2 bite M1 below measures. Fix: make both parameters required and have the older tests pass `sculptExternal(ring, x, y)` and a wide extent, or keep them optional and state in the JSDoc and the LLD that a drag must pass the press's answer. |
| S2 | **The notch guard of 1 client px2 is a chosen tolerance named after the spacing floor, not a bound the rule gives.** sculpt.test.ts:1561-1566 and :1602, marks-history.mjs:899 and :938. I re-measured the seam's worst one-step shrink with the dist build: 0.6054 client px2 at 30 steps (the comment's 0.605 is right), 0.5588 at 60, 0.4469 at 90, 0.2473 at 15. Dropping a point P between A and B with AP under 1 px removes the triangle APB, up to 0.5 x AP x PB, and PB can be one arc chord, 2r sin(0.125) = 5.43 client px at this radius, so the rule itself allows a correct seam of up to about 2.7 px2. The guard holds with 1.65 times headroom on this fixture, and the refused behaviour exceeds it by far (unit 623 px2, browser 0.44 image px2, about 12 client px2 at the capture's scale), so the rows are red where they should be. But a correct change to the arc step or the radius rule could turn them red, and the comment's "by at most its seam" reads like a derived bound. Fix: either state it as a measured fixture tolerance with the measured figure and the headroom, or derive it, for example the half product of minSpacing and the arc chord. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | page.html:13743-13753. With the null-entry branch removed, a null `entry` in the current generation is now stored as a report, and `paintChecks` would show "Checking." for that file for the rest of the open. I checked it cannot happen today: `fetchChecks` returns null only on an AbortError, raised only by `ensureFile` and `postFile` when `openFiles` or `openIds` were replaced, and both replacements (page.html:2148-2150 and 5303 with 5344) bump `currentGeneration`, so the `continue` at 13747 catches it. The pump relies on that silently. One clause at 13747 saying a null entry only comes with a left generation would keep a later `fetchChecks` change from storing null. |
| N2 | The clamp now runs in client px and the ring goes back through `clientToImage`, so "never gains a point outside it" holds to float rounding of the round trip, not exactly as round 3's image-space clamp did. Under the B2 mutation the read showed x 128.0000060604725, which is the scale of that rounding. Harmless for the label, worth a word in the sculpt.ts JSDoc beside `SculptExtent`. |

## Pass 3's findings

| Pass 3 | Status | Evidence |
|--------|--------|----------|
| D1 | Closed, except D2 above | The clamp is inside `sculptPush` before `dropBelowSpacing` (sculpt.ts:1063-1069), the side is read once by `sculptExternal` at the press and kept (page.html:10083, 10109), and the page clamps nothing itself. Mutations below |
| S1 | Closed | README:729-733, use.html:875 and more.html:155 now say the label measures the image for a freehand contour and that a spline's control points stay inside while the curve may leave it. True against the code: `mappedClientPoints(vp, note.points)` pushes a spline's control points |
| S2 | Closed | The null-entry guard and its comment are gone (page.html:13743-13747), as `saveMarks`' was. See N1 |
| N1 | Closed | `bounded` builds its Error before the wait, so the stack holds the call site. Eleven formerly shared names are now distinct. Some generic waits still share names ("the next image never showed" five times), which the stack now locates |
| N2 | Closed | The stale JSDoc above the retirement note in marks.mjs is removed |
| N3 | Closed | The `observeReplacedPart` comment names the replacement's own check |

## The questions asked

- **The optional `external`.** No caller reaches the fallback: see S1.
  It is not a departure for the page, and it is a weak contract for the
  package.
- **index.ts and index.test.ts.** The swap of `clampToImageExtent` for
  `sculptExternal` and the `SculptExtent` type is needed by the ruling,
  because the page may do no geometry and must ask the rule for the press's
  side. The census in index.test.ts:166-174 lists `sculptExternal` and
  drops `clampToImageExtent`, and index.test.ts passes (6 tests). The
  `sculptExternal` row in sculpt.test.ts covers inside, outside and the
  four refusals. The LLD is D1.
- **`clampToImageExtent`.** `git grep` finds it only in the review files.
  No caller, no doc, no test, and `packages/core/dist` was rebuilt clean.
- **The thresholds, recomputed by hand.** The radius is the page's press
  rule, the hypot of the press (125, 24) to the nearest corner (126, 20),
  sqrt(17) = 4.1231056 image px, times 5.2753 = 21.7506 client px. The
  right edge is 128 x 5.2753 = 675.2384 client px, which the row's final
  `toBe(extent.maxX)` asserts exactly and the clamp returns exactly. The
  drawn loop is 64 image px2, 64 x 5.2753^2 = 1781.04 client px2, and my
  replay ends at 2090.78 client px2, 75.13 image px2, so the region grew.
  The browser guard 1 / (f.x f.y) is 1 client px2 carried into image px2
  correctly. The 1 itself is S2.
- **Docs.** True against the code apart from D2's mid-drag zoom.

## Mutations, each alone

| Mutation | Suite | Result |
|----------|-------|--------|
| M1 sculpt.ts: `outside` always from containment, the press's side ignored | sculpt.test.ts | Red, "expected 1466.77 to be greater than or equal to 2089.20", the notch |
| M2 sculpt.ts: clamp after `dropBelowSpacing` | sculpt.test.ts | Red, "expected 0.6898 to be greater than or equal to 1", the spacing |
| M3 sculpt.ts: clamp removed | sculpt.test.ts | Red, "expected 676.51 to be less than or equal to 675.2384" |
| M4 sculpt.ts: `sculptExternal` returns containment uninverted | sculpt.test.ts | Red, "expected true to be false" |
| M5 sculpt.ts: the `minX > maxX` refusal removed | sculpt.test.ts | Red, the crossed extent returns a ring |
| B1 page.html: `undefined` passed for `sculpt.external` | marks-history.mjs | Red, "drag step 7 shrank the region from 66.75 to 66.31 image px2, past the seam's own wobble 0.0257" |
| B2 page.html: `undefined` passed for `sculpt.extent` | marks-history.mjs | Red, "drag step 4 left the picture: x runs 118.0000033 to 128.0000061" |

## Verified clean

- `npx vitest run packages/core/src/sculpt.test.ts`: 45 passed.
- `npx vitest run packages/core/src/index.test.ts`: 6 passed.
- `npx vitest run examples/folder-viewer`: 569 passed, 8 files.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npm run build --workspace packages/core`, then marks-history.mjs on its
  own under the 900 s bound: exit 0 in 11 s.
- `python3 scripts/prose_check.py`: OK, 2102 files.
- Duplicate top-level declaration scan of page.html: exit 0.
- No `target/` was created at the worktree root. Every mutation was
  restored with `git checkout` of its file, and git status is as found
  apart from this report.

Verdict: not clean. D1 is a doc paragraph. D2 needs the extent read per
move or the wheel blocked during a sculpt, with a row that zooms mid-drag.
