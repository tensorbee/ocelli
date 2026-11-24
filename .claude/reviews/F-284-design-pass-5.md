# F-284 design review, pass 5

Reviewed file: `.claude/plans/F-284-design.md` (1184 lines, working tree)
sha256: `f4bd2f9e3681ea1179c6c8ca0df7645a9859e394ebbb15a5374aba1c0998f21b`
(`shasum -a 256 .claude/plans/F-284-design.md`)
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-24
Tree: `sprint/s49` at `fa713c9a`, the plan modified in the working tree
(`git diff HEAD --stat` shows 247 insertions and 84 deletions)
Judged against: pass 4 in `.claude/reviews/F-284-design-pass-4.md`, the
tree, cornerstone3D 5.8.2 under `tools/oracle/node_modules/@cornerstonejs`,
and every lead ruling at plan lines 1063-1184, the pass 4 rulings at
1165-1184 included.

New citations re-checked and correct, not repeated below:
`getSignedArea.js:11-17`, `getWindingDirection.js:2-4` (returns 1 for a
signed area `>= 0`, and `ContourWindingDirection.Clockwise = 1` at
`types/ContourAnnotation.js:5`), `updateContourPolyline.js:33-35`,
`drawLoop.js:149`, `closedContourEditLoop.js:110` and `:221`,
`SplineROITool.js:628`, `LivewireContourTool.js:656`,
`SculptorTool.js:137-149`, `:223-224`, `:231`, `:235-271`, `:376-386`,
`page.html:4216`, `:4227`, `:5170`, `:5171`, `:5176`, `:5177`, `:5195`,
`:5209`, `:5292`, `:9689-9692`.

## Fixture recomputation

Script `sculpt.py` in this directory reimplements `intersect`,
`getContourSelections`, `findNext` (including its `-Infinity` start, which
makes the first relative angle `NaN` in JS, reproduced), `findMergeable`,
`pushArr`, `interpolatePoints` and `getEdge` from 5.8.2, plus
`getSignedArea` and `containsPoint`, on an identity canvas, and applies the
plan's normalisation (reverse when signed area is negative, walk, reverse
back). Every expected value in fixture row 940 matches:

| Case | Plan value | Recomputed |
|------|-----------|------------|
| 1 clockwise, external | area +1000, a0 2.677945, ae 0.463648, count 9, ten samples (-8.9443, 4.4721) to (8.9443, 4.4721), (0, 5) removed | identical, ring is the four corners then the ten samples, 14 points |
| 2 counter-clockwise | area -1000, normalised result the ten samples reversed ahead of the four corners, raw walk `aeAlt` -3.605240 count 17 | identical, raw walk reaches (1.1939, -9.9285) on the far side |
| Flip H of case 1 | AC2: not pushed outward | x negated gives area -1000, normalised result the same indent |
| 3 internal | area +1400, internal, a0 0.463648, ae 2.677945, count 9, samples (8.9443, 4.4721) to (-8.9443, 4.4721) | identical, `containsPoint` true |
| 4 four crossings | area +2280, midpoint angles -0.668289, 0.668289, 2.473303, -2.473303, two selections merged into one, arcs 5.614896 to 6.951475 and 2.473303 to 3.809882, count 6 each, through (15, 0) and (-15, 0), 18 points | identical, merged selection `[E2, X3, E5, X6]`, 18 points, all four corners kept |
| 5 equal angles | midpoints (8, 4) and (4, 2) at 0.463648, count 0, internal | identical, area +3001.5, the reference itself appends one `(NaN, NaN)` sample, so the no-op replaces a real reference fault |

## Pass 4 disposition

| Pass 4 | Disposition | Evidence |
|--------|-------------|----------|
| P4-D1 winding | Closed, spawned P5-D1 | Plan 260-278 states the signed-area test, the reversed working copy and the reverse back, cites the storage normalisation and the flips. Fixture case 2 recomputes. AC2 at 744 carries the counter-clockwise and Flip H cases with the wrong implementation named. The Deviations text that describes it is false, P5-D1 |
| P4-D2 internal press | Closed | Plan 284-292 decides `external` per press with `containsPoint` and implements both arms of `:223-227`. Fixture case 3 recomputes. AC2 carries the internal press and "an internal press taking the external arc" |
| P4-S1 baseline | Closed | Plan 369-372 and 439-442, rows 653, 676, 677 and 691 name the baseline as the same tracking UID's group in the list the view was last derived from, moved on put, batch put, `removeAnnotation`, `refreshAnnotations`, undo, redo and folder reset. AC2 carries the save then push case |
| P4-S2 several crossings | Closed, spawned P5-N1 | Plan 292-298 states the pairing, sort, merge, the negative-area skip and the first-selection write. Fixture case 4 recomputes to 18 points |
| P4-N1 zero-length arc | Closed | Plan 302-305 and 130-133, state row 667: equal angles return the ring unchanged with no entry. Fixture case 5 recomputes to count 0 |
| P4-N2 generation check | Closed | Plan 412-416 names the new `if (generation !== currentGeneration) return false`. `page.html:5170` is the assignment, `:5209` the read loop's check, `:5292` the boolean return |

