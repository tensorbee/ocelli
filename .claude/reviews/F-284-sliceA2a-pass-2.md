# F-284 slice A2a, review pass 2

Fix round `5ac64e90` over `c234f496`, the eraser's per-kind near test
`markNearGeometry` in `packages/core/src/sculpt.ts`. Reviewed in the detached
checkout `ocelli-wt/f284-rev` against pass 1, the section "Lead rulings for the
eraser, slice A2a review pass 1" at `.claude/plans/F-284-design.md:1219`, the
page's drawing in `examples/folder-viewer/src/page.html`, and cornerstone
5.8.2's `ETDRSGridTool.js` and `LabelTool.js`.

## Pass 1 findings

- **D1 ray rule, closed.** The ray gap is gone. A random comparison over eight
  ellipses (axis aligned, rotated by 0.3, 30 degrees, 1.1, 2.5 and -0.9 rad,
  eccentricities from 59.9 by 59 to 200 by 5, both pair orders), 96000 clicks
  uniform over a square of side 3a about the centre, against an independent
  solver (world-frame parametric outline sampled at 4096 steps, every local
  minimum refined by 200 ternary steps, no use of the code's frame): worst
  disagreement 6.5e-12 px, zero near or far mismatches at radius 10. The review's
  two cases are now fixtures and match Newton on the parameter, 4.3137156 and
  5.9320748. A residual failure the random sample cannot hit is D1 below.
- **D2 height diagonal, closed.** `case "height"` takes four points as an open
  chain, which is the page's bracket at `page.html:10456-10461`, `a`, `(mid,
  a.y)`, `(mid, b.y)`, `b` with `mid = (a.x + b.x) / 2`. The diagonal-only mutant
  goes red. The last leg is untested, see S1.
- **S1 ETDRS, closed.** Centre point plus `chains`, near on any chain within the
  radius or within a fixed 10 px of the centre, the ruling. The chains match the
  draw: `placeEtdrs` (`page.html:9468-9479`) stores `etdrsMarks`'s polylines,
  three `closedCircle` rings of 32 steps with the first point repeated
  (`marks.ts:217-229`) and four two-point spokes, drawn as `polyline`s at
  `page.html:10368-10384`, so an open chain over each is exactly the ink. The
  centre rule `<= 10` contains the reference's `< proximity`
  (`ETDRSGridTool.js:70-80`) at the eraser's 10.
- **S2 text box, closed.** Anchor within the radius or inside the box, edges
  included, against `LabelTool.js:26-62`'s `< proximity` anchor and inclusive
  box. The page can supply the box: `placeText` (`page.html:10517-10529`) draws
  the text upright on screen through `uprightTransform`, so the node's
  `getBoundingClientRect()` is the drawn client box and its two corners are the
  input. Corners in either order are normalised by min and max.
- **S3 fixtures, closed.** Re-ran the three surviving pass 1 mutants:
  bidirectional and Cobb through an open chain, `pairDistance` stride 1, and the
  angle closed, each red. The wrong-way frame is red.
- **S4 circle, closed.** Circle and ellipse share `ellipseDistance` with four
  points. The page's pre-reply circle is an index-space `rx = ry` ellipse
  (`page.html:10462-10471`), and `imageToClient` (`page.html:9686-9697`) scales
  by aspect before it rotates, so the images of the two index axes stay
  perpendicular client axes and the function's frame (first pair's direction,
  second pair's length) is the drawn ellipse.
- **N1, closed.** The block comment is on `markNearGeometry`, the type has one
  line. **N2, closed.** Rect and contour comments say top and bottom for y down.
  **N3, closed.** Cyclic corner order is in the doc comment and the LLD.

## Defect

### D1. The bisection loses the closest point near the major axis inside the evolute, returning Infinity or a wrong distance

`packages/core/src/sculpt.ts:245-288`, the fixture at
`packages/core/src/sculpt.test.ts:628`.

The exact-axis case `q1 === 0` is solved directly, but a click a rounding
residue off the axis is not. Inside the evolute the root sits at
`t = -b^2 + b^2 q1 / x1`, and once `b^2 q1 / x1` is below the spacing of
doubles near `b^2` the bisection ends with `t + b^2` equal to 0 or one ulp, so
`x1 = b^2 q1 / (t + b^2)` at line 287 is Infinity or off by a large factor.
Against the axis limit `hypot(q0 - a cos t, b sin t)` at `cos t = q0 a / (a^2 -
b^2)`, which the distance tends to as `q1` goes to 0 since it is 1-Lipschitz in
the click:

- Semi-axes 20 and 8, axis aligned: `q1 = 1e-15` gives 4.50 to 5.33 against
  4.60 to 8.00 for `q0` in 0.1 to 15, `q1 = 1e-30` gives Infinity, and
  `q1 = 1e-13` is still off by up to 0.05. For 100 by 20, Infinity through
  `q1 = 1e-15`, 0.45 off at `1e-13`.
- The residue arises from the frame rotation alone. Integer endpoints, major
  `(0, 0)` to `(40, 30)`, minor `(14, 23)` to `(26, 7)`, centre `(20, 15)`, a
  25 by 10 ellipse on the 3-4-5 direction. The integer clicks `(8, 6)`,
  `(12, 9)`, `(16, 12)`, `(24, 18)`, `(28, 21)`, `(32, 24)` lie on the drawn
  major axis, 7.56 to 9.76 px from the outline, and the function returns
  Infinity for each, so none is erased at radius 10. `(4, 3)` returns 4.927
  against 4.8795.
- Simulating the page's `imageToClient` under 90, 180 and 270 degree view
  rotation, where `Math.cos(Math.PI / 2)` is 6.1e-17 and not 0, at scale 1.37,
  600 of 9918 clicks on the client major axis came out more than 1e-3 px wrong.
  One goes far to near: rotation 270, centre `(150, 150)`, offset -20, returns
  9.95 against 10.60 and is erased at radius 10.
- The committed fixture is one of these. `sculpt.test.ts:628` places the click
  `(15 cos 30, 15 sin 30)` on the 30 degree major axis and its comment
  hand-computes `sqrt(1036) / 7`, 4.5981. The function returns 4.9156, so
  `markNearGeometry(rotated, "ellipse", 15 * cosine, 15 * sine, 4.6)` is false.
  The assertions at radii 5 and 4 pass on the wrong value, so the fixture
  does not check the distance its comment derives.

In each case above the reference's band (inside `a + 5, b + 5` and outside
`a - 5, b - 5`) excludes the click, so this is under the plan's analytic
distance, not under the floor, except the far-to-near case, where Ocelli erases
what the true distance says it must not.

Fix. Take the axis branch whenever `q1` is small enough that the bisection
cannot resolve `t + b^2`, a threshold relative to `b` that the implementer
measures, since snapping moves the distance by at most the snapped `q1`. Or
recover `x1` without the division, from the outline equation once `x0` is
known. Tighten the rotated fixture to straddle 4.5981 (for example radii 4.6
and 4.59) and add the integer-endpoint ellipse with the click `(8, 6)`,
7.5593, as a named row.

## Smell

### S1. No fixture reaches the height's last leg or the text box's right and bottom edges

`packages/core/src/sculpt.test.ts:188-243` and `:122-160`.

Mutants that survived with all 21 tests green:

- Height without its last leg, `chainDistance(points.slice(0, 3))`. Every
  height click is nearer the first or middle leg, and the vertical case's last
  leg has zero length.
- Text `x <= maxX` made strict, and `y <= maxY` made strict. The edge fixtures
  are the corner `(2, -4)` and the top edge, both min edges.
- Text anchor `<= radius` made strict. No anchor click sits at the radius.

Each is a quietly wrong band the page would inherit. Fix: a click on the
bracket's last leg far from the mid column, a click on the right edge and one on
the bottom edge outside the anchor radius, and an anchor click at exactly the
radius outside the box.

## Nitpick

- N1. `packages/core/src/sculpt.test.ts:256-260`. The comment says `(0.8, 3.1)`
  is "3 from the first arm". The first arm is `(0, 0)` to `(4, 0)`, so it is
  3.1, and at 3 the radius 3 assertion beside it would be true and fail.
- N2. `packages/core/src/sculpt.ts:362` refuses a chain of fewer than two points,
  and the test at `sculpt.test.ts:490` asserts it, but neither the doc comment's refusal list
  nor `docs/lld/public-api.md:379` names it.
- N3. `docs/lld/public-api.md:379` and the doc comment describe the height as
  "start, mid column at the start's row, mid column at the end's row, end" in
  client px. The page builds that bracket in image space (`page.html:10459-10461`)
  and only its image maps to the ink, since under a 90 degree view rotation a
  bracket built from the mapped endpoints in client space runs along the other
  axis first. One clause saying the page maps the image-space bracket's four
  points keeps slice A2b from building it in client space.

## Verified clean

- Rulings. Ellipse is the closest-point distance in the rotated frame, circle
  takes the ellipse rule with its drawn semi-axes, height is the three bracket
  segments, ETDRS is any ring or spoke or 10 px from the centre, text is the
  anchor or the box. Each matches the ruling text at `F-284-design.md:1219-1239`.
- Bracket validity. The outside bracket `hi = sqrt 2 |q| a` gives
  `F(hi) <= (a^2 q0^2 + b^2 q1^2) / hi^2 <= 1/2 - 1 < 0`, and the inside bracket
  starts at the pole `-b^2`, so both bracket the root. The evolute branch at
  `cos t = q0 a / (a^2 - b^2)` meets the vertex branch continuously at
  `q0 = (a^2 - b^2) / a`. Swapping pairs and coordinates when `b > a` is a
  reflection and leaves the distance unchanged. Near circles (b = a (1 - 1e-6),
  random rotation and radius 2 to 32) agree with `|r - a|` to within `a - b`
  over 200000 clicks.
- Hand recomputation of every new expected value. Text: `hypot(90, 10)` 90.55,
  the anchor 8 and 20, the corner and top edge inclusive. Height: 0 and 5 off the
  first leg, 25 and 25.5 to the mid column, 5 off the middle leg and 50.25 to the
  others, `(25, 25)` 25 from both, the vertical case 5. Angle closing side
  `|2.4 - 12.4| / 5 = 2`, second arm `hypot(3.2, 0.1)` 3.20. Crossed
  bidirectional 4, 4 and the connector 16 / sqrt 41 = 2.50 at t = 21/41. Cobb
  `(5, 3)` on `6x + 10y = 60`, 3 from each. ETDRS `(0, 34)` 4 at the vertex
  (foot `(-2, 32)` off the edge), 24.77 to the spoke. `(31, 29)` sqrt 2 at foot
  `(30, 30)`, 30 / sqrt 2 to the ring at foot `(16, 14)`. `(0, 11)` 19 / sqrt 2 =
  13.44 at foot `(9.5, 20.5)` and 23.54 to the spoke. Ellipse `(126, 0)` at
  `cos t = 5/14`, `20 / sqrt 7` = 7.5593, rotated `(15, 0)` at `cos t = 25/28`,
  `sqrt(1036) / 7` = 4.5981 (the value the code misses, D1), rotated 26 at 6, the
  wrong frame's `(13, 22.5167)` at 15.8671. Newton on the parameter in Python
  reproduces every sampled value: drawn circle `(20, 30)` 16.692788, wide
  `(150, 12)` 14.534460, wide `(134, 8)` 2.142727, eccentric 4.3137156 and
  5.9320748.
- Mutations red, each restored with `git checkout`: frame rotated the wrong way
  (1), bisection capped at 20, 8 and 3 steps (1, 2, 4), bisection sides swapped
  (4), inside bracket at `-a^2` (2), no major and minor swap (1), evolute branch
  dropped (1), centre returning `a` (1), height without its first leg (1),
  without its middle leg (1), closed (1), diagonal only (1), ETDRS centre 9 (1),
  11 (1), strict (1), the eraser radius in place of 10 (1), first chain only (1),
  text `x >= minX` strict (1), `y >= minY` strict (1), anchor dropped (1),
  bidirectional and Cobb as an open chain (1), pair stride 1 (1), angle closed
  (1).
- Survivors judged equivalent or harmless. Evolute `>=` to `>` is equivalent,
  both branches give `a - q0` at the limit. ETDRS chains closed is equivalent on
  the page's input, the rings already repeat their first point and a closed
  two-point spoke repeats its segment. The outside bracket halved to `0.5 |q| a`
  survives, and over the 96000-click sample it moves distances by up to 1.41 px
  only far outside the outline, with zero decision changes at radius 10.
- LLD. `docs/lld/public-api.md:379` gives the text as anchor then two opposite
  corners, edges included, the height as four bracket points as an open chain,
  circle and ellipse as four points in either pair order with the major first per
  PS3.3 C.18.6.1.2, the closest point by bisection in the rotated frame, ETDRS as
  the centre point plus open-polyline `chains`, the fixed 10 px centre, and the
  refusals, which is the code apart from N2 and N3.
- Checks. `npx vitest run packages/core` 61 files, 1238 tests passed.
  `npx tsc --build` clean. `npx eslint packages/core/src` clean.
  `python3 scripts/prose_check.py` clean over 2019 files.

F-284 slice A2a, pass 2: 1 defect, 1 smell, 3 nitpicks.

Verdict: not clean. D1 must be fixed and S1 resolved before the eraser's page
slice consumes this function. Every pass 1 finding is closed.
