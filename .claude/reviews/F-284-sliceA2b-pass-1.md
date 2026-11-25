# F-284 slice A2b, review pass 1

Commit 3b0237ac on 63813291. Scope: `packages/core/src/sculpt.ts` (the push,
lines 494-938) and `packages/core/src/sculpt.test.ts` (the new describe
block). Reference: `@cornerstonejs/tools` 5.8.2 `SculptorTool.js` and
`SculptorTool/CircleSculptCursor.js` under the oracle's `node_modules`,
version read from its `package.json`.

Method. The port was read beside the reference line by line. The five
fixture cases were recomputed from the row's geometry alone in
`scratchpad/rev-284p1/fixture.py`. A differential harness
(`scratchpad/rev-284p1/refpush.mjs`, `diff2.mjs` to `diff4.mjs`) transcribes
the reference walk literally (`intersect`, `getContourSelections`,
`findNext`, `findMergeable`, the `sculpt` loop, `interpolatePoints`,
`pushArr`) with an identity viewport and `closed = true`, layers the plan's
stated departures around it exactly as Scope 2 states them (normalise by
signed area, containment per press, equal-angle null, all-skipped null,
minSpacing drop before the reversal back), and compares against the port
compiled with esbuild over 200000 random rings per generator.

## Defects

**D1. `packages/core/src/sculpt.ts:639`, the wrap crossing's index is
`i % length` where the reference stores `i` (`SculptorTool.js:204`).**
This is a difference from the reference walk that no plan departure states.
When the transition falls between the last vertex and the first, the
reference records `index: length` and the port records `index: 0`. The
unwrapped `relIndex` comes out the same, but the selection sort at
`sculpt.ts:745` (`SculptorTool.js:257`) and the merge test at
`findMergeableSelection` (`SculptorTool.js:277`) read the raw `index`, so a
wrap entry sorts first in the port and last in the reference.

Failure scenario, measured. Over 200000 star-shaped simple rings (alternating
radii, so several crossings) the port and the literal reference with the
plan's departures disagree on 28021 pushes. 27643 of those are the same
ring rotated to a different start vertex, which changes the note's stored
drawn order. 378 are different rings. Example: the 22-vertex simple ring
(2, -10), (15, -32), (7, -8), (22, -14), (8, -2), (17, 0), (10, 3), (12, 8),
(4, 4), (15, 32), (1, 9), (-4, 30), (-4, 9), (-19, 22), (-7, 4), (-26, 8),
(-8, 0), (-14, -4), (-7, -5), (-15, -17), (-5, -10), (-4, -27), centre
(10, -6), radius 12: the port returns 30 points with signed area 976.0, the
reference returns 29 points with signed area 472.2. Over random
self-intersecting rings there are also 670 cases where one side returns
null and the other commits. Changing line 639 to `index: i` alone takes
every count to zero in all three generators, so this is the only
divergence the harness finds.

No test catches it. The mutation `index: i` (M7 below) leaves all 30 tests
green, and the port and the `index: i` form produce identical output on all
five fixture cases (`scratchpad/rev-284p1/cases.mjs`).

Fix: push `index: i` as the reference does. `pushRange` already wraps
through `% src.length` and `pushArcSamples` already reads
`points[index % points.length]`, so nothing else changes. Pin it with a
test. The cheapest one needs no new geometry: rotate the row's fourth ring
so the ring starts at a different vertex (its exit crossing is already at
the wrap, `(False, 0, -2.473303)` in the recomputation) and assert the
result is the row's 18 points in the order the reference produces. If the
lead prefers `i % length`, it is a departure and belongs in Scope 2 and
"What the specification does not cover", with its measured effect.

## Smells

**S1. `packages/core/src/sculpt.ts:546-575`, the containment test differs
from the reference's call, and the comment says it does not.** The reference
calls `containsPoint(polyline, canvasPoint, { closed: true })`
(`SculptorTool.js:384-386`). In `containsPoint.js`,
`shouldClose = !closed`, so `closed: true` sets
`maxSegmentIndex = length - 2` and the closing edge from the last vertex
to the first is never tested. The option means "the polyline already
repeats its first point". `ringContains` tests every edge, the closing
one included. The doc comment at lines 547-549 calls it "the reference's
containsPoint ... with closed set", which is false.

Measured against the reference module itself: for the row's third ring,
`containsPoint(r3, [0, 0], { closed: true })` returns `false`, so the
reference decides that press is **external** and pushes over the far side,
22 points shrinking the region, where the row and the port give internal.
The fixture row's third case therefore relies on this difference, and the
plan never states it. The port's behaviour is the better one and matches
Scope 2's sentence "a press whose centre is inside the contour is
internal". Mutation M5c (drop the closing edge) goes red on that case, so
the behaviour is pinned.