## New findings

### P5-D1. Defect. The Deviations section calls the per-push winding normalisation "the reference's own rule", but 5.8.2 never normalises in the sculptor, and after a flip it pushes outward where this plan indents

Plan lines 988-993 (Deviations), 960-967 (Parity), 108-138 ("What the
specification does not cover").

Evidence:
- Plan 991-992 reads "the winding normalisation, the per-press internal
  and external branches and the crossing pairing are the reference's own
  rule (`SculptorTool.js:223-227`, `:235-271`)". Neither range, nor any
  line of `tools/SculptorTool.js` or `SculptorTool/CircleSculptCursor.js`,
  computes a winding. The only `getSignedArea` call in the sculptor is the
  multi-selection skip at `:138`. The reference normalises once, at
  storage, through `updateContourPolyline` at draw and edit time, and the
  sculptor's own `points.splice` write at `:147-148` never re-normalises.
- So in 5.8.2 a contour drawn unflipped is stored clockwise in canvas
  space, and after Flip H its canvas winding is reversed while the sculptor
  still takes `aeAlt` for an external closed press. Recomputed: case 1's
  ring with x negated, area -1000, walked raw, gives `aeAlt` -3.605240,
  count 17, through (1.1939, -9.9285) and (-1.1939, -9.9285), the arc over
  the cursor's far side. The plan's own Scope 2 says as much at 276-277,
  "so the normalisation is the push's own step".
- AC2's Flip H case therefore asserts a result that 5.8.2 does not
  produce, yet "What the specification does not cover" names only the
  `minSpacing` floor, the equal-angle no-op and spline sculpting as
  departures, and Parity at 964 lists "its direction rule against
  `:223-227`" without the flipped exception. A parity check of the
  sculptor under Flip H finds a divergence that the record says does not
  exist, the unverifiable-claim class that P3-D1 was.

Fix: in "What the specification does not cover", add that the push
normalises the client ring's winding on every push, a departure from
5.8.2, which normalises only at storage (`updateContourPolyline.js:33-35`
through `drawLoop.js:149`) and so pushes a stored contour outward after
Flip H or Flip V, taken because the plan keeps drawn order (AC5) and the
flips are live. Replace plan 990-992's "the winding normalisation, the
per-press internal and external branches and the crossing pairing are the
reference's own rule" with "the per-press internal and external branches
and the crossing pairing are the reference's own rule
(`SculptorTool.js:223-227`, `:235-271`, `:376-386`), and the per-push
winding normalisation is a named departure under What the specification
does not cover". In Parity at 964, name the flipped view as outside the
direction-rule observation.

### P5-N1. Nitpick. "While more than one selection remains" is not the reference's condition, and the all-skipped outcome has no stated entry rule

Plan lines 294-298, state row 667.

Evidence: `SculptorTool.js:137` tests `contourSelections.length > 1`, the
length of a list the loop never shortens, so with two selections both are
tested and, when both have negative area, the loop ends without writing
(`:147-149` never reached) and the ring is unchanged. Read as a count of
selections left, "remains" skips the first and then writes the second
unconditionally, a different ring. The state row names "no entry" for
equal angles and for no mark in the radius, but not for an all-skipped
push, so the gesture may still push a history entry for an unchanged ring.

Fix: write "is skipped when the walk produced more than one selection
(`SculptorTool.js:137`, the count taken before the loop)" and add "Every
selection skipped: the ring is returned unchanged, no entry" beside the
equal-angle clause in Scope 2 and state row 667.

### P5-N2. Nitpick. For a counter-clockwise ring the plan does not say whether the minSpacing drop runs before or after the result is reversed back, and the dropped point differs

Plan lines 262-266 and 305-309.

Evidence: the drop removes "the later point of the pair, the predecessor
kept". On the clockwise working copy the later point of a close pair is
the earlier one in drawn order once reversed back, so a drop before the
reversal and a drop after it keep different points of the same pair. Both
readings fit the text, which states the reversal at 264-266 and the drop
as "Then any point in the resulting ring" at 305. Fixture case 2 has no
close pair, so no row decides it.

Fix: state the order, for example "the drop runs on the clockwise working
copy before the result is reversed back", and give fixture case 2 or a
sibling one pair closer than 1 client px with the point kept.

## Counts and verdict

Defects 1, smells 0, nits 2.

Pass 4: 6 of 6 closed. P4-D1 spawned P5-D1, P4-S2 spawned P5-N1, the
normalisation step of P4-D1 spawned P5-N2.

Every sculptor fixture the fix round added recomputes under 5.8.2's code
to the plan's values, so the arithmetic is right. The remaining defect is
a false parity sentence, not wrong behaviour: the plan's push is better
than the reference under a flip and only fails to say so.

Verdict: not ready as written, because P5-D1 is a false claim about the
reference. All three fixes are text-only edits to Scope 2, the state row,
the spec-gap list, Parity and Deviations, with no new arithmetic, so the
next pass should be confirmatory.
