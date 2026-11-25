# F-284 slice A2b, review pass 2

Fix round 0cadda81 on the lead rulings d972573e, over the slice 3b0237ac.
Scope: `git diff 3b0237ac..HEAD`, which is `packages/core/src/sculpt.ts`,
`packages/core/src/sculpt.test.ts`, `packages/core/src/index.ts`,
`packages/core/src/index.test.ts` and `docs/lld/public-api.md`, judged
against pass 1 and the section "Lead rulings for the sculptor push, slice
A2b review pass 1" in `.claude/plans/F-284-design.md`. Reference:
`@cornerstonejs/tools` 5.8.2 `SculptorTool.js` and `@cornerstonejs/utils`
`utilities/math/isEqual.js` under the oracle's `node_modules`.

Method. The port was rebuilt with esbuild into `scratchpad/rev-284p2/`.
Pass 1's `refpush.mjs` and `diff2.mjs` to `diff4.mjs` were copied there.
The copy of `refpush.mjs` had one line changed so its point guard is the
reference's `isEqual(length, 0)`, `<= 1e-5`, instead of pass 1's exact
test, which makes it the literal reference under the new ruling. A new
sweep, `sweep.mjs`, runs five generators (float stars, integer and float
self-intersecting rings, dense quarter-pixel rings, figure eights) with
float centres and radii, and pushes every ring at **every rotation of its
start vertex**. `nearangle.mjs` probes near-equal entry and exit angles.

## Pass 1 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1 wrap index | closed | `sculpt.ts:650-653` records `index: i`. `diff2`, `diff3` and `diff4` give 0 rotations, 0 real, 0 null mismatches each over 200000 rings. The sweep differs on 0 of 1767910 pushes. The literal reference on the test's rotated ring returns the 18 points the new test asserts, in that order (`wrap.mjs`). Restoring `i % length` turns the new test red, 1 of 34, and the sweep then differs on 9971 of 353540 pushes, so the harness can see the defect. |
| S1 containment | closed | The lead ruled it a stated departure. The comment at `sculpt.ts:546-560` now names it, the closing-edge reason and the case-3 evidence. Scope 2 at plan line 295 still reads `!containsPoint`, which the ruling section supersedes and is the lead's text, not this slice's. |
| S2 drop untested | closed | Three tests. The drop disabled inside `dropBelowSpacing` turns all three red. The drop removed at the call site turns the two `sculptPush` tests red, the seam test calling the function directly. Moving the drop after the reversal back turns the clockwise-ordering test red, 1 of 34. |
| S3 export | closed | `index.ts:239-245` exports `sculptPush`, the census at `index.test.ts:172` lists it under an updated comment, and `public-api.md:381` documents it. `dropBelowSpacing`, `sculptApplySelections` and `SculptIntersection` stay out of `index.ts`, and the census test's exact-keys comparison passes. |
| N1 ARC_STEP_RAD comment | closed | `sculpt.ts:505-507` cites `SculptorTool.js 229`, and the minSpacing sentence moved to `dropBelowSpacing`. |
| N2 point equality | closed in code | `sculpt.ts:801` is `Math.hypot(...) <= 1e-5`. The reference's only `isEqual` call in `SculptorTool.js` is `:217`, `isEqual(vec3.length(v), 0)`, and `isEqual` on two numbers is `Math.abs(a - b) <= 1e-5` (`DEFAULT_EPSILON`), so a length `<= 1e-5` is the same test, the 2D hypot being the vec3 length with z 0. It is unpinned, see N1 below. |
| N3 closing pair | closed | See "N3 against the reference" below. |

## Defects

**D1. `packages/core/src/sculpt.ts:812`, angle equality is still exact,
against the lead ruling.** The ruling reads "Angle and point equality use
the reference's `isEqual` tolerance of 1e-5, not exact equality". The fix
round applied it to the point guard only. The equal-angle no-op is
`count === 0`, which holds only when `a0` and `ae` are bit-identical: any
gap, however small, gives `count` 1 or more.

Failure scenario, measured (`nearangle.mjs`). The Tests row's fifth case,
with its vertex (4, 10) moved to (4.000001, 10), gives an entry and exit
angle gap of -5.0e-8 rad. The press is internal and `a1 < a0`, so `ae`
becomes `a1 + 2 pi`, `count` is 26, and the port returns a 34-point ring
with a full lap of 27 arc samples round the cursor instead of null. At
(4.0001, 10), a gap of -5.0e-6, still inside 1e-5, the result is the same
34 points. At (3.999999, 10) the gap is +5.0e-8 and the port commits an
8-point ring. The page reaches this: the ring arrives through
`imageToClient`, so two midpoints that are collinear with the centre in
image space are the fifth case's geometry with floating noise on top, and
the row's own no-op becomes a wrapped loop drawn into the mark and
committed to history. No test can see it, since the fifth case's angles
are bit-identical.

