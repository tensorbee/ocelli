# F-284 slice A2a, review pass 1

Commit `c234f496`, the eraser's per-kind near test `markNearGeometry` in
`packages/core/src/sculpt.ts`. Reviewed in the detached checkout
`ocelli-wt/f284-rev` against `.claude/plans/F-284-design.md` Scope 1, AC1, the
fixture row at plan line 951, the lead rulings, and cornerstone 5.8.2's
`AnnotationEraserTool.js` and each tool's `isPointNearTool` under
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools`.

## Defect

### D1. The ellipse rule is not the distance to the outline and is below the cornerstone floor

`packages/core/src/sculpt.ts:219-247` (`ellipseDistance`), asserted by
`packages/core/src/sculpt.test.ts:341`, described in `docs/lld/public-api.md:379`.

Scope 1 (plan lines 241-246 and 785-788) and the fixture row (line 951) ask for
"the analytic distance to the ellipse outline", which the fixture hand-computes.
The function measures the gap along the ray from the centre through the click.
That gap equals the distance only on the two axes and overestimates it
everywhere else, by a factor that grows with eccentricity.

Failure scenario, computed by brute-force minimisation over the outline, not
from the code. Ellipse with semi-axes 100 and 20, centred at the origin, axis
aligned, radius 10:

- Click (40, 14). True distance to the outline 4.31 px. Ray distance 10.19, so
  the function returns false. cornerstone 5.8.2's `EllipticalROITool.js:67-96`
  band, inside the (105, 25) ellipse and outside the (95, 15) ellipse, contains
  the click (0.145 + 0.314 = 0.459, and 0.177 + 0.871 = 1.048), so the
  reference erases it and Ocelli does not. That is a floor violation.
- Click (60, 10). True distance 5.93 px, ray distance 17.05. A click 6 px from
  the drawn ink is not erased.
- A random sample over five ellipses found 7675 of 100000 clicks the reference
  calls near and this rule calls far.

The test at `sculpt.test.ts:341` asserts `(126, 0)` on the 20 by 8 ellipse is
not near at radius 10. Its true distance to the outline is 7.56 px (the
nearest outline point is at cos t = 240/672), so the test encodes the
approximation, not the specification.

Fix. Compute the true point-to-ellipse distance in the axis frame already
built at lines 240-241 (the standard robust root find on the closest-point
equation, for example Eberly's bisection, converges in a fixed number of
steps), keep `min(a, b)` at the centre, and rewrite the off-axis fixtures from
the true distance with the case above as a named row. If the exact distance is
ruled too costly, the floor still requires at least the union with the
reference's plus and minus radius/2 band, and the plan's word "analytic" would
need a ruling.

### D2. The height mark tests an undrawn diagonal instead of its drawn bracket

`packages/core/src/sculpt.ts:288-289`, `docs/lld/public-api.md:379`.

Scope 1's governing sentence (plan line 219-221) is "every mark whose drawn
geometry comes within 10 client CSS pixels". The page draws a height as a
three-segment bracket, start to `(mid, a.y)`, up to `(mid, b.y)`, to the end
(`examples/folder-viewer/src/page.html:10466-10471`, and the draft at
`:10036-10041`). The near test takes the two points and tests the straight
segment between them, which is never drawn.

Failure scenario. Height from (0, 0) to (100, 100) in client px. The bracket
passes through (25, 0), which is on the ink, and its distance to the diagonal
is 25 / sqrt 2 = 17.7, so a click on the visible foot is not erased. The click
(20, 20) is 20 px from the nearest bracket leg and on no ink, and it is erased.
cornerstone 5.8.2 does the same (`HeightTool.js:52-74` tests the diagonal while
`drawHeight.js` draws the bracket), so the floor is met, but the plan's rule is
the drawn geometry and the reference's mismatch is the kind of departure the
floor ruling allows when measurably better.

Fix. Give `height` the bracket's four points, mapped by the page through
`imageToClient` from the image-space bracket so rotation is honoured, and test
them as an open chain. If the floor is read as requiring the diagonal too, test
the union and say so. Add a fixture with a click on a bracket leg far from the
diagonal and one on the diagonal far from the bracket.

## Smell

### S1. ETDRS tests the outer ring only, below the reference at the centre

`packages/core/src/sculpt.ts:301-315`.

cornerstone 5.8.2's `ETDRSGridTool.js:70-80` calls the grid near when the click
is within 10 canvas px of its centre. Ocelli tests only the 3 mm outer ring, so
at any zoom where 3 mm is wider than 20 client px a click on the grid's centre,
which the reference erases, is not erased. The 0.5 mm and 1.5 mm rings and the
spokes the page draws (`page.html:10368-10386`, every polyline of
`note.marks`) are drawn geometry that is never tested either. The plan names
the outer ring, so this is plan-conformant but under the floor. Fix: test the
union of the centre point and every drawn ring and spoke, or have the lead rule
the departure in the plan with a measured reason.

### S2. Text tests its anchor point only, below the reference's text box

`packages/core/src/sculpt.ts:276-285`.

The page draws a text mark from its anchor at the baseline start, extending
right by the string's width (`page.html:10517-10529`). A click on the end of a
label such as "Lesion margin" at 15 px is far more than 10 px from the anchor
and is not erased. cornerstone 5.8.2's `LabelTool.js:26-62` erases on the anchor
or anywhere inside the rendered text group's bounding box. Plan-conformant
("a point distance for probe and text marks") but under the floor. Fix: accept
the text's client bounding box from the page (it already holds the SVG node)
and test the anchor or the box, or record a ruling.

### S3. The fixtures do not distinguish pairs from a chain, an open angle from a closed one, or the ellipse's rotation direction

`packages/core/src/sculpt.test.ts:160-196` and `:296-358`.

Mutations that survived with all 16 tests green:

- `bidirectional`/`cobb` through `chainDistance(open)` instead of
  `pairDistance` (adds the undrawn segment from the first pair's end to the
  second pair's start), and `pairDistance` with a stride of 1 (same effect).
- `angle` through `chainDistance(closed)` (adds the undrawn segment between
  the two arm ends).
- The ellipse frame rotated the wrong way (`ex = dx cos - dy sin`,
  `ey = dx sin + dy cos`). Both fixture ellipses are axis aligned, where the
  two directions coincide, yet Scope 1 exists because F-283 adds non-quadrant
  rotation.

Each is a quietly wrong near band in the page. Fix: a click near the would-be
connector of a Cobb and a bidirectional, a click near the would-be closing
side of an angle, and an ellipse rotated by 30 degrees with a click whose
distance differs between the two rotation senses, each hand-computed.

### S4. The circle rule assumes the mark is a circle in client space

`packages/core/src/sculpt.ts:301-315`.

Scope 1 (plan lines 245-247) gives circle and ellipse the same rule, the
distance to the ellipse outline, because both draw an SVG ellipse. The slice
gives circle its own centre-and-rim rule. That holds only while the drawn
outline is a client-space circle. Before the `/measure` reply lands the page
draws an index-space circle with `rx = ry` (`page.html:10473-10481`), which
`imageToClient` turns into a client ellipse whenever `aspectX` differs from
`aspectY` (`page.html:9691-9692`), and after the reply it draws the reply's
`draw.rx` and `draw.ry`, which are a client circle only when the aspect is the
spacing ratio. On a 1:2 aspect image a 40 px circle drawn pre-reply is 40 by 80
client px, and a click on the outline's long axis is 40 px from the tested
circle. Fix: route the circle through the ellipse rule with the drawn axes, or
state the precondition in the doc comment and the LLD so slice A2b honours it.

## Nitpick

- N1. `packages/core/src/sculpt.ts:98-123`. The block comment describing the
  function sits on `export type MarkNearKind`, and `markNearGeometry` at `:256`
  has none, so the export's hover text is empty. Move it, and give the type a
  one-line comment.
- N2. `packages/core/src/sculpt.test.ts:202`, `:204`, `:262`. The comments call
  the y = 0 edge "bottom" and the y = 6 or 10 edge "top". Client px are y down,
  so they are the top and the bottom.
- N3. `packages/core/src/sculpt.ts:295-296`. The rect requires its four corners
  in cyclic order, since a TL, TR, BL, BR order would test both diagonals. The
  doc comment says "the four edges of its corners" and does not state the
  order. One sentence in the comment and the LLD.

## Verified clean

- Kind coverage. `DRAW` at `page.html:1130` lists contour, rect, ellipse, text,
  length, angle, cobb, bidirectional, arrow, probe, circle, height, spline,
  livewire, etdrs and dragprobe. Every one except dragprobe has a rule, and
  dragprobe keeps nothing on release (`page.html:1246`), so it is not a mark.
- Units. Every rule works in the caller's client CSS px and converts nothing,
  as plan lines 232-238 and 611-617 say. The radius is a caller value, and the
  plan's 10 matches `AnnotationEraserTool.js:38`.
- Rules at least the reference, where D1, D2, S1 and S2 do not apply. Probe
  `<=` against the reference's `<` (`ProbeTool.js:222`). Length, arrow shaft
  only, angle's two arms, bidirectional's two axes and Cobb's two segments
  match `LengthTool`, `ArrowAnnotateTool`, `AngleTool`, `BidirectionalTool` and
  `CobbAngleTool`, all `<=`. Rect's four edges match `RectangleROITool.js:86-104`
  and handle rotation, which the reference's axis-aligned box does not.
  Contour and livewire are closed like `LivewireContourTool.js:53-68` and the
  page's polygon (`shapeTag`, `page.html:10429`). Circle's plus and minus 10
  band contains the reference's plus and minus 5 (`CircleROITool.js:77-102`)
  in square aspect.
- Every expected distance recomputed by hand. Probe 5 and 13. Length foot
  (1.08, 1.44) at t = 0.18 and distance 2.4, the clamped end at sqrt 58 = 7.62.
  Height 5, arrow 8. Angle 2 to the second arm against sqrt 5 to the first.
  Bidirectional 4 against sqrt 68. Cobb 3 against 9. Rect 5, 4, 3, the closing
  edge 4 against 5 for the open chain, inside 3. The 30 degree rect corners
  (17.3205, 10), (12.3205, 18.6603), (-5, 8.6603), the outward normal
  (0.5, -0.8660) and the distance 8. Polygon closing edge 6 against sqrt 61 =
  7.81 open, and 6 and 10. Circle 8, 12, 7, 50 and 10. Ellipse on-axis cases
  5, 20, 5, the centre 10, and 5, 15, 3, 14 as ray values (the 14 is D1), and
  (134, 8) about 2.91 ray against 2.14 true, near either way.
- Boundary inclusivity. An equal distance is near for every kind, matching the
  plan's refusal style of `eraseNearest` and the reference's `<=` on segment
  tools. Fixtures sit on the boundary for text, height, circle and the ellipse
  centre.
- Mutations that went red: the shared `<=` made strict (6 failures), the probe
  `<=` (1), the circle `<=` (1), rect open (1), contour open (1), Cobb or
  bidirectional first pair only (1), ellipse centre `max` (1), `b = a` (1),
  ellipse frame ignored (1), `abs` dropped in the ellipse (1) and the circle
  (1), segment clamp at 1 removed (5) and at 0 removed (2). Length closed is an
  equivalent mutant. Every mutation was restored with `git checkout`.
- Refusals. Non-finite click or point, non-positive or infinite radius, an
  empty list, an unknown kind, a wrong count per kind and a zero circle or
  ellipse axis all return null, as the plan's signature at line 611 says.
- Export. `markNearGeometry` and `type MarkNearKind` in
  `packages/core/src/index.ts:239-240`, `index.test.ts:170` adds the runtime
  name to `PUBLISHED`, and the sorted surface assertion at `:335` passes. The
  LLD paragraph at `docs/lld/public-api.md:379` describes what the code does,
  so it inherits D1, D2 and S4 rather than diverging.
- Checks. `npx vitest run packages/core` 61 files, 1233 tests passed.
  `npx tsc --build` clean. `npx eslint packages/core/src` clean.
  `python3 scripts/prose_check.py` clean over 2018 files.

F-284 slice A2a, pass 1: 2 defects, 4 smells, 3 nitpicks.

Verdict: not clean. D1 and D2 must be fixed, and S1 to S4 resolved or ruled,
before the eraser's page slice consumes this function.