Fix: the lead records this as a stated departure in Scope 2 and "What the
specification does not cover", with the case-3 evidence. The comment at
547-549 then names the departure instead of claiming parity.

**S2. `packages/core/src/sculpt.ts:865-879` and `:936`, the minSpacing
drop has no test that can fail.** AC2 lists "inserting points closer than
minSpacing 1" among the things the tests must catch. Mutation M6 (replace
the drop with `pushed.slice()`) leaves all 30 tests green. Ruling on the
implementer's report follows under "Rulings".

**S3. `packages/core/src/index.ts:239`, `sculptPush` is not exported, and
neither the export census nor the public API document mentions it.** The
plan's "Proposed new public surface" names `sculptPush` as an exported
function of `packages/core`. Slice A2a set the precedent for the same plan:
`c234f496` exported `markNearGeometry` from `index.ts`, added it to the
`PUBLISHED` list in `packages/core/src/index.test.ts`, and added a
paragraph to `docs/lld/public-api.md`. A2b does none of the three. Failure
scenario: the page slice imports `sculptPush` from the built library,
finds it missing, and either adds the export without the census and LLD
lines or reviews a diff that mixes surface changes into page work. Ruling
below.

## Nitpicks

**N1. `packages/core/src/sculpt.ts:505-507`, the comment above
`ARC_STEP_RAD` describes minSpacing.** "The plan's own floor. 5.8.2 never
reads a spacing floor, this is the caller-supplied minSpacing argument"
sits over `const ARC_STEP_RAD = 0.25`, which is the reference's literal
step at `SculptorTool.js:229`. Fix: replace it with a line citing `:229`
and move the minSpacing sentence to `dropBelowSpacing`.

**N2. `packages/core/src/sculpt.ts:784`, exact equality where the
reference uses a tolerance.** The reference skips the arc when
`isEqual(vec3.length(p1 - p0), 0)` (`SculptorTool.js:217`), and
`@cornerstonejs/utils` `isEqual` has `DEFAULT_EPSILON = 1e-5`. The port
tests `p0.x === p1.x && p0.y === p1.y`, and the comment at 766-767 calls it
"the reference's isEqual guard". The difference is reachable only with two
vertices within 1e-5 of each other that straddle the circle, so it is
practically invisible. Fix: `Math.hypot(p1.x - p0.x, p1.y - p0.y) <= 1e-5`
citing `:217`, or say in the comment that it is exact.

**N3. `packages/core/src/sculpt.ts:858-863`, the drop does not test the
ring's closing pair.** Scope 2 says a point closer than minSpacing "to its
predecessor" is dropped, and on a closed ring the first point's
predecessor is the last. The port says in its comment that the first point
has no predecessor, so a pushed ring can still end with a last and first
point less than 1 client px apart. That is a reasonable reading, but it is
the implementer's and not the plan's. Fix: the lead rules on which reading
holds and the comment cites the ruling.

## Rulings on the questions put to this pass

**Question 3, the minSpacing drop.** It can be checked without deriving a
ring. Two tests, smallest first:

1. A seam, like the one the lead ruled for the skipped-selection no-op.
   Export `dropBelowSpacing` from `sculpt.ts` only, not from `index.ts`, and
   assert that `[(0, 0), (0.5, 0), (2, 0)]` at minSpacing 1 returns
   `[(0, 0), (2, 0)]`. The rule alone gives that answer, no geometry has to
   be derived, and M6 turns it red because three points come back. A second
   line, `[(0, 0), (0.6, 0), (1.2, 0)]` returning `[(0, 0), (1.2, 0)]`,
   pins "the predecessor kept", which means the last kept point and not the
   original neighbour.
2. Through `sculptPush`, with no new expected values. Take the row's first
   ring with one extra vertex (20, 30.5) after (20, 30). The added vertex is
   far outside the circle, so the walk, the crossings and the arc are the
   row's unchanged, and the expected output is the row's first case
   verbatim, 14 points, because the drop removes (20, 30.5). I checked it
   against the compiled port (`scratchpad/rev-284p1/drop.mjs`, 14 points).
   M6 returns 15. Putting the same pair into the row's second
   (counter-clockwise) ring would also pin "on the clockwise working copy
   before the reversal back", because the drop then keeps the other point
   of the pair.

Option 1 is the smallest. Option 2 stays within the lead ruling, because
the expected values are the row's own, and it is the only one that reaches
the ordering clause.

