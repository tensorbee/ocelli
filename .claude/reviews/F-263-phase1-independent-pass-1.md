# F-263 phase 1, independent review, pass 1

Reviewer: Claude (Fable 5.1), independent of the implementer (GLM) and the
coordinator. Read only. Base tree `7dbb77f5`, final tree `5e1fa94b`, the
seven handoff trees in between read as one delta. Authority: the plan
`.claude/plans/F-263-design.md` in full, which is byte-identical between the
base and final trees (`git diff --stat` prints nothing), so no write-set
amendment landed.

Every number below was recomputed in my own scratch directory from the plan's
transcriptions, never from the implementation: exact rationals for the spline
rings (Python `fractions`, the four bases typed from the plan's matrices), a
Dijkstra written from the quoted `LivewireScissors.js` 123 to 278 for the
livewire golds, and the circle fixture's 56 samples counted. Where a gold
below does not match, the test comment is wrong even when the assertion
passes, and the plan's fixture rule makes that a defect.

## What matches

- Spline areas, exact: Catmull-Rom 79671100/583443, B-spline
  118523200/1750329, Cardinal(1.0) 220300/1323, continuous 410/3, 610/9,
  500/3 by polynomial integration, deficits 66110/583443, 110210/1750329,
  200/1323, bulge 55/6, Cardinal(0.5) ring equals the Catmull-Rom ring,
  bulge vertex at t = 10/21 (43550/9261, -550/441), B-spline first vertex
  (5/3, 5/3). GLM's claim about P1-AC3 and P1-AC10 to AC12 is correct: the
  plan's fixture column says "asserting the ring area and its vertex count
  of 84" with the 21-chord rational as that area and the continuous value
  "shown by hand" beside it, so asserting the polygon rational plus the
  exact deficit is what the plan asks.
- Circle fixture: 56 samples, rows 44 to 55 as 2, 4, 4, 6, 6, 6, 6, 6, 6,
  4, 4, 2, mean 99, SD 5.8918830363717944, min 88, max 110, pixel circle
  32. Radius 3, area 28.274333882308138, perimeter 18.84955592153876, the
  anisotropic ELLIPSE (100,44) (100,56) (97,50) (103,50) major axis first.
- Height row span 2.0 mm on both pairs. ETDRS spoke endpoints at
  cos and sin of 45, 135, 225, 315 to the last digit. Flat-frame axis step
  0.8073892492435488, 41 points, length 20*sqrt(2) + 20. Snap answers
  (2,2) at delta 1 and (1,1) at delta 2, step-edge click snaps to (4,0).
  Step-edge ride (0,5) (0,4) (1,3) (2,2) (3,1) (4,0) (5,0). Browser golds
  1.5 mm, 7.0685834705770345 mm2, rx 3, ry 2.142857142857143, 2.8 mm,
  47.79367478913964, 35, 84 and 4 vertices, all from `synthetic.rs` and the
  plan. The LINEAR bounds -160 and 239, LINEAR_EXACT 240, the zero span.
- dcmjs codes and the NUM order, the probe `Point$1` shape, the Cobb deg
  unit with meaning "°", the TID 1501 bidirectional pair, all against the
  pinned 0.52.0 at `tools/oracle/node_modules/dcmjs`.
- `ocelli-geom` stays `no_std` with glam's libm backend, no manifest or
  lockfile change, no `unsafe`, no `as` cast anywhere in the delta, every
  subtraction and index guarded. The `acos` identity
  `atan2(sqrt(1 - z^2), z)` through `DVec2::powf(0.5)` and `to_angle` is
  sound: `dq` is clamped to [-1, 1] and `dp` is non-negative and capped at
  1 before the call, so `1 - z^2` is never negative in f64, z = 1 gives 0
  and z = -1 gives `atan2(0, -1)` = PI exactly, and the identity is well
  conditioned where `acos` is not. No fixture pins a direction term to the
  ulp, so the one-ulp `pow` versus `sqrt` difference cannot move a gold.
- Page: every new symbol is declared once (grep of 24 names), the renamed
  `sendPreviewJob` no longer shadows `sendPreview`, the new pointer paths
  sit after `onPointerDown`'s `signalDisplayed` and `remoteOwns` guards, the
  preview branch in `onPointerMove` sits after the `remoteLocalAction`
  gate, the preview is one `requestAnimationFrame` job with the latest
  pointer winning, and the cap, apron and pre-allocation live in the route.
  P1-AC14 is named unexecuted in GLM's self-review and claimed nowhere.
- `bin/ocelli.sh`: `marks-tools.mjs` registered once after `marks.mjs` in
  the `viewer-browser` arm, the description names it once.

## Defects, most severe first

### D1. The route's `gmax` is not the reference's frame maximum

`examples/folder-viewer/src/measure.rs` 1623 to 1660, `frame_gmax`. The
streaming pass pairs row r's column difference with `value - previous[at]`,
which is `g(x,r) - g(x,r-1)` (1646 to 1649). The reference's magnitude at
(x,y) is `hypot(g(x+1,y) - g(x,y), g(x,y) - g(x,y+1))` for x < W-1 and
y < H-1 (plan 170 to 176, `_getDeltaY` 137). The route therefore evaluates
`hypot(dx(x,r), dy(x,r-1))`, a quantity that is the reference's gradient at
no pixel, and the maximum over it is not the reference's `gmax`.

Evidence, recomputed. The step-edge fixture: reference `gmax` is sqrt(2) at
the x + y = 4 cells, which both test comments state, the route computes 1.0
(at those cells dx = 1 but `g(x,r) - g(x,r-1)` = 0, and the only cells with a
non-zero row difference have dx = 0). A 3 by 2 frame with rows (0,0,1) and
(1,0,0): reference 1, route sqrt(2). On the step edge the route's stored
gradient cost at the edge cells is `1 - sqrt(2)/1 = -0.414`, a negative
component the reference never produces, and the fixture does not see it
because the reply never carries `gmax` and the asserted path survives. The
doc comment "sees every magnitude the reference's arrays hold" is false.
`ocelli-geom`'s `delta_y` has the correct sign, so the crate and the route
disagree with each other about the same frame.

Correct content: hold the next row rather than the previous one, compute
`dy = g(x,r) - g(x,r+1)` when row r+1 is loaded, take the maximum over
x < W-1 and y < H-1 only (the copies at 179 and 182 to 184 add no new value),
and write `gmax` into the reply's `window` object so the fixtures pin
sqrt(2) on the step edge and 0 on the flat frame. A mutation of the pairing
must then go red.

### D2. Wrong hand-computed golds in the livewire fixture comments

`crates/ocelli-geom/tests/livewire.rs` 150, 151, 230, 302 to 314, and
`examples/folder-viewer/tests/measure.rs` 2225, 2259, 2260, 2283. The
diagonal step on a flat frame is written as `0.43 + 0.43 + 0.11 * 2/3 *
sqrt(1/2) = 0.9118544972870135`. The transcribed code at 245 to 248 scales
`dp` and `dq` by SQRT1_2 before the `acos`, and both are 0 on a flat frame,
so the direction term stays `TWO_THIRD_PI * PI = 2/3` and the diagonal step
is `0.43 + 0.43 + 0.11 * 2/3 = 0.9333333333333333`. Every derived number is
wrong with it: cost(2,2) is 1.8666666666666667 not 1.823708994574027, the
delta 1 score is 1.4933333333333334 not 1.4589671956592216, the initial
minimum is 2.24 not 2.1884507934888324, the delta 2 scores are
0.7466666666666667 and 1.5933333333333333 not 0.7294835978296108 and
1.5589671956592216. The step-edge totals are 2.5533333333333332 for the ride
and 4.2 for the straight route, not 2.467417989148054 and
4.103345237791561. At 2283 the axis step (4,0) to (5,0) is written as the
flat-frame 0.8073892492435488, but on that frame (5,0) copies (4,0)'s
gradient, whose cost is 0, and the direction term is 0.5, so the step is
0.485. The asserted outcomes (41 points, the snaps, the ride) hold under the
correct arithmetic, but the fixture rule requires the working to be right,
and the same misreading ("the direction term by it on a diagonal step")
produced `docs/lld/geometry.md` 224. Correct content: the numbers above,
and in the LLD "dp and dq are scaled by 1/sqrt(2) before the acos on a
diagonal step".

### D3. Four page sentences now say the opposite of the tree, and the pin enforces them

`examples/folder-viewer/src/page.html` 1161 to 1164: `tool-cobb`,
`tool-bidirectional`, `tool-arrow` and `tool-probe` still end "It is not
saved." while `SAVED_KINDS` includes all four and `markToGroup` writes them.
`examples/folder-viewer/tests/preview.rs` 332 to 335 pins those exact
sentences under the F-215 AC17 comment "the kinds it does not write keep not
saved", so the pin now guards a false statement. Plan phase 1 item 8 names
"their sentences and the save rows" in the page's write, the Compatibility
section says the pins "are updated by name in the same change", and SH-AC4
rejects an overstated or understated row. Correct content: the four
sentences end "Save marks writes it as TID 1500." (the Cobb one adding
"with its angle under the patient spacing gate") and the pin list follows.

### D4. The snap iterates in the wrong order, so ties snap elsewhere

`crates/ocelli-geom/src/livewire.rs` 504 to 509: `offset_y` outer,
`offset_x` inner, and the doc at 490 says "rows then columns". The plan's
phase 1 item 4 says "Iterate x outer, y inner, replace only on strict
less-than", and the reference's `findMinNearby` (51 to 78) loops `xTest`
outer, `yTest` inner. With strict less-than the first minimum in iteration
order wins, so on an exact score tie, which flat regions produce, Ocelli
snaps to a different cell than the transcription. Correct content: swap the
two loops and the doc sentence.

### D5. Shift click inserts the control point into the wrong segment

`page.html` 8812 to 8813: the new point is inserted after the control point
nearest the click (`after + 1`), not into the ring segment the click lies
on. A Shift click on the square's bottom edge at (38,30) is nearest
(40,30), index 1, so the point lands between (40,30) and (40,40), the ring
crosses itself and the route refuses the measurement. The browser case
clicks the exact midpoint (35,30), a tie that keeps index 0, so it cannot
see this. Correct content: the segment is the one whose 21 ring vertices
hold the nearest ring vertex, `Math.floor(onRing / 21)` for the non-linear
types and the nearest-edge index for Linear, and the insertion index is
that segment plus one.

### D6. The withheld bidirectional writes group-level Image Regions

`examples/folder-viewer/src/mark-documents.mjs` 315: when the patient gate
withholds the axes, the two polylines are written as CONTAINS SCOORD
(111030, Image Region) children of the group, two of them. P1-AC8's
rejected column names "a bidirectional written ... with a group-level Image
Region", the plan's S6 says "no group-level Image Region, which makes the
group a TID 1501 group", and TID 1410 row 5 permits one Image Region, not
two. `mark-documents.test.ts` 1406 pins the wrong shape. The plan does not
name the withheld form, so this needs a ruling. The content consistent with
S6 is TID 1501 row 10c, SCOORD $ImagePurpose (1-n), with a purpose concept
that is not Image Region, or else withholding the group and counting it
beside `noUid` with its own remark.

### D7. The prose gate fails on the final tree

`README.md` 413, 599, 617, 622 and four more lines of the same paragraph,
and `docs/lld/geometry.md` 215 and 229 carry semicolons in plain prose.
`scripts/prose_check.py` flags every semicolon outside a fence, a code span,
a link target or a table row (its `SEMICOLON` rule at 55, exemptions at 24),
and both files are in its include set, so `bin/ocelli.sh gate prose` and the
floor fail. Correct content: full stops.

### D8. P1-AC16 has no control

The plan's round 3 amendment adds P1-AC16, "close a livewire whose searched
route would bend around an edge, and assert the final segment is the
straight closing chord", with "permanent geom/browser controls rejecting a
searched closure". The route does not search a closing segment (true by
construction of the loop at `measure.rs` 1835 to 1905), but nothing asserts
it. The browser case checks only `points.length >= 2` and `anchorCount ===
2` while its header claims P1-AC16. Correct content: a path-mode request on
the step-edge fixture with anchors (0,5), (5,0) and (5,5), asserting the
reply's `points` end at the snapped last anchor with no cells after it and
equal the concatenation of the two searched segments, and the browser case
reading the drawn polygon's last point as the last anchor's cell.

