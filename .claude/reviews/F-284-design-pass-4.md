# F-284 design review, pass 4

Reviewed file: `.claude/plans/F-284-design.md` (1108 lines, working tree)
sha256: `266e7f17a4fd0b0fa8bdc682cb7a95e9426a24f261a905252d8c34069e60f4c8`
(`shasum -a 256 .claude/plans/F-284-design.md`)
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-24
Tree: `sprint/s49` at `8dd31c72`, the plan modified in the working tree
(`git diff HEAD --stat` shows 166 insertions and 79 deletions)
Judged against: pass 1 to 3 in `.claude/reviews/`, the tree, cornerstone3D
5.8.2 under `tools/oracle/node_modules/@cornerstonejs`, decision D13 and
CLAUDE.md. Every lead ruling at plan lines 1008-1108 is binding, including
the pass 3 ruling at 1107-1108 that "the push follows cornerstone3D 5.8.2's
rule exactly".

New citations re-checked and correct, not repeated below: `page.html` 1574,
5170, 5171, 5176, 5195, 9448, 9451, 9468-9470, 9476-9477, 9483-9485,
10138, 10172, 10188, 10192, 10803, 11049, 11050-11054, 11067, 11068,
11200-11201, 11207, 11208, `sr.ts` 145-166 and 203-206,
`annotation-state.ts` 92-93, `preview.rs` 3873-3878, `mark-documents.mjs`
360-363 and 597, `DEVIATIONS.md:98`, `SculptorTool.js` 126-133 and
219-233, `CircleSculptCursor.js` 39-40 and 50-57.

Worked example recomputed independently in Python under the reference's
`intersect`, `getEdge` and `interpolatePoints`, ring (-20, 5), (0, 5),
(20, 5), (20, 30), (-20, 30), centre (0, 0), radius 10, external and
closed: a0 = 2.677945, ae = 0.463648, count 9, and the ten samples match
plan line 893 to four places. The exact 0.25 rad step's second sample
(-7.5598, 6.5460) and last sample (7.7886, 6.2719) also match. The example
is correct only for that vertex order, see P4-D1.

## Pass 3 disposition

| Pass 3 | Disposition | Evidence |
|--------|-------------|----------|
| P3-D1 Parity contradicts body | Closed | Plan 915-919 now reads "its arc samples against `SculptorTool.js:229-233`, with the `minSpacing = 1` drop a named addition". Deviations 931-937 agree |
| P3-D2 push rule | Closed as written, new findings | Plan 256-273 states the walk, the midpoint angle, `aeAlt`, the inclusive samples and the drop, and 893 carries the worked example, which recomputes. The rule omits the reference's winding normalisation, P4-D1, and declares every push external with no route for an internal press, P4-D2 |
| P3-D3 Save refresh operation | Closed | `refreshAnnotations(state, puts)` proposed at 578-584, unit row at 894, LLD at 945-947 |
| P3-D4 one-UID image | Closed | Plan 447-458 omits IMAGE when either UID is empty, AC5 at 706 adds the instance-only case and its wrong implementation |
| P3-D5 revision collision | Closed | Plan 353-361: every revision from the counter, `remeasure`'s included, and a fresh `nextNote` id. AC3 at 704 has the move, move, erase, undo case |
| P3-D6 group identity | Closed, new smell | Plan 333-343 matches by tracking UID and compares structurally, fixture row 895. The baseline's update points are unnamed, P4-S1 |
| P3-D7 ETDRS spacing | Closed | `ETDRS ROW SPACING` NUM at 493-506, AC5 case and wrong implementation at 706, fixture at 895. `placeEtdrs` checks `row === column` at `page.html:9457`, so one stored spacing suffices |
| P3-S1 await position | Closed, new nit | Plan 378-383: awaited before `beginOpen` at `:5195`. The "existing generation check after the await" does not exist, P4-N2 |
| P3-S2 fround split | Closed | Plan 404-409 stops writing `froundPoints`. `grep -rn fround examples/folder-viewer/tests` shows `marks.mjs:216` applies `Math.fround` to the held points itself, so the existing suite is unaffected |
| P3-N1 line slips | Closed | 5176, 5171, 11049, 10803 and `DEVIATIONS.md:98` each by `sed -n` |
| P3-N2 laterality | Closed | Plan 506-508 recomputes through `etdrsLaterality` |

## New findings

### P4-D1. Defect. The stated rule omits the reference's clockwise normalisation, so a ring drawn counter-clockwise, or any ring under a horizontal flip, is pushed outward