**Question 4, the export.** It belongs in this slice. The plan's public
surface section names `sculptPush` as an exported function, and slice A2a
exported its function in its own slice with the census entry and the
`docs/lld/public-api.md` paragraph. The slice that adds the function owns
its surface, so it is reviewed once beside the function's contract and not
mixed into page work. `sculptApplySelections` and `SculptIntersection`
stay unexported from `index.ts`, per the lead ruling for slice A2.

## Mutations

Each one was applied to `sculpt.ts`, then `sculpt.test.ts` was run and the
file restored with `git checkout`.

| # | Mutation | Result |
|---|----------|--------|
| M1 | external branch off, `if (false) ae = aeAlt` | red, 3 (cases 1, 2, seam) |
| M1b | aeAlt made the increasing arc | red, 3 (cases 1, 2, seam) |
| M2 | normalisation off, `reversed = false` | red, 1 (case 2) |
| M3 | equal-angle guard removed | red, 1 (case 5) |
| M4 | skip guard removed | red, 1 (seam) |
| M5a | containment always external | red, 2 (cases 3, 4) |
| M5b | containment always internal | red, 2 (cases 1, 2) |
| M5c | containment without the closing edge, as the reference's call | red, 1 (case 3) |
| M6 | minSpacing drop removed | **green, 30 of 30** (S2) |
| M7 | the reference's `index: i` at line 639 | **green, 30 of 30** (D1) |

## Verified clean

- The departures Scope 2 states are all present and match it.
  Normalisation by `getSignedArea`'s formula and the reversal back happen
  at `sculpt.ts:924-925` and `:937`. External is decided per press by
  containment at `:926`. Both arc branches are at `:788-793` and match
  `SculptorTool.js:223-227` with `closed` fixed true. Crossings are paired
  by `findNext` with the reference's NaN `lastAngle` quirk, sorted, and
  merged at `:716-755`, which matches `:235-271` and `:273-309` apart from
  D1. The equal-angle no-op is at `:795-797`. The every-selection-skipped
  no-op is `null` from the seam at `:849-853`, which matches `:137-149`.
  The drop runs on the clockwise working copy before the reversal at
  `:936-937`.
- The other differences from the reference are all stated by the plan or
  have no observable effect. Client space replaces world space and the
  client radius replaces the world radius (lead ruling P2-D3). The sample
  form `(a0 * (count - i) + i * ae) / count` is the reference's literal
  one. The pairing works on a copy of the crossings rather than mutating
  the caller's. A missing `lastEnter` or `relIndex` returns null where the
  reference would throw, and neither is reachable.
- I recomputed the five fixture cases independently from the row's
  geometry. Signed areas are +1000, -1000, +1400 and +2280. Case 1 gives
  a0 2.677945, ae 0.463648, count 9, step -0.246033 and the ten samples
  the row prints. The other-way arc has count 17. The fixed 0.25 rad step
  gives a second sample of (-7.5598, 6.5460) and an end of (7.7886, 6.2719).
  Unnormalised, case 2 takes aeAlt -3.605240 with count 17. Case 3 is
  internal and gives the row's ten samples. Case 4 has crossings at
  -0.668289, 0.668289, 2.473303 and -2.473303, two arcs of count 6 through
  (15, 0) and (-15, 0), and 18 points. Case 5 has both crossing angles at
  0.463648. All of it agrees with the row.
- Every sample the row lists is asserted to 1e-4. That covers all ten
  samples and four corners in cases 1, 2 and 3, and for case 4 the
  length 18, the four corners, both arcs' end angles, the midpoints
  (15, 0) and (-15, 0), and every arc sample on radius 15. Case 5 asserts
  null and an untouched input.
- The seam test follows the lead ruling for slice A2: it drives two
  selections through `sculptApplySelections`, derives no new ring, and
  `sculptApplySelections` is not exported from `index.ts`.
- The caller's list is never written, and cases 1 and 5 assert it.
- `npx vitest run packages/core`: 61 files, 1247 tests passed.
  `npx tsc --build`: clean. `npx eslint packages/core/src`: clean.
  `python3 scripts/prose_check.py`: OK over 2022 files.
- `git status` matches what I found apart from this report. Only the
  pre-existing untracked `node_modules` link remains.

F-284 slice A2b, pass 1: 1 defects, 3 smells, 3 nitpicks.

Verdict: not clean. D1 needs `index: i` (or a lead-stated departure) and a
pinning test. S1 needs a lead-stated departure and a corrected comment. S2
needs the drop test from the ruling above. S3 needs the export, the census
entry and the LLD paragraph in this slice.