### D9. P1-AC5's browser half is absent

The plan's evidence column for P1-AC5 is "Browser case reading the ring
extents, the spoke angles and the readout, plus the refusal cases". The
suite has the anisotropic refusal only. The page's `etdrsReadout` (the sign
flip, the central, outer superior and outside names, the nasal and temporal
refusal string) is exercised by nothing in the tree. The marks.test.ts unit
covers the library, not the page. This must stand as an open observation in
the acceptance record, never as green, and the fixture it needs is an
isotropic calibrated image in the browser suite.

## Smells

- S1. `measure.rs` 1862 maps every `livewire_costs` error to
  `LivewireRefusal::WindowCap`, so a non-finite grey (`Frame`) or an
  out-of-range start (`Degenerate`) is reported as "larger than the 128 MiB
  one search keeps". The cap was already checked at 1838, so no remaining
  error is the cap. Map `Frame` to `Preview(Attribute)` and `Degenerate` to
  `Preview(Degenerate)`.
- S2. `livewire.rs` 575 claims "the lower cell index on an equal cost", but
  `sift_up` and `sift_down` compare costs alone, so ties follow heap
  position. Either compare `(cost, cell)` or drop the claim, and say under
  D14 what Ocelli does where the reference's bucket queue is FIFO.
- S3. The `preview.rs` pin amendment weakens the guard. 306
  `measure_call.contains("body")` matches any substring "body" and is
  vacuous, and 320 checks `let body = pointsAttr(points);` page-wide rather
  than inside `postMeasure`. The citations (plan 861 to 864, 877, 1185) do
  prescribe the new call shape, so the amendment is allowed. Check
  `"\n    body\n"` inside the call slice and the `let body` inside the
  `function postMeasure` slice.