Plan lines 256-273, Approach 2 at 735-741, fixture row 893, AC2 at 703,
ruling 1107-1108.

Evidence:
- The reference's direction rule `ae = aeAlt` for external and closed
  (`SculptorTool.js:223-227`) always walks the arc with decreasing angle
  from the entry. That indents the contour only when the ring is clockwise
  in canvas space. The reference guarantees this upstream: every closed
  freehand, spline and livewire contour is stored through
  `updateContourPolyline` with `targetWindingDirection:
  ContourWindingDirection.Clockwise`
  (`tools/annotation/planarFreehandROITool/drawLoop.js:149`,
  `closedContourEditLoop.js:110` and `:221`, `SplineROITool.js:628`,
  `LivewireContourTool.js:656`), which reverses the polyline when
  `getWindingDirection` (signed area `aX * bY - aY * bX`, sign `>= 0` is
  clockwise, `utilities/math/polyline/getWindingDirection.js`) disagrees
  (`utilities/contours/updateContourPolyline.js`, the `polyline.reverse()`
  branch).
- The plan keeps every ring "in drawn order" (plan 511-513, AC5) and states
  no orientation step, so the page's ring reaches `sculptPush` in whichever
  direction the user drew it. `imageToClient` also negates x under
  `vp.flipH` and y under `vp.flipV` (`page.html:9688-9691`), and the flips
  are live toggles (`page.html:4216`, `:4227`), so one flip reverses every
  ring's client winding.
- Recomputed: the fixture's ring reversed, (-20, 30), (20, 30), (20, 5),
  (0, 5), (-20, 5), signed area -1000, enters at midpoint (10, 5), a0 =
  0.463648, exits at 2.677945, `aeAlt` = -3.605240, count 17, and the arc
  runs (8.9443, 4.4721), (9.7495, 2.2243), ... (1.1939, -9.9285),
  (-1.1939, -9.9285), ... (-8.9443, 4.4721), over the cursor's far side.
  The contour now encloses the cursor disc, the opposite of a push. The
  same ring drawn clockwise and then flipped horizontally gives the same
  17-sample outward arc.
- The fixture row at 893 names three vertices "along y = 5" and not the
  ring's order or its other vertices, so it is the clockwise case only by
  accident of reading, and the plan's "exactly" (1107-1108) is false.

AC2's freeform case passes on the wrong implementation whenever the test
draws its freeform clockwise and never flips.

Fix: add to Scope 2 and Approach 2 that before the walk the push computes
the client ring's signed area as `getSignedArea` does and, when it is
negative, walks a reversed working copy and reverses the result back, so
the stored drawn direction is kept, citing `updateContourPolyline.js` and
`drawLoop.js:149`. A spline push applies the same test to the control
points in client space. State the fixture ring in full as (-20, 5),
(0, 5), (20, 5), (20, 30), (-20, 30), signed area +1000, and add its
reversal as a second fixture case whose result is the same ten samples in
reverse order. Add to AC2 a case that pushes a freeform drawn
counter-clockwise and a case that pushes after Flip H, wrong implementation
"a counter-clockwise or flipped ring pushed outward".

### P4-D2. Defect. Every push is declared external, but nothing stops a press inside the contour, and the external rule then carves the cursor out of the region

Plan lines 264-267, state row 626, AC2 at 703.

Evidence:
- The reference decides `external` per press as
  `!containsPoint(polyline, canvasPoint, { closed: true })`
  (`SculptorTool.js:376-386`). With the cursor inside a closed contour the
  condition at `:225-226` is false and `ae` stays `a1 < a0 ? a1 + 2 * Math.PI
  : a1`, an increasing arc that pushes the boundary outward.
- The plan says "The push is external, the cursor outside the contour"
  (264) and fixes `ae` to `aeAlt`, but the trigger at 242-243 and the
  state row at 626 accept any press with "a mark within the cursor radius",
  which includes a centre inside the contour. No refusal and no sentence
  is named for it.
- Recomputed: clockwise ring (20, 5), (0, 5), (-20, 5), (-20, -30),
  (20, -30), signed area +1400, centre (0, 0) inside, radius 10. The
  reference's internal rule gives a0 = 0.463648, ae = 2.677945, count 9, ten
  samples from (8.9443, 4.4721) through (1.2271, 9.9244) and (-1.2271,
  9.9244) to (-8.9443, 4.4721), outside the region. The plan's external
  rule gives count 17 through (1.1939, -9.9285) and (-1.1939, -9.9285),
  inside the region, so pressing inside a contour to enlarge it shrinks it
  instead, and the area label reports the shrunk contour.