Fix: decide the equal-angle no-op on `Math.abs(a1 - a0) <= 1e-5` after the
`% TAU` normalisation, citing the ruling, before `ae` is chosen, and pin it
with the fifth case perturbed by 1e-6 at (4, 10) asserting null. The
reference has no angle guard at all, so the comment should say the
tolerance is the ruling's use of `isEqual`, not a reference call site.
Whether a gap that wraps across 0 and 2 pi (a0 near 0, a1 near 2 pi)
counts as equal is the lead's to say, and the test should name the
answer.

## Smells

**S1. `docs/lld/public-api.md:381` and `sculpt.ts:910-914`, the null cases
are not the exact set.** Both say null covers "a push with no vertex within
the radius". A ring entirely inside the circle also has no crossing and
returns null: `sculptPush([(-1, -1), (1, -1), (0, 1)], 0, 0, 10, 1)` is
null. That matches the reference, `intersections` empty at `:117-119`, so
the code is right and the contract is not. Separately the LLD says a point
is dropped when closer than minSpacing "to its predecessor", where the code
and the seam test say the last kept point, and it does not say the first
point is not compared with the last. Failure scenario: a page test written
from the LLD, as the hard rules require, takes an all-inside press for a
push that commits. Fix: "a push whose ring never crosses the cursor
circle, no vertex within the radius or every vertex within it", and "to
the last kept point, the ring's first point compared with nothing" in both
places.

## Nitpicks

**N1. `sculpt.ts:801`, the 1e-5 point guard is unpinned.** Reverting it to
`p0.x === p1.x && p0.y === p1.y` leaves 34 of 34 sculpt tests green. Pass 1
rated the difference practically invisible and the ruling does not ask for
a test, so this is recorded rather than required. A pin is an entry and
exit vertex pair 1e-6 apart straddling the circle.

**N2. `sculpt.ts:882-886`, two sentences in the drop's comment are
inexact.** "interpolatePointsWithinMaxSpacing ... whose stored value is
never read" attaches the stored value to the helper, where the value never
read is `sculptData.maxSpacing` stored at `:107`, the helper taking its own
argument. "the only adjacent-pair walk in the file" is false: `intersect`
(`:163-208`) walks `points[i - 1]` and `points[i]` across the wrap. It is
the only adjacent-pair spacing walk. The conclusion, that the reference
runs no spacing pass and never compares the last point with the first, is
true.

## N3 against the reference

`SculptorTool.js` 5.8.2 has no minSpacing drop. `config.minSpacing` is read
once, at `:107`, into `getMaxSpacing`, which is
`Math.max(toolSize / 4, minSpacing)` (`CircleSculptCursor.js:39-40`), and
the result is stored in `sculptData.maxSpacing`, which nothing reads.
`interpolatePointsWithinMaxSpacing` (`:310-321`) has no caller in any
`@cornerstonejs` package under the oracle's `node_modules` (grep over
`dist/esm`, declaration files aside). It would compare the last point with
the first through `contourIndex` (`:314`, `:483-485`), and it inserts above
a spacing rather than dropping below one. So the reference never compares
the ring's last point with its first, and the port's linear pass, the
first point with no predecessor, is the only reading consistent with the
ruling "whatever SculptorTool.js does". The comment's conclusion is true.
Its two inexact sentences are N2.

## Mutations

Each applied to `sculpt.ts`, `sculpt.test.ts` run, the file restored with
`git checkout`.

| # | Mutation | Result |
|---|----------|--------|
| M1 | `index: i % length` | red, 1 (the wrap test) |
| M2 | drop disabled inside `dropBelowSpacing` | red, 3 (all three drop tests) |
| M3 | drop removed at the call site | red, 2 (the two `sculptPush` drop tests) |
| M4 | drop after the reversal back | red, 1 (the clockwise-ordering test) |
| M5 | point guard back to exact equality | **green, 34 of 34** (N1) |

## Verified clean

- The differential count: 0 differing pushes in each of `diff2`, `diff3`
  and `diff4` (200000 rings each) and 0 of 1767910 in the rotated sweep,
  null mismatches included.
- The wrap test's expected ring, its arc ends and its count 6 agree with
  the literal reference transcription on the rotated ring.
- `public-api.md`'s signature matches `sculptPush(points, x, y, radius,
  minSpacing)` returning a readonly ring or null, client px in and out, the
  caller list unwritten. Its refusals (non-finite input, non-positive
  radius, non-finite `minSpacing`, fewer than three points) match
  `sculpt.ts:930-946`. A negative `minSpacing` is accepted and drops
  nothing, which the code comment says and the LLD need not.
- `npx vitest run packages/core`: 61 files, 1251 tests passed.
  `npx tsc --build`: clean. `npx eslint packages/core/src`: clean.
  `python3 scripts/prose_check.py`: OK over 2023 files.
- `git status` is as found apart from this report, the pre-existing
  untracked `node_modules` link only.

F-284 slice A2b, pass 2: 1 defects, 1 smells, 2 nitpicks.

Verdict: not clean. D1 needs the ruling's 1e-5 angle tolerance on the
equal-angle no-op and a perturbed fifth-case test. S1 needs the exact null
cases and the drop's predecessor wording in the LLD and the doc comment.