- S4. `mark-documents.mjs` 330: a circle whose reply has no `stats`
  (pending, refused, colour) returns no group, and `buildDocuments` then
  drops it from `saved`, `unsaved`, `noUid` and `withoutNumber` alike, the
  "kind silently dropped" P1-AC8 rejects. A length in the same state saves
  its POLYLINE and counts `withoutNumber`. Write the CIRCLE or ELLIPSE as
  the group's Image Region when no NUM survives and count `withoutNumber`.
- S5. `mark-documents.mjs` 87: any statistics unit outside mm, mm2, HU and
  the degree becomes (1, UCUM, "no units") without a word, so an MR or PET
  circle's Mean is written with a quietly wrong unit. dcmjs falls back the
  same way, but the floor rule does not make a mislabel acceptable. Name it
  in the status line or refuse the statistics NUMs with a count.
- S6. `docs/lld/public-api.md` 328 still says "The spokes are exact axis
  offsets." two paragraphs after the F-263 paragraph says they moved. Past
  tense with the F-263 pointer.
- S7. P1-AC4's "Also run the pinned LivewireScissors in node on this fixture
  and record the point-set difference" and P1-AC14's latency are recorded
  nowhere as observations. GLM's self-review names AC14 deferred and the
  node comparison not at all. Both go into the acceptance record as open.