Fix: either apply the reference's per-press test, `external` from
`containsPoint` on the client ring at the press (`SculptorTool.js:376-386`),
with `ae` chosen at `:223-227` for both values, and add the internal ring
above as a fixture case with its ten samples, or refuse a press whose
centre is inside the contour with a named sentence added to the sentences
dict, and say which in Scope 2. Add to AC2 a press inside a freeform, wrong
implementation "an internal press taking the external arc".

### P4-S1. Smell. The structural comparison's baseline "the group the page last built" has no stated update on a refresh, so a save followed by any edit re-measures every saved mark on the image

Plan lines 333-343, 397-404, rows 612 and 636, AC2 at 703.

Evidence: plan 397-404 has `refreshAnnotations` add a `REPORT` UIDREF to
each saved mark's group, while "the view's saved notes take the saved
`report`" directly, with no rebuild (plan 330-333: rebuilt "only on a put,
an undo or a redo"). The rebuild compares each group "from the group the
page last built for that mark's tracking UID" (334-335). If the refresh
does not move that baseline, the next put on the image, a sculpt of one
mark say, finds every saved mark's group differing by its new `REPORT`
item, so every saved mark is rebuilt with a fresh `nextNote` id and
re-measured. That is the outcome AC2 names as a wrong implementation, "a
rebuild that re-measures every mark on the image", reached through the
save then sculpt lifecycle, which no AC walks. Undo and redo need the same
statement, because the restored group is read from the tree, not built.

Fix: state the baseline as the group with the same tracking UID in the
record list the view was last derived from, and that it moves on every
put, batch put, `removeAnnotation`, `refreshAnnotations`, undo, redo and
folder reset. Add to AC2 a case that saves, then pushes one of two marks
on the image, and reads no new `/measure` request for the other.

### P4-S2. Smell. The rule describes one entry and one exit, so a cursor circle crossing the ring twice has no determined result

Plan lines 256-263.

Evidence: plan 262-263 replaces "the removed vertices" with "the arc
samples between the entry angle and the exit angle", singular. A concave
freehand or a spline control polygon with a narrow neck under a circle of
`min(clientWidth, clientHeight) / 24` px yields two entries and two
exits. The reference pairs them by angle through `findNext`, sorts and
merges selections (`SculptorTool.js:235-271`), skips a negative-area
result when there is more than one selection (`:137-143`), and writes only
the first selection before returning (`:147-149`). The plan states none of
this, so the four-crossing push has no hand value and the implementer will
choose.

Fix: either state the reference's pairing and first-selection rule for
more than one entry, with a four-crossing fixture, or refuse a push with
more than one entry and exit pair, leaving the ring unchanged and pushing
no entry, and say so in Scope 2 and the state row at 626.

### P4-N1. Nitpick. A zero-length arc divides by zero

Plan lines 267-270. When the entry and exit angles are equal, `aeAlt`
equals `a1` (`SculptorTool.js:224`), `count` is 0 and `(ae - a0) / count`
is `0 / 0`, so the single sample is NaN. The reference has the same
division at `:231`. State that `count = 0` yields the one sample at `a0`,
or a refusal, and add it to the refusal cases at 893.

### P4-N2. Nitpick. "The existing generation check after the await" does not exist

Plan lines 379-381. `awk 'NR>=5169 && NR<=5200 && /generation/'` on
`page.html` finds only `:5170`, the assignment. The first check is in the
read loop at `:5209`. Say the await is followed by a new `if (generation
!== currentGeneration) return false`, matching the function's boolean
return at `:5292`.

## Counts and verdict

Defects 2, smells 2, nits 2.

Pass 3: 11 of 11 closed. P3-D2 spawned P4-D1 and P4-D2, P3-D6 spawned
P4-S1, P3-S1 spawned P4-N2.

Lifecycle combination no earlier pass used: AC2's push through a horizontal
flip, which reverses client winding and pushes the contour outward
(P4-D1).

Verdict: not ready. Both defects sit in the sculptor's arc direction, the
one piece of new arithmetic the plan carries, and each gives a contour
moved the wrong way with a plausible area label, which is the quietly
wrong class. Everything else from pass 3 is closed and the remaining
findings are local to Scope 2, the fixture row and AC2, so one focused fix
round should suffice.