- S8. `mark-documents.mjs` 56 and `.test.ts` 1079 cite "dcmjs 0.52.0 ...
  read from build/dcmjs.es.js this session" with lines 17247 to 17295,
  17503, 17516, 18158 and 22167, which are the root `node_modules` 0.52.2
  build. The plan's 0.52.0 lines are 17150 to 17199, 17380 to 17428, 18031
  to 18075 and 22070 to 22088. The codes agree, the citation does not.
- S9. The Cobb CodingSchemeVersion 1.4 rides the MeasurementUnitsCodeSequence
  (dcmjs 0.52.0 22070 to 22088), not the concept, so the mjs comment "no
  field in the content tree's Concept" names the wrong field. The gap is
  real, the `NUM` item has no unit version, `sr.ts` is outside the set, and
  P1-AC8 requires it. This needs a ruling: extend the write set to `sr.ts`
  and `tid1500.ts` for an optional unit version, or amend P1-AC8.
- S10. `page.html` 10521 to 10530: the Enter branch is written twice,
  identically. The second is dead.
- S11. `livewire.rs` 1086, `#[allow(clippy::too_many_arguments)]` carries
  no reason and no plan sentence. Either a `reason = "..."` naming D3's
  buffers as the arguments, or a `Relax` struct.
- S12. Write set. `serve.rs` is a necessary provider path (the `/measure`
  dispatch is the only way the new body grammar reaches `measure.rs`, and
  phase 1 item 9 already serialises on it), `index.ts` is covered by item 8
  and `preview.rs` by Compatibility, so all three are allowed in substance.
  But the authoritative set's rule says "amend and independently review
  this set before implementation", and the plan is unchanged. Add
  `serve.rs`, the `/measure` dispatch only, to the set with this pass as its
  review. `mark-documents.d.mts` is correctly untouched, no export changed.

## Nits

- N1. `measure.rs` `LivewireRefusal::sentence` returns "" for `Preview`, an
  arm that exists only to close the match. A `Display` on the wrapped error
  would remove the placeholder.
- N2. `docs/lld/geometry.md` 224 repeats the plan's loose wording that D2
  traces the wrong gold to. See D2 for the sentence.
- N3. `livewire.rs` `build_costs` computes and stores a gradient at frame
  last-row and last-column cells with the edge arms, values `gradient_cost`
  never reads because it recurses to the copy. Dead work that differs from
  the reference's copy, worth a comment or a skip.
- N4. `marks-tools.mjs` 332 and 351 create and remove a scratch directory
  nothing uses.
- N5. `use.html` gained only the two library paragraphs. The plan's "the
  measurement chapter gains the circle, height, spline and livewire
  entries ... the documents chapter gains the extended kinds, and the keys
  chapter states that the new buttons have no key" is not there. If the book
  has no viewer chapters of those names the plan sentence is moot and should
  say so.

## Rulings on GLM's open questions

1. P1-AC5 nasal and temporal. Correct that nothing serves Image Laterality
   (0020,0062): the only `Laterality` in the tree is the conformance table's
   (0020,0060). The plan requires naming the sides when the attribute is
   present, so a permanent refusal does not satisfy AC5 as written. The
   provider is a `preview.rs` or `serve.rs` header, outside the set, so the
   amendment rule applies: add the header to the set and the readout reads
   it, or amend AC5 to the refusal with the reason. Record open either way.
2. P1-AC8 Cobb version. S9. The plan requires more than the tree gives and a
   ruling is needed. The named gap is honest but must not close AC8 green.
3. P1-AC16. D8. The plan requires a control, the tree has none.
4. ETDRS browser placement and SIGMOID browser refusal. D9 for the
   placement. For SIGMOID the route fixture covers the refusal by name, the
   page's `knownFunction` can emit SIGMOID when a file's VOI LUT Function is
   SIGMOID, and the page shows the route's sentence through the generic
   error path, so the route test is the right control and the browser half
   is recorded as not driven.
5. Livewire re-measure after a grip edit. The plan says the completed path
   is measured like a freeform and saves its ring like one, and the page
   drops the anchors on edit so no later request re-searches. The tree gives
   what the plan asks. Nothing more is needed beyond saying so in the
   handoff.

## Verdict on the fixtures and arithmetic as a whole

The spline, circle, height, ETDRS and normalisation golds are right to the
last digit. The livewire fixtures assert true outcomes from false working
(D2), and they could not have caught D1 because the route's `gmax` is
invisible in the reply. D1 is the quietly wrong pixel this repository exists
to catch: a path that still looks right on a step edge while every gradient
cost in it is off the reference by the frame maximum.

9D/12S/5N
