# F-263, Additional ROI tools and measurement document save/load in the showcase

**Status**: approved
**Epic ref**: E38.58
**Sprint**: S48
**Estimate**:6w for phase1 in S48. F-283 and F-284 carry5w and3w in S49,14w total across the approved split.

This is design round 3. It replaces round 2 in full and keeps the reviewer's
confirmed facts. The independent round 2 review found 9 defects, 12 smells and
13 nitpicks, and confirmed the world circle fixture (56 samples, the row
profile 2, 4, 4, 6, 6, 6, 6, 6, 6, 4, 4, 2 for rows 44 to 55, mean 99.0,
population SD 5.8918830363717944, area 28.274333882308138, the pixel circle's
32), the closed Catmull-Rom square (79671100/583443 = 136.55335654039897 at 21
chords, 84 vertices), the livewire weights, kernel, connectivity and VOI
clamp, every dcmjs code, open question 1, the ETDRS 1, 3 and 6 px radii, the
rotation angle 30.029401761514674, the modality values, the heights, the
69-name class table and the phase split. Written against `work/s48-design` at
`0f6e4558` (`git rev-parse HEAD`, run this session). Every factual sentence
about the tree was executed this session with the command named where it
carries weight. The cornerstone3D and dcmjs facts were read this session from
the pinned dist (`cat .../tools/dist/esm/version.js` prints 5.8.2, `cat
.../dcmjs/package.json` prints 0.52.0). `F-273-design.md` was never opened and
every grep in this session excluded it by name. The PS3.16 and PS3.3 pages
were fetched this session at the current edition, 2026d.

## Lead amendment after the phase 1 implementation review, 2026-11-20

Written by the coordinator after the independent review of the phase 1 tree
(.claude/reviews/F-263-phase1-independent-pass-1.md and pass-2.md). It
records the rulings the review asked for and the rows that stay open, so the
acceptance record can cite this plan rather than a brief.

- **The withheld bidirectional.** When the patient spacing gate withholds the
  axes, the bidirectional writes no group at all and is counted in
  `unsaved` by kind with a status remark naming the gate. No group-level
  Image Region is written, which S6 forbids, and no purpose code the plan
  does not name is invented. P1-AC9 and Scope item 7 read with this ruling
  where they said the bidirectional saves with its axes withheld. The
  operator may replace this ruling with a TID 1501 form at completion.
- **The phase 1 write set.** `examples/folder-viewer/src/serve.rs` joins the
  set for the `/measure` dispatch only, `packages/core/src/index.ts` for the
  re-exports item 8 already implies, and `examples/folder-viewer/tests/preview.rs`
  for the pins the Compatibility section says are updated by name. Slice 9's
  brief and the two review passes are the independent review of this
  amendment.
- **The Cobb CodingSchemeVersion 1.4.** It rides the Measurement Units Code
  Sequence, which `sr.ts` and `tid1500.ts` do not carry and which phase 1
  does not extend. P1-AC8 stays open, named in the code and the record.
- **Nasal and temporal.** Image Laterality (0020,0062) reaches no shown
  attribute and phase 1 adds no provider for it. The readout refuses by name
  and P1-AC5 stays open.
- **The ETDRS browser placement and the SIGMOID browser refusal.** The route
  serves one synthetic study and phase 1 adds no second, so the placement
  case has no isotropic fixture and D9 stays open with its missing providers
  named. The SIGMOID refusal is pinned by the route fixture and the browser
  half is recorded as not driven.
- **P1-AC14 and P1-AC4's node comparison.** P1-AC14 is deferred by the
  standing measurement deferral. The node comparison against the pinned
  LivewireScissors is recorded as an open observation until it is run, and
  until then the heap and queue divergence is named, not measured.
- **The spline control point chord.** N10 stands as written: Ctrl click
  deletes on Windows and Linux, Cmd click on macOS, and the unmapped Ctrl
  press keeps this page's pan everywhere. The browser suite sends the
  platform's chord.
- **Gold for the evaluated rings.** The fixture column's rational for a
  21-chord polygon is the discrete value (79671100/583443, 118523200/1750329,
  220300/1323) and the continuous value beside it (410/3, 610/9, 500/3) is
  shown for the reader, never asserted against the polygon.

## Lead amendment after design round 2

Each ruling names where it landed. The round 1 rulings S1 through S12 stand
where this section does not replace them.

- **D1, the livewire cost, quoted.** The plan quotes
  `LivewireScissors.js` 123 to 205 and 228 to 278 in full and transcribes each
  term: `_getDeltaY` is `data[i] - data[i + width]` (131 to 138), the negative
  of a forward difference, feeding the unit vector and so `dp` and `dq` (239
  to 240), the sign flip when `dp < 0` (241 to 244), the `dq` clamp to
  `-1..1` (249), the NaN fallback to 1 (251 to 254), the two-pixel Laplace
  border set to 1 (193 to 203), the last gradient column and row copied from
  neighbours (179 to 184), and `_getDeltaX`'s edge arm (126 to 128). The
  `gmax == 0` rule is a named improvement over the reference's NaN and is
  cited in AC4.
- **D2, the window rides the request.** The `/measure` livewire body carries
  the viewport's window centre, width and function. `toLowHighRange`
  (`windowLevel.js` 8 to 25) is transcribed, LINEAR and SAMPLED_SIGMOID take
  `c - 0.5 -+ (w - 1)/2` and LINEAR_EXACT takes `c -+ w/2`, citing C.11.2.1.2
  through HLD 18.2. AC15 rejects normalising with `c -+ w/2` under LINEAR.
- **D3, the buffers and the cap.** Every livewire buffer is named with its
  type and the heap bound, totalled per cell, and the cap recomputed from 128
  MiB. The corrected accounting is62 bytes per search cell plus the grey apron, with the complete formula in Approach. See Approach.
- **D4, the height divergence named.** On an axial image the reference
  returns 0 for a vertical height (`HeightTool.js` 329 to 335, the `dx == 0`
  arm answering `abs(dz)` with `dz == 0`), and the same on coronal via
  `dy == 0`. Ocelli answers the row span. It is in AC2's rejected column and
  the divergence list.
- **D5, the other spline types.** Linear, closed BSpline and Cardinal each
  get an AC row on the square, with the areas recomputed exactly this
  session. Linear is exempt from 21 chords because the reference fixes its
  resolution at 0 (`LinearSpline.js`). BSpline refuses add and delete
  (`SplineROITool.js` 75 to 80). The add and delete gestures are Shift click
  and Ctrl click, Cmd click on macOS. See AC10 to AC13.
- **D6, the undo record is the tree.** The undo record round-trips every page
  kind with nothing lost, by locally coded content items inside the SR
  content tree. TID 1410 is Extensible and PS3.16 Section 8 permits a private
  coding scheme whose designator begins with 99, both cited. When (0020,0052)
  is absent the record's frame of reference is the page's own `noteKey`.
  There is no second store and no full-note sidecar.
- **D7, the probe's NUM corrected.** dcmjs 0.52.0's Probe writer is
  `Point$1` (18031 to 18075, wired at 24212): a NUM (111010, DCM, "Center")
  value 0, unit "1" UCUM "no units", with the INFERRED FROM POINT child. The
  round 2 claim that dcmjs writes no NUM was false. OQ2 is answered by
  matching the reference shape. The reader is 24148 to 24175.
- **D8, the multi-source link bounds.** The multi-source `/link` source-line
  limit and the new `LINK_BODY_CAP` expression are declared against
  `serve.rs` 3686 and 3701, `serve.rs` is unconditional in the write set, and
  the overlay grid's reply names each result's source image.
- **D9, F-279 writes measure.rs.** `F-279-design.md` 689 and 775 put
  `region_extent` in `measure.rs`, so F-279 joins the writers F-263
  serialises behind. It was absent from the round 2 list.
- **S1, the queue and the snap.** The reference's Dijkstra runs over a bucket
  queue with priorities rounded to 1/256 (`_getPointCost`, lines 17 to 19,
  `BucketQueue.js` `numBits` 8, 256 buckets) against Ocelli's exact f64,
  claimed as a MEASURED divergence under decision D14. The reference's
  findMinNearby click formula is matched, but lazy-reference versus fully settled f64 snap results are a measured divergence. The click is _mouseDownCallback, not move preview. The same
  window, same 0.8 and 0.2 weights, same tie rule.
- **S2, gmax and the edges.** `gmax` is the frame's maximum
  (`_computeGradient`, line 176). The kernel and the differences read real
  frame pixels across the window edge. The border rules apply only at the
  frame edge, so the window's grey buffer carries a two-pixel apron.
- **S3, the rotation is absolute.** The rotation after a drag is the rotation
  at drag start plus the swept canvas angle. The sign and the expected
  `vp.rotation` are stated in AC1 of phase 2, the fit extents at 30 and 210
  degrees are hand computed for the synthetic's 91 by 96 picture, and
  `page.html` 4096 to 4102 stays quadrant-only.
- **S4, the key branch position.** The undo key branch sits after the modal
  guard and the `typingTarget` guard (`page.html` 6851, 6852) and before the
  modifier guard (6853), and does nothing while a modal, a draft or a note
  input is open.
- **S5, the saved NUMs.** AC8 asserts hand-written values and units for every
  NUM. The circle's NUM set is Perimeter, Area, Radius, Maximum, Minimum,
  Mean and Standard Deviation in dcmjs's order (17868 to 17896), and the
  CIRCLE SCOORD goes as the INFERRED FROM child of the first NUM only
  (17908). AC9 is corrected: the modality statistics are not gated on the
  calibration, only the geometry numbers are.
- **S6, the bidirectional group's template.** The bidirectional group with no
  Image Region is a TID 1501 group, named against `writeTid1500Groups`' one
  TID 1410 group per root (`tid1500.ts` 662 to 665). The tree's reader reads
  both (1119 to 1123).
- **S7, the F-202 merge points.** No phase touches none of F-202's regions.
  The merge points for whichever story lands second are `onKey` (6824, the
  routing table F-202's plan lists at its 1348), `renderInk` (5948) and
  `pointReadout` (5479). The round 2 sentence "touch none of F-202's regions"
  is withdrawn.
- **S8, slab thickness.** OQ6 closes per the round 1 S4 ruling: the gap is
  named because the page's CPU preview has no slab blending to drive the
  reference's controls.
- **S9, previews and latency.** The livewire and spline preview rules are
  stated and AC14 measures the livewire preview latency at the cell cap. The
  reference reuses one search between moves (one `scissors` instance, search
  started once per anchor at 479 and extended by each `findPathToPoint` at
  194). Ocelli's requests are stateless, so the search restarts per batched
  move and that difference is named.
- **S10, the lens.** The sampling rule, the relation to F-246's interpolation
  control, the factor relative to the viewport zoom, and a hand-computed
  fixture are in phase 2's scope and AC2.
- **S11, the copy bound.** `putAnnotation`'s deep copy is bounded at the ring
  cap rather than measured, at about 3.4 MB for 50 snapshots of a
  4000-point freeform. See Ownership.
- **N1.** AC1's discriminator list drops the mean, which the wrong
  implementation does not move.
- **N2.** The guards are 6851 to 6853, in that order.
- **N3.** The ETDRS spokes run from the central 0.5 mm circle to the 3 mm
  circle, and the page flips the row-down sign before calling `etdrsRegion`,
  because `etdrsRegion` answers superior for a positive `dyMm` while image
  rows grow downward.
- **N4.** The Laplace term is renamed the Laplace kernel threshold flag: the
  value is 0 when the 5 by 5 kernel exceeds 0.33, else 1 (198).
- **N5.** The livewire closes on a double click or a click within 10 canvas
  pixels of the first anchor (162 to 188, `CLICK_CLOSE_CURVE_SQR_DIST` = 100
  at 18). Enter is the named addition.
- **N6.** The slice intersection's `rotatable`, `showIntermediateLines` and
  `showBoundaryLines` are named not built, with the reference's defaults at
  25 to 31.
- **N7.** `LabelmapBaseTool` is a base class and moves to the base class row
  of the disposition table.
- **N8.** F-280's plan now exists and is cited: it puts F-263 before it
  (`F-280-design.md` 20, 22 and 327) and `tests/preview.rs` in its own write
  set (D4, its line 30).
- **N9.** Circle, spline and livewire do not join F-248's `/histogram`
  route. They share the factored sample walk only. The histogram's shape rule
  sits at `F-248-design.md` 393 to 395 and its walk at 408, not at 420 to
  421, which are the multiframe paragraph.
- **N10.** The spline delete gesture is Ctrl click on Windows and Linux and
  Cmd click on macOS, because macOS Ctrl click opens the context menu.
- **N11.** P3-AC3's steps draw the rectangle before erasing it.
- **N12.** A livewire path past `FREEFORM_POINT_CAP` is refused with the
  outline sentence and the draft is not completed.
- **N13.** The history cap of 50 is ruled, not conditional on an answer.

## Estimate and split

The row's 6w is unrealistic against this repository's own history: F-211 6w,
F-215 4w, F-209 4w, F-204 2w, F-077 and F-076 5w each. The honest figure,
stated per phase against that comparison:

| Phase | Weeks | Basis |
|-------|-------|-------|
| 1, measurement shapes and saved kinds | 6w | Four new measure shapes with hand-computed fixtures, the livewire cost and search at a new cap, the ETDRS and drag probe controls and five saved kinds with round-trip tests. F-077 at 5w delivered the livewire library alone, and F-211 at6w delivered angle,Cobb,bidirectional,arrow,probe,region stats,handles and the measurement list. |
| 2, view manipulation | 5w | Rotation with the fit, the one-to-one mode and the quadrant interactions, the placed lens, and the multi-source link route. F-209 at 4w delivered derived geometry, F-204 at 2w one interaction mode. |
| 3, eraser, sculptor and undo | 3w | The per-kind near test, the push sculptor and the store migration. The sculptor and the store exist, and F-215's save and load are built. |
| Total | 14w | |

Each phase below is written to stand as its own story: self-contained scope,
acceptance rows, write set, dependencies and verification, so the operator
can split F-263 into three rows. The three options and the recommendation sit
under Open questions.

## Operator decision, 2026-11-14

The operator chose split option(a): F-263 retains phase1 in S48, phase2 and phase3 become separate S49 stories, and F-264 depends on the phase3 undo delivery. S49 grows from31 to39 engineer-weeks before any separately scheduled follow-ups. Phase2/3 acceptance is not required to call the reduced F-263 complete, and each future story requires its own plan and independent review.

## Lead amendment after design round 3

The coordinator applies the recovered round-4 rulings and approved split.
Phase1 corrects snapping attribution, straight closing, the grey-apron cap,
SIGMOID refusal and independent point-set comparison. Phase2/3 corrections
remain scheduled in their new F-IDs, not a claim of S48 implementation.
Plain angle save stays refused until a citable code exists. New controls
have no data-key. ETDRS temporal is+x for L and-x for R under the face-on
fundus convention, cited in the test. The in-memory undo coding is selected
only with the builder and provenance distinction above.

## Normative source, transcribed

### HLD Appendix B, the parity surface (`docs/hld/B-parity-surface.md`)

```text
| Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
```

> Measured from cornerstone3D v5.8.9 source.

Deviation D-11 pins the reference to 5.8.2. The floor rule from CLAUDE.md:
every tool does at least what 5.8.2's tool does, departures only where
measurably better and named.

### HLD section 18.2, the three VOI functions (`docs/hld/15-lut-chain.md`)

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

So the usable input range under LINEAR is `c - 0.5 - (w - 1)/2` to
`c - 0.5 + (w - 1)/2`, and under LINEAR_EXACT `c - w/2` to `c + w/2`. The
livewire normalisation uses these bounds through the reference's own
conversion, transcribed below.

### HLD sections 3, 4, 23, 26 and 34 (`docs/hld/`)

Section 3: the shell owns DOM and pointer events, the SVG annotation layer,
tool interaction state, framework bindings and DICOMweb fetch. The core is
Rust in workers. Section 4: small, infrequent, one call per user intent,
never one call per pointer move, pointer streams batched into one packed
command buffer per animation frame. Section 23: no allocation in the render
loop, pre-size at viewport creation, one `queue.submit()` per frame, prefer a
uniform update to a texture update, measure with the benchmark harness before
optimising. Section 34: the in-memory annotation type is a DICOM SR content
item tree, the drawing layer renders from it and does not own it, concepts
coded with SNOMED CT and UCUM, provenance on every annotation. Decisions D13
and D14: the annotation type is the SR tree, and divergence is claimed as
MEASURED, never bit-exact.

### The showcase page, this tree (`examples/folder-viewer/src/page.html`)

`DRAW` is the ten tools at 997, `NAV` the five at 1016, `TOOLS` their
concatenation at 1017. `MEASURE_SHAPE` maps the measured kinds to
`X-Ocelli-Shape` tokens at 1002 to 1010 and `OUTLINE_CAP` is 4000 at 1014.
`grep -c 'data-key' page.html` prints 34, the digits 1 to 9 bind through
`chooseRow` (the function at 4799, the key arm at 6877), `0` is Fit at 6878
to 6880, `\` one-to-one at 6881 to 6883, `[` and `]` at 6884 to 6888. The
keys `,` `.` `/` `;` `'` and backtick bind nothing. `onKey` is at 6824 and
its three guards are the modal guard 6851, `typingTarget` 6852 and the
modifier guard 6853, and Delete and Backspace delete the selection at
6864 to 6867. `clientToImage` is at 5447 and `imageToClient` at 5465, both
carrying the rotation sign `rad = -vp.rotation * Math.PI / 180`. The
magnifier is fixed at `side = 160` and power `2 * ratio` at 5662 to 5674 with
`imageSmoothingEnabled = false` at 5669, and its sentence at 1088 says it
copies the drawn pixels. The corner letters hide while the picture is turned
or flipped at 1089. The marks panel holds Save marks at 904 and Load marks
at 905, the swatches at 908, the size row at 909 to 914, Remove at 919 and
Edit text at 920. A note is `{ type, points, color, tracking, report, id }`
plus `text` and `size` for text. The stale reply drop is the revision rule at
5871 to 5873. `setTool` at 2476 cancels the draft, `syncToolButtons` at 2491
walks `TOOLS`. `vp.rotation` is created 0 at 1434 and stepped by 90 at 1735.
The quadrant-only code: `oneToOneExtents`' `turned` at 4055 to 4059, the
one-to-one buffer's resample at 4096 to 4102, the stage swap and transform at
4253 to 4259, the magnifier's branches at 5693 to 5699, and the one-to-one
ink transform at 4302. The only undo match is the comment at 4092.
`renderInk` is at 5948 and `pointReadout` at 5479, the two painters F-202's
plan gates on the remote field. `grep -c "requestAdapter" page.html` prints
0. There is no ETDRS, circle, height, spline, livewire, drag probe, eraser,
sculptor, overlay grid, slice intersection or advanced magnify control.

### The measurement route, this tree (`examples/folder-viewer/src/measure.rs`)

`MeasureShape` at 44 to 59 holds Length, Angle, Cobb, Bidirectional,
Rectangle, Ellipse and Freeform, with `from_token` at 64 and `accepts` at 93.
The caps are `REGION_SAMPLE_CAP = 4096 * 4096` at 35, `FREEFORM_WORK_CAP =
1 << 28` at 38 and `FREEFORM_POINT_CAP = 4000` at 40, and the doc comment at
32 to 34 records that one request keeps at most 128 MiB of monochrome or 384
MiB of three-channel colour f64 samples. `region_of` is at 543,
`region_samples` at 591 and `checked_region` at 627.
`roi_statistics` in `crates/ocelli-geom/src/stats.rs` at 126 computes the
population standard deviation, `acc / f64::from(count)` with no Bessel
correction. `crates/ocelli-geom/src/measure.rs` has `height` at 338 (the
absolute difference of the caller `z`), `circle` at 499 (radius and
`PI * r^2`), `polygon_area` at 520 and `spline_point` at 571.
`crates/ocelli-geom/src/region.rs` has `RegionShape` at 17 to 39 and
`region_contains` at 66, which keeps a sample whose centre is inside or on
the boundary. `crates/ocelli-geom/src/livewire.rs` has `livewire_path` at
333, its 4-connected relaxation at 150 and 185 to 211, and the search's
`parent` vector typed `Vec<Option<usize>>` at 258.

### The library tool modules, this tree (`packages/core/src/`)

`sculpt.ts` has `sculptVertex` at 17, `eraseNearest` at 62 (the nearest mark
point within a radius, equal distance keeps the earlier mark) and `mipIndex`
at 102. `intersection.ts` has `sliceIntersection` at 93,
`segmentationIntersection` at 108 and `overlayGrid` at 138. `magnify.ts` has
`magnifyCircle` at 13, whose advanced arm refuses a scale that is not finite
and greater than 1. `orientation.ts` has `ROTATION_TOOLS` at 17 and
`rotationDrag` at 26, `radians + (lastX - originX) / 256`. `marks.ts` has
`etdrsRegion` at 147 (quadrants by `abs(dy) >= abs(dx)` at 167 to 173),
`etdrsMarks` and the radii `CENTRAL_RADIUS_MM = 0.5`, `INNER_RADIUS_MM =
1.5`, `OUTER_RADIUS_MM = 3` at 41 to 43. `annotation-state.ts` has
`AnnotationRecord` at 12 to 16, `AnnotationState` at 19 to 21 (records,
undo, redo), `createAnnotationState` at 49, `putAnnotation` at 58 whose
signature is `(state, id, frameOfReference, tree)` and which refuses a blank
id or a blank frame of reference at 63 to 65, `undoAnnotation` at 116 and
`redoAnnotation` at 147, each restoring a full copied record list. The undo
and redo pair is exported from `index.ts` 246 to 250.

### The document writers, this tree (`examples/folder-viewer/src/mark-documents.mjs`)

`TRACKING_PREFIX` at 22, `SAVED_KINDS` at 25 is exactly contour, rect,
ellipse, length and text. `IMAGE_REGION`, `SOURCE`, `LENGTH` and `COMMENT`
at 38 to 41, `LENGTH` being `{ SCT, 410668003, Length }`. `PATIENT_MM` at 48
is the set pixel-spacing and imager-spacing. `lengthNumber` at 110 to 117
writes the NUM only when the reply's calibration source is in that set and
the unit is mm. `markToGroup` at 122 writes one TID 1410 group per mark, one
SCOORD Image Region with a SELECTED FROM image item, the length NUM and a
Comment TEXT for text. `graphicOf` at 64 writes the per-kind graphic.
`markOf` at 165 reverses on load, keyed by the kind suffix at 210.
`groupToMark` requires a region SCOORD today. F-215's AS_BUILT entry
(`docs/sprints/AS_BUILT.md` 6074) records: "Saving angle, Cobb,
bidirectional, arrow and probe marks is a later story, and F-258 and F-263
build on these writers."

### The document readers and writers, this tree (`packages/core/src/tid1500.ts`)

`encode` at 532 writes any ContentItem's children at 571 to 573, so a NUM
with an INFERRED FROM SCOORD child round-trips. `decode` at 949 recurses
over `ContentSequence` at 962 to 969 and decodes NUM items at 979 to 991.
`writeTid1500Groups` at 666, documented at 662 to 665: one Comprehensive 3D
SR whose TID 1500 row 6 container holds one TID 1410 group per root, each
root a `(125007, DCM)` container. `readTid1500Groups` at 1123, documented at
1119 to 1122: every TID 1410 or TID 1501 group. `sr.ts` 19 has
`INFERRED_FROM` in `Relationship` and 26 limits `GraphicType` to POINT,
POLYLINE, CIRCLE and ELLIPSE.

### The link route, this tree

`examples/folder-viewer/src/link.rs` imports `closest_coplanar`,
`reference_segment` and `same_frame_of_reference` at 29. Its constants are
`FLOAT_FIELD_CHARS = 24`, `COUNT_FIELD_CHARS = 10`, `TOKEN_FLOATS = 11`,
`TOKEN_COUNTS = 2` at 36 to 45, so `TOKEN_MAX_CHARS = 296` at 46 to 48,
`MAX_SIDE = 3` and `CELLS = 9` at 51 to 52, `SOURCE_WORD` and `TARGET_WORD`
at 54 to 55. `reference_segment` in `crates/ocelli-viewport/src/link.rs` at
113 refuses a parallel pair at 117 to 119 and returns the source image's cut
on the target plane as two index points. `preview.rs` 133 has
`FRAME_LIST_CAP = 65536` and 137 `UID_MAX_CHARS = 64`. `serve.rs` dispatches
`POST /value` at 547, `POST /measure` at 552 and `POST /link` at 557,
`BODY_CAP` is 1 GiB at 39, `LINK_IMAGE_MAX` is `1 + 64 + 1 + 296 = 362` at
3685, `LINK_SOURCE_LINE_MAX` is `6 + 1 + 64 + 1 + 296 + 1 = 369` at 3686,
and `LINK_BODY_CAP` at 3701 is `LINK_SOURCE_LINE_MAX + LINK_TARGETS *
LINK_TARGET_LINE_MAX` with `LINK_TARGETS = CELLS - 1 = 8` at 3699.

### The reference, cornerstone3D 5.8.2 (pinned dist, read this session)

Each item names the file under
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/`.

#### `utilities/livewire/LivewireScissors.js`, quoted in full

The queue's priority rounding, 17 to 19:

```js
        this._getPointCost = (pointIndex) => {
            return Math.round(this.searchGranularity * this.costs[pointIndex]);
        };
```

`searchGranularity` is `1 << 8 = 256` (26 to 27), so priorities are costs
rounded to 1/256, and `BucketQueue.js` 3 builds `1 << numBits = 256` buckets.

Lines 123 to 205:

```js
_getDeltaX(x, y) {
const { grayscalePixelData: data, width } = this;
let index = this._getPointIndex(y, x);
if (x + 1 === width) {
index--;
}
return data[index + 1] - data[index];
}
_getDeltaY(x, y) {
const { grayscalePixelData: data, width, height } = this;
let index = this._getPointIndex(y, x);
if (y + 1 === height) {
index -= width;
}
return data[index] - data[index + width];
}
_getGradientMagnitude(x, y) {
const dx = this._getDeltaX(x, y);
const dy = this._getDeltaY(x, y);
return Math.sqrt(dx * dx + dy * dy);
}
_getLaplace(x, y) {
const { grayscalePixelData: data, _getPointIndex: index } = this;
const p02 = data[index(y - 2, x)];
const p11 = data[index(y - 1, x - 1)];
const p12 = data[index(y - 1, x)];
const p13 = data[index(y - 1, x + 1)];
const p20 = data[index(y, x - 2)];
const p21 = data[index(y, x - 1)];
const p22 = data[index(y, x)];
const p23 = data[index(y, x + 1)];
const p24 = data[index(y, x + 2)];
const p31 = data[index(y + 1, x - 1)];
const p32 = data[index(y + 1, x)];
const p33 = data[index(y + 1, x + 1)];
const p42 = data[index(y + 2, x)];
let lap = p02;
lap += p11 + 2 * p12 + p13;
lap += p20 + 2 * p21 - 16 * p22 + 2 * p23 + p24;
lap += p31 + 2 * p32 + p33;
lap += p42;
return lap;
}
_computeGradient() {
const { width, height } = this;
const gradient = new Float32Array(width * height);
let pixelIndex = 0;
let max = 0;
let x = 0;
let y = 0;
for (y = 0; y < height - 1; y++) {
for (x = 0; x < width - 1; x++) {
gradient[pixelIndex] = this._getGradientMagnitude(x, y);
max = Math.max(gradient[pixelIndex], max);
pixelIndex++;
}
gradient[pixelIndex] = gradient[pixelIndex - 1];
pixelIndex++;
}
for (let len = gradient.length; pixelIndex < len; pixelIndex++) {
gradient[pixelIndex] = gradient[pixelIndex - width];
}
for (let i = 0, len = gradient.length; i < len; i++) {
gradient[i] = 1 - gradient[i] / max;
}
return gradient;
}
_computeLaplace() {
const { width, height, _getPointIndex: index } = this;
const laplace = new Float32Array(width * height);
laplace.fill(1, 0, index(2, 0));
for (let y = 2; y < height - 2; y++) {
laplace[index(y, 0)] = 1;
laplace[index(y, 1)] = 1;
for (let x = 2; x < width - 2; x++) {
laplace[index(y, x)] = this._getLaplace(x, y) > 0.33 ? 0 : 1;
}
laplace[index(y, width - 2)] = 1;
laplace[index(y, width - 1)] = 1;
}
laplace.fill(1, index(height - 2, 0));
return laplace;
}
```

Terms. `_getDeltaX` is `data[index + 1] - data[index]`, a backward difference
at the right edge through the arm at 126 to 128. `_getDeltaY` is
`data[index] - data[index + width]` (137), the negative of a forward
difference, and at the bottom edge `index -= width` makes it the row above
minus the row below. `_getGradientMagnitude` is their root sum of squares.
The gradient's last column of each row copies the previous pixel (179) and
the last row copies the pixel one width above (182 to 184). `max` is the
maximum over the whole frame (176), and the stored value is `1 - g/gmax`
(186). `_getLaplace` is the 5 by 5 kernel `p02 + p11 + 2 p12 + p13 + p20 +
2 p21 - 16 p22 + 2 p23 + p24 + p31 + 2 p32 + p33 + p42`. The kernel
threshold flag at 198 is 0 when the kernel exceeds 0.33, else 1. The border
two pixels deep is set to 1 (193, 195 to 196, 200 to 201, 203).

Lines 228 to 278:

```js
_getGradientUnitVector(px, py) {
const { gradXNew, gradYNew, _getPointIndex: index } = this;
const pointGradX = gradXNew[index(py, px)];
const pointGradY = gradYNew[index(py, px)];
let gradVecLen = Math.sqrt(pointGradX * pointGradX + pointGradY * pointGradY);
gradVecLen = Math.max(gradVecLen, 1e-100);
return [pointGradX / gradVecLen, pointGradY / gradVecLen];
}
_getGradientDirection(px, py, qx, qy) {
const dgpUnitVec = this._getGradientUnitVector(px, py);
const gdqUnitVec = this._getGradientUnitVector(qx, qy);
let dp = dgpUnitVec[1] * (qx - px) - dgpUnitVec[0] * (qy - py);
let dq = gdqUnitVec[1] * (qx - px) - gdqUnitVec[0] * (qy - py);
if (dp < 0) {
dp = -dp;
dq = -dq;
}
if (px !== qx && py !== qy) {
dp *= Math.SQRT1_2;
dq *= Math.SQRT1_2;
}
dq = Math.min(Math.max(dq, -1), 1);
const direction = TWO_THIRD_PI * (Math.acos(Math.min(dp, 1)) + Math.acos(dq));
if (isNaN(direction) || !isFinite(direction)) {
console.warn('Found non-direction:', px, py, qx, qy, dp, dq, direction);
return 1;
}
return direction;
}
getCost(pointA, pointB) {
return this._getWeightedDistance(pointA, pointB);
}
_getWeightedDistance(pointA, pointB) {
const { _getPointIndex: index, width, height } = this;
const [aX, aY] = pointA;
const [bX, bY] = pointB;
if (bX < 0 || bX >= width || bY < 0 || bY >= height) {
return 1;
}
if (aX < 0 || aY < 0 || aX >= width || aY >= height) {
return 0;
}
const bIndex = index(bY, bX);
let gradient = this.gradMagnitude[bIndex];
if (aX === bX || aY === bY) {
gradient *= Math.SQRT1_2;
}
const laplace = this.laplace[bIndex];
const direction = this._getGradientDirection(aX, aY, bX, bY);
return 0.43 * gradient + 0.43 * laplace + 0.11 * direction;
}
```

Terms. `dp` and `dq` at 239 to 240 are the unit gradient at each endpoint
crossed with the step. The sign flip when `dp < 0` at 241 to 244 flips both.
The `dq` clamp to `-1..1` at 249. `TWO_THIRD_PI = 2 / (3 * Math.PI)` at 5,
the direction is `TWO_THIRD_PI * (acos(min(dp, 1)) + acos(dq))` at 250, and
the NaN fallback returns 1 at 251 to 254. The gradient term is scaled by
`SQRT1_2` on an axis aligned step at 272 to 274 and the direction term by
`SQRT1_2` on a diagonal step at 245 to 248. The total is `0.43 * gradient +
0.43 * laplace + 0.11 * direction` at 277. `_getNeighborPoints` at 279 to
294 is 8 connected. `createInstanceFromRawPixelData` at 295 to 304
normalises the grey as `if upper==lower then (pixel<=lower ?0:1), otherwise clamp((pixel-lower)/(upper-lower),0,1)`
against the VOI range the caller passes.

The `gmax == 0` rule. When the frame is flat the reference's `max` is 0 and
line 186 computes `1 - 0/0`, which is NaN, so every gradient is NaN and no
path is found. Ocelli takes `g / gmax` as 0 when `gmax` is 0, which makes
the gradient term 1 everywhere, the search still runs and the path is the
geometric shortest one. This is a named improvement, claimed under D14, and
AC4 cites it.

`findMinNearby` at 51 to 78 with default delta 2, called by the tool with
delta 1: the snap point in the `(2 delta + 1)` square around the pointer
minimises `0.8 * cost + 0.2 * distanceCost`, where `distanceCost = 1 -
(manhattan / delta / 2)` and the initial minimum is `costs[centre] * 0.8`.
Ocelli matches this exactly.

The search at 80 to 121 is Dijkstra with strict improvement, `visited` and
`parents` arrays, and the queue pushed on every improvement after the old
entry is removed (106 to 111). One `scissors` instance per anchor lives
across the moves of that segment (startSearch once at 479, each move's
`findPathToPoint` at 194 extends the same Dijkstra), which is the reuse the
page cannot have across stateless requests, named under S9.

#### `tools/annotation/LivewireContourTool.js`

`CLICK_CLOSE_CURVE_SQR_DIST = 10 ** 2` at 18, so the close click is within
10 canvas pixels. `snapHandleNearby: 2` at 27. The close rules at 162 to
188: a double click with two or more control points closes (162), and a
click whose closest control point is index 0 within the close distance
closes (186 to 188). The preview at 190 to 198 snaps the pointer through
`findMinNearby(worldToSlice(worldPosOriginal), 1)` and prepends the
confirmed path. The grey at 460 to 474: the VOI range comes from the
viewport's properties (`voiRange`, 460 to 472) and the scissors are built
from it at 474, so the normalisation bounds are the viewport's window. The
window centre, width and function behind that range are what D2 has the
`/measure` body carry.

#### The other annotation tools

`HeightTool.js` `_calculateHeight` at 325 to 343: if `dx == 0`, `abs(dz)`
when `dy != 0`, else 0 (329 to 335). Else if `dy == 0`, `abs(dz)` (337 to
339). Else if `dz == 0`, `abs(dy)` (340 to 342). Any other pair falls
through and returns undefined. On an axial image a vertical height has
`dx == 0` and `dz == 0`, so the reference answers 0, and the same on coronal
through `dy == 0`. The value divides by the calibrated scale at 362 after
`getCalibratedLengthUnitsAndScale` at 361, so the reference treats a height
as a length.

`SplineROITool.js`: `SPLINE_MIN_POINTS = 3` at 21,
`DEFAULT_SPLINE_CONFIG` at 23 to 30 with `resolution: 20`,
`controlPointAdditionDistance: 6`, `controlPointDeletionDistance: 6`, add
and delete enabled. The per-type configuration at 63 to 81: Cardinal scale
0.5, Linear, CatmullRom default at 82, and BSpline at 75 to 80 with
`controlPointAdditionEnabled: false` and `controlPointDeletionEnabled:
false`. The actions at 88 to 107: add bound to Shift plus primary, delete
bound to Ctrl plus primary. `_calculateCachedStats` at 463 to 524 is gated
on `calculateStats: true` and a closed contour, and answers `area`.

`splines/LinearSpline.js` is `super({ resolution: 0, fixedResolution: true,
scale: 0, fixedScale: true })`, so Linear is exempt from the 21-chord rule.
`splines/BSpline.js` is the 1/6 matrix `(1, 4, 1, 0), (-3, 0, 3, 0), (3,
-6, 3, 0), (-1, 3, -3, 1)` over `mat4.multiplyScalar`. With the
column-major read `vec4.transformMat4` uses, the coefficient of `p_{i-1}`
is `(1 - t)^3 / 6`, of `p_i` `(4 - 6t^2 + 3t^3)/6`, of `p_{i+1}` `(1 + 3t +
3t^2 - 3t^3)/6` and of `p_{i+2}` `t^3/6`. `CardinalSpline.js` 18 to 33 is
the scale matrix `s2 = 2s`: `(0, -s, s2, -s), (1, 0, s-3, 2-s), (0, s,
3-s2, s-2), (0, 0, -s, s)`, so at scale 0.5 it is Catmull-Rom, and the
scale is settable when not fixed. `CubicSpline.js` `_getNumCurveSegments`
at 40 to 44 is the control point count when closed,
`_getCurveSegmentPoints` takes `p0 = p_{i-1}, p1 = p_i, p2 = p_{i+1},
p3 = p_{i+2}` wrapping for closed, and `_getLineSegments` at 96 takes
`numLineSegments = resolution + 1`, so resolution 20 gives 21 line
segments, 22 points with shared ends, 84 unique vertices for the
4-segment square.

`CircleROITool.js`: the ellipse object at 556 to 564 takes `xRadius` and
`yRadius` from the world bounding box, so a world circle sampled in index
space is an ellipse whose index radii are the millimetre radius divided by
the spacing per axis. `CIRCLE_ROI_METRICS` at 661 to 666 is Mean, Max, Min,
Std Dev, and `defaultGetTextLines` at 668 to 690 pushes the radius line
then the area line then those.

`ETDRSGridTool.js` 20 to 24: `degrees: [45, 135, 225, 315]` and
`diameters: [10, 30, 60]`. The spokes at 317 to 328 run from
`diametersCanvas[0] / 2` to `diametersCanvas[2] / 2` along those degrees.

`DragProbeTool.js`: `defaultGetTextLines` at 122 to 131 pushes the index
triple (129) and `value.toFixed(2) modalityUnit` (130). It renders only
while `this.editData` exists at 65.

`AnnotationEraserTool.js` `_deleteNearbyAnnotations` at 17 to 42 removes
every annotation whose `isPointNearTool(element, annotation,
currentPoints.canvas, 10, interactionType)` is true at 38.

`SculptorTool.js`: defaults at 17 to 29, `minSpacing: 1` and
`referencedToolNames` of PlanarFreehandROI and the contour segmentation
tool. The push inserts points up to one per 0.25 radians at 229
(`Math.ceil(Math.abs(a0 - ae) / 0.25)`).

`AdvancedMagnifyTool.js` 32 to 44: `radius: 125`, `zoomFactor: 3`,
`zoomFactorList: [1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5]`. Placement at 59 to 106
creates an annotation with a magnify viewport id, and render at 356 to 364
updates the viewport's position, radius and zoom factor and calls
`update()`, so the lens is re-rendered from the image. The factor is
relative to the source viewport's zoom, because the lens viewport inherits
the source camera and then applies the factor.

`OverlayGridTool.js`: reads each source image's normal at 99, returns
before drawing when the target is parallel at 100 to 102, and for each
source image writes the line where that image's plane cuts the target
plane, `linePlaneIntersection` at 118 to 119.

`SliceIntersectionTool.js` defaults at 25 to 31: `showCurrentSliceLine:
true`, `showBoundaryLines: false`, `showIntermediateLines: false`,
`rotatable: true`, `slabThicknessControls: true`, and a
`doubleClickCallback` at 180.

`PlanarRotateTool.js`: the wheel steps `wheel.direction * 10` degrees at
17, with `wheelListener.js` 18 setting `direction = spinY < 0 ? -1 : 1`, so
scroll down is +1. The drag at 23 to 49 sweeps the angle around the
viewport centre (32 to 34) between the start and current points, sign from
the cross product `(centre - start) x (centre - current)` against the view
plane normal at 39 to 44, and `setAngle` at 50 to 74 applies
`rotation + angle mod 360` to the presentation's current rotation at 67 to
70, which is the rotation at drag start plus the swept canvas angle, the
absolute rule of S3. For a stack viewport the presentation rotation is the
screen rotation written `rotate(deg)` in CSS terms, positive clockwise, so
a counter-clockwise pointer sweep lowers it.

`@cornerstonejs/core` `utilities/historyMemo/index.js` 8:
`constructor(label = 'Tools', size = 50)`. One global memo of 50 entries.

### PS3.3, fetched this session at the current edition 2026d

C.18.6-1: Graphic Data (0070,0022) is "An ordered set of (column,row) pairs
... such that the origin at the TLHC of the TLHC pixel is 0.0\0.0, the BRHC
of the TLHC pixel is 1.0\1.0, and the BRHC of the BRHC pixel is
Columns\Rows. The values must be within the range 0\0 to Columns\Rows."
C.18.6.1.2 enumerates POINT, MULTIPOINT, POLYLINE (closed when the first and
last vertices are the same), CIRCLE ("defined by two (column,row) pairs. The
first point is the central pixel. The second point is a pixel on the
perimeter") and ELLIPSE ("four pixel (column,row) pairs, the first two
points specifying the endpoints of the major axis and the second two points
specifying the endpoints of the minor axis").

For the row and column order of Pixel Spacing the plan cites PS3.3
10.7.1.3, the section the tree itself cites at `link.rs` and in the preview
comment at `page.html` 4050 to 4053, and writes the fixture's spacing as
the DS text "0.5\1.0", row 0.5 then column 1.0. The standalone section page
could not be fetched this session, so the citation follows the tree's own.

C.11.2.1.2 and C.11.2.1.3.2 are cited through HLD 18.2 above, which quotes
them character by character.

### PS3.16 2026d, fetched this session

Section 3, Terms and Definitions, "Extensible Template": "A Template that
may be extended by a particular application by inclusion of additional
Content Items beyond those specified in the Template." "Non-Extensible
Template": "A Template that specifies the exact set of Content Items and
corresponding Value Sets that shall be used and that shall not be extended
by an application."

Section 8, Coding Schemes: "Additionally, any Coding Scheme may be used that
has an entry in the HL7 Registry of Coding Schemes (HL7 v2 Table 0396, or
the equivalent online registry), in which case the HL7 Symbolic Name shall
be used as the value for the Coding Scheme Designator in DICOM, as long as
it does not conflict with an entry Table 8-1 and fits within the Value
Representation of the DICOM Coding Scheme Designator (0008,0102) Attribute.
As specified in the HL7 v2 Table 0396, local or private Coding Schemes shall
be identified by an alphanumeric identifier beginning with the characters
'99'."

TID 1500 Measurement Report: row 1 CONTAINER of CID 7021, row 3 HAS OBS
CONTEXT INCLUDE TID 1001 Observation Context (1, M), row 5 CONTAINS INCLUDE
TID 1600 Image Library (1, U), row 6 CONTAINS CONTAINER (126010, DCM,
"Imaging Measurements") (1, MC), row 7 within it CONTAINS INCLUDE TID 1410
(1-n, U), row 9 within it CONTAINS INCLUDE TID 1501 (1-n, U).

TID 1410 Planar ROI Measurements and Qualitative Evaluations: Type
Extensible, Order Non-Significant, Root No. Row 1 CONTAINER (125007, DCM,
"Measurement Group") (1, M). Row 2 HAS OBS CONTEXT TEXT (112039, DCM,
"Tracking Identifier") (1, U). Row 3 HAS OBS CONTEXT UIDREF (112040, DCM,
"Tracking Unique Identifier") (1, U). Row 3a CONTAINS CODE (276214006, SCT,
"Finding category") (1, U). Row 3b CONTAINS CODE (121071, DCM, "Finding")
(1, U). Row 3c CONTAINS CODE (130400, DCM, "Geometric purpose of region")
(1, U). Row 5 CONTAINS SCOORD (111030, DCM, "Image Region") (1, MC, XOR
rows 7, 7b, 8b) with row 6 SELECTED FROM IMAGE (1, M). Row 11 CONTAINS
INCLUDE TID 1419 ROI Measurements (1, U). Row 12 CONTAINS CODE $QualType
(1-n).

TID 1501 Measurement and Qualitative Evaluation Group: Type Extensible,
Order Non-Significant, Root No. Row 1 CONTAINS CONTAINER (125007, DCM,
"Measurement Group") (1, M). Rows 2 and 3 the tracking pair as TID 1410.
It has no mandatory region row. Row 10 CONTAINS INCLUDE TID 300 Measurement
(1-n, U). Row 10c CONTAINS SCOORD $ImagePurpose (1-n, U) with row 10d
SELECTED FROM IMAGE (1, M). So a group of NUMs each carrying its own
INFERRED FROM SCOORD child, with no group-level Image Region, is a TID 1501
group, and the tree's reader reads it.

### dcmjs 0.52.0 (`build/dcmjs.es.js`, read this session)

The measurement codes at 17150 to 17199: Area 42798000 SCT, Radius
131190003 SCT, Maximum 56851009 SCT, Minimum 255605001 SCT, Mean 373098007
SCT, Standard Deviation 386136009 SCT, Perimeter 131191004 SCT. The Cobb
angle at 22070 to 22088: 285285000 SCT with the deg UCUM unit,
CodingSchemeVersion 1.4. The plain Angle rides the Cobb builder:
`Angle.TID300Representation = CobbAngle$1` at 22255, which this plan does
not copy.

`TID320ContentItem.contentItem()` at 16726 to 16731 writes
`RelationshipType: "INFERRED FROM"`, `ValueType: SCOORD` or `SCOORD3D`,
`GraphicType` and `GraphicData`.

The bidirectional writer at 17380 to 17428 returns two CONTAINS NUMs, Long
Axis 103339001 then Short Axis 103340004, each with a ContentSequence child
that is the INFERRED FROM POLYLINE of its two endpoints.

The circle writer at 17855 to 17910 builds the NUM configs in the order
Perimeter, Area, Radius, Max, Min, Mean, Std Dev, filtered to defined
values, builds ONE CIRCLE scoord item, and attaches it with
`scoordContentItem: index === 0 ? scoordContentItem : null` at 17908, so the
SCOORD is the INFERRED FROM child of the first NUM only.

The probe writer is `Point$1` at 18031 to 18075: one POINT graphic item and
one NUM `(111010, DCM, "Center")` with `MeasuredValueSequence` value 0 and
units `(1, UCUM, "no units")`, the graphic riding the NUM's ContentSequence
at 18074. It is wired at 24212: `Probe.TID300Representation = Point$1`. The
probe reader is 24148 to 24175.

The 69-name class table. `tools/index.js` 67 exports 69 names: 64 tool
classes, the three base classes `BaseTool`, `AnnotationTool`,
`AnnotationDisplayTool`, and the two non-class exports
`measurementTargetFilters` and `strategies`. `AnnotationEraserTool` is
exported as `EraserTool`. `VideoRedactionTool` is exported from the package
root (`index.js` 18), not from `tools/index.js`. `LabelmapBaseTool` is a
base class, imported by the segmentation tools.

## What the specification does not cover

The HLD names the tool class families and the shell's ownership of tool
interaction state. It does not name the page's control placement, the
per-tool sentences, the phase split or the per-story estimate, the livewire
window and buffers and their cap, the spline ring evaluation and the
per-type areas, the bidirectional group's page side reader and its
template, the ETDRS laterality mapping and sign flip, the placed magnify
lens's page form and sampling rule, the undo record's content and its
frame-of-reference rule, the multi-source link bounds, or the interaction of
an arbitrary rotation with the quadrant logic in `fitScale` and the
one-to-one mode. Every one of those is a decision of this plan, listed under
Scope and, where a real choice remains, under Open questions. No tolerance
is changed. The plan creates no new deviation.

## Problem and reproducer

At this tree, `bin/ocelli.sh native` or `cargo run -p ocelli-folder-viewer`,
open the folder viewer, open the synthetic study, and try to place a circle
ROI, a height, an ETDRS grid, a spline or livewire contour, or erase a mark
by clicking near it. None of those controls exists: the toolbar holds the
ten `DRAW` tools at `page.html` 997 and the five `NAV` tools at 1016, and
the library functions behind eleven of the missing tools answer no route
and no button. The Save marks panel still counts angle, Cobb, bidirectional,
arrow and probe as not saved (`SAVED_KINDS` at `mark-documents.mjs` 25),
which F-215's AS_BUILT entry names as this story's to build. The More page's
F-263 row states the gap. This is why it is a story: the library tool work
of S28 to S34 has no user-facing route in the one viewer, and the
allocation note for F-263 requires the inventory to fix any library stub it
uncovers rather than pass a UI-only completion.

The synthetic study the reproducer opens is `examples/folder-viewer/src/
synthetic.rs`: twelve axial slices, 128 columns by 96 rows, Pixel Spacing
"0.7\0.5" row then column, slope 1, intercept -1024, window centre 40 and
width 400 LINEAR (`synthetic.rs` 3 to 11, 53 to 59). The stored values are
Hounsfield units: air -1000, the body ellipse 40, the two lung ellipses
-800, and a ring at 700 whose distance band from (64, 48) is 36 to 144
(`sample_hu`, 75 to 92). It is anisotropic, so the ETDRS grid refuses on
it and the circle on it draws an index ellipse.

## Scope, API and compatibility

Each phase is written to stand as its own story: its own scope, acceptance
rows, write set, dependencies and verification. The acceptance rows are
P1, P2, P3 and SH below.

### Phase 1, measurement shapes and their saved kinds. 6w

New `MeasureShape` variants Circle, Height, Spline and Livewire in
`examples/folder-viewer/src/measure.rs`, their `from_token` and `accepts`
arms, and their bodies over `ocelli-geom`. The livewire request carries the
viewport's window centre, width and function (D2), and its buffers and cap
are the D3 table in Approach item 2.

1. **Circle ROI** (`tool-circle`, DRAW). Two points, centre then rim. The
   world radius is `ocelli_geom::circle` on the millimetre points. The
   region walk is `RegionShape::Ellipse` in index space with
   `rx = radius_mm / column_mm` and `ry = radius_mm / row_mm`, and `r` in
   index pixels when the frame is uncalibrated. The reply carries the
   radius, the area `PI * r^2`, then the stats in the reference's order,
   Radius and Area before Mean, Max, Min, Std Dev. The page draws the
   index-space ellipse.
2. **Height** (`tool-height`, DRAW). Two points. The route builds the two
   `Pt` values with the row coordinate in the `z` slot so
   `ocelli_geom::height` answers the row span, per F-073. Drawn as
   `drawHeight`'s three segment bracket, start to the mid column, up the
   mid column, to the end. The divergence from the reference is named in
   AC2 and the divergence list: the reference answers 0 for a vertical
   height on an axial or coronal image, Ocelli answers the row span.
3. **Spline ROI** (`tool-spline`, DRAW). Three or more control points. The
   route evaluates the closed ring in `ocelli-geom`: pad
   `[p_{n-1}, p0..p_{n-1}, p0, p1]`, evaluate `spline_point` over segments
   1..n, 21 points per segment at the reference's resolution 20, which is
   21 line segments per curve segment and 84 vertices for the square of
   AC3. The reply carries the evaluated ring, the page draws exactly that
   ring and does no spline arithmetic. The area and stats come from the
   ring as a `RegionShape::Polygon`. A ring past `FREEFORM_POINT_CAP`
   vertices is refused. The type picker offers CatmullRom, Linear, BSpline
   and Cardinal. The Cardinal's scale is settable and defaults 0.5. Linear
   is exempt from the 21-chord rule because the reference fixes its
   resolution at 0 (`LinearSpline.js`), and its ring is the control
   polygon itself. BSpline refuses add and delete per `SplineROITool.js`
   75 to 80. Control point add is Shift click and delete is Ctrl click,
   Cmd click on macOS (N10). While drawing, the page sends one batched
   preview request per animation frame carrying the placed points and the
   pointer, and draws the returned ring, the same route the completed mark
   uses (S9).
4. **Livewire contour** (`tool-livewire`, DRAW). Click to place an anchor,
   move to see the path, click to add the anchor, close by double click or
   by clicking within 10 canvas pixels of the first anchor, or by pressing
   Enter, which is the named addition (N5). Each click's image point goes
   through the formula from reference findMinNearby. Ocelli uses the accumulated f64
   cost from the current segment start anchor, settled over the whole bounded
   search window. Iterate x outer, y inner, replace only on strict less-than,
   and ignore unreachable cells. The reference reads lazy accumulated Float32
   costs, so snapped anchors are a measured D14 divergence, not an exact
   match. Click snaps, move preview does not snap.
   The cost is the reference's on the VOI normalised grey of the held
   frame, 8 connected, with the direction term, transcribed above. The
   request body carries the window centre, width and function (D2) and
   the route normalises the modality values against the bounds those give
   through the HLD 18.2 rules. The search runs over the padded window of
   the anchors, 32 columns and rows of padding plus a two-pixel apron of
   real frame grey for the kernel and differences (S2), refuses past the
   D3 cap, and is refused when the completed path exceeds
   `FREEFORM_POINT_CAP` points with the outline sentence (N12). A multi
   anchor path is the concatenation of the per segment searches, and
   closing appends the first point as a straight chord from the last point. It never searches a new closing segment, matching the reference close. On a flat frame the
   `gmax == 0` rule applies (D1) and the path is the geometric shortest
   one. The completed path is measured like a freeform and drawn as its
   polyline. While drawing, one batched preview request per animation
   frame re-runs the search over the window, the reference's cross-move
   reuse being impossible across stateless requests (S9). The search
   lives in `crates/ocelli-geom/src/livewire.rs` as a new public function
   beside `livewire_path`, sharing its validation and assembly helpers,
   because the per-step direction term does not fit `livewire_path`'s one
   value per pixel contract. `livewire_path` keeps its F-077 contract and
   its tests unchanged.
5. **ETDRS grid** (`tool-etdrs`, DRAW). One centre point. The radii are
   0.5, 1.5 and 3 mm and the spokes run on the diagonals 45, 135, 225 and
   315 from the central 0.5 mm circle to the 3 mm circle (N3). The page
   passes the millimetres per pixel from the calibration and refuses the
   grid unless the spacing source is `pixel-spacing` or `imager-spacing`
   and the pair is isotropic. The readout names the region through
   `etdrsRegion` with `temporalIsPositiveX` from Image Laterality
   (0020,0062), the page flipping the row-down sign first, so a point
   above the centre is superior (N3), and when the attribute is absent
   the readout refuses to name nasal and temporal and says so.
6. **Drag probe** (`tool-dragprobe`, DRAW). Press and drag: a transient
   readout with the index counted from 1, like the cross readout at
   `page.html` 1087, and the modality value with its unit, one
   `POST /value` per batched pointer move. On release nothing is kept.
7. **Saved kinds.** `SAVED_KINDS` gains circle, height, spline, livewire,
   bidirectional, cobb, probe and arrow. Per kind, under C.18.6-1 and
   C.18.6.1.2 with FL values through `Math.fround`:
   - circle: the NUM set is Perimeter, Area, Radius, Maximum, Minimum,
     Mean and Standard Deviation in dcmjs's order (17868 to 17896), the
     CIRCLE SCOORD riding the first NUM as its INFERRED FROM child
     (17908) when the row and column spacing are equal, otherwise an
     ELLIPSE SCOORD with the major axis endpoints first. Perimeter is
     `2 * PI * r`, which the true circle gives exactly. The geometry
     NUMs take the calibration unit, the statistics the modality unit.
   - height: POLYLINE of the two points plus the height NUM on the
     `lengthNumber` rule, riding `LENGTH` 410668003.
   - cobb: POLYLINE of the four points in line order plus the Cobb angle
     NUM, 285285000 SCT, deg UCUM, under the PATIENT_MM gate.
   - bidirectional: one group whose CONTAINS children are the two NUMs,
     Long Axis 103339001 then Short Axis 103340004, each with an INFERRED
     FROM SCOORD POLYLINE of its two endpoints, as dcmjs writes them
     (17380 to 17428). No ELLIPSE is written and no group-level Image
     Region, which makes the group a TID 1501 group (S6).
     `groupToMark` learns this shape and answers the four point
     bidirectional mark.
   - arrow: POLYLINE of the two shaft points plus the note as the Comment
     TEXT child. The barbs are display geometry and are not written.
   - probe: POINT of the one point plus the Center NUM (111010, DCM,
     "Center") value 0, unit "1" UCUM "no units", the POINT riding the
     NUM as its INFERRED FROM child, exactly as `Point$1` writes
     (18031 to 18075) (D7).
   - angle: refused by name. The not-saved sentence names the angle with
     the reason that no cited plain angle code exists (OQ1).
   - spline and livewire: the evaluated ring, closed, as a POLYLINE, like
     the freeform. The control points are not written to the document.
     On load both come back as freeform marks, and the not-saved sentence
     does not name them.
   - etdrs and drag probe: not saved, named.
   `markOf` and `groupToMark` reverse each mapping by the kind suffix.
   Circle, spline and livewire do not join F-248's `/histogram` route
   (N9): they share the factored sample walk only.
8. **Phase 1 files.** `examples/folder-viewer/src/measure.rs`,
   `tests/measure.rs`, `crates/ocelli-geom/src/measure.rs` and
   `livewire.rs` and their tests, `examples/folder-viewer/src/
   mark-documents.mjs` and `.d.mts` and `mark-documents.test.ts`,
   `packages/core/src/index.ts` if a new export is needed, `page.html` for
   the six DRAW controls, their sentences and the save rows, and
   `bin/ocelli.sh` for the suite registration.
9. **Phase 1 dependencies and verification.** Depends on `ocelli-geom` and
   the factored walk, and serialises after F-248 and F-279 on
   `measure.rs`, `serve.rs` and `page.html` (D9). Verification:
   `bin/ocelli.sh check|test|clippy ocelli-folder-viewer` and
   `ocelli-geom`, `npm run test` for the core and mark-document cases, and
   the new browser suite through `bin/ocelli.sh gate viewer-browser`.

### Phase 2, view manipulation. 5w

1. **Planar rotate** (`tool-rotate-planar`, NAV). The rotation is absolute
   (S3): the rotation at drag start plus the swept canvas angle, by the
   reference's law, sign from the cross product, applied to `vp.rotation`
   in degrees. Sign convention, stated once: `vp.rotation` is the CSS
   stage rotation, positive clockwise on screen, which the existing 90
   step at `page.html` 1735 already writes. The pointer's swept angle is
   measured counter-clockwise positive on screen, and the image follows
   the pointer, so a pointer sweep of +30 degrees counter-clockwise gives
   `vp.rotation = 330`. The drag of P2-AC1, from (473, 200) to (473, 100)
   around (300, 200), gives `vp.rotation = 330`, not 30. The wheel steps
   10 degrees per notch, scroll down adding 10
   (`wheelListener.js` 18, `PlanarRotateTool.js` 17). `fitScale` keeps
   the exact `turned` swap at multiples of 90 so those answers are
   bit-equal there, and computes the rotated bounding box
   `w * abs(cos a) + h * abs(sin a)` by `w * abs(sin a) + h * abs(cos a)`
   elsewhere, which equals the swap at the quadrants. Hand-computed fit
   extents for the synthetic's aspect-corrected picture, `oneToOneExtents`'
   91 by 96 (`page.html` 4055 to 4059, `round(128 * 0.5 / 0.7) = 91`): at
   30 degrees the extents are `91 * cos 30 + 96 * sin 30 =
   78.80831174438392 + 48 = 126.80831174438392` by `91 * sin 30 +
   96 * cos 30 = 45.5 + 83.13843876330611 = 128.63843876330611`, and at
   210 degrees the same, because `abs(cos 210) = cos 30` and
   `abs(sin 210) = sin 30`. The quadrant-only resample at `page.html`
   4096 to 4102 stays quadrant-only (S3): the one-to-one buffer is only
   reached at multiples of 90, because a held one-to-one mode exits at a
   non-quadrant angle to Fit and can be re-entered only at a quadrant,
   and entering one-to-one while the rotation is not a multiple of 90
   refuses with the named sentence through the `zoomRefusal` field 1442
   carries. The general angle renders through the stage transform, which
   already carries `rotate(vp.rotation deg)` at 4259. The corner letters
   stay hidden for any non-zero rotation, as 1089 states. The plain
   magnifier keeps its quadrant mapping at 5693 to 5699 and refuses at a
   non-quadrant angle with a named sentence on its own status, because
   its pixel copy is only defined for the quadrants today, and the
   advanced lens is the tool that works at any angle. Rotate 90, flip,
   reset and the measurements are unchanged.
2. **Advanced magnify** (the existing Magnifier control gains the placed
   lens). Clicking with the advanced magnify control places a lens of
   radius 125 canvas pixels that stays, is draggable and resizable, and
   re-renders its disc from the image's own grey bytes every frame, not
   by copying the drawn canvas. The factor comes from the reference's
   list 1.5 to 5 in 0.5 steps and is validated through `magnifyCircle`'s
   advanced arm, and is relative to the viewport zoom as the reference's
   is (S10). The sampling rule (S10): one lens device pixel at offset
   `d` from the lens centre samples the image point at offset
   `d / (viewport scale * factor)` from the lens centre's image point,
   so the lens shows image radius `125 / (scale * factor)`. The sampling
   follows the viewport's own interpolation setting, which F-246 owns:
   when the viewport is nearest, the lens samples nearest
   (`imageSmoothingEnabled = false`, the existing magnifier's rule at
   5669), and when it is linear, the lens samples linearly. Hand-computed
   fixture for the synthetic at viewport scale 1 and factor 2: the lens
   centre on the ring's edge at image point (76, 48), whose stored value
   is the ring's 700 HU, samples the lens pixel at device offset +24
   from the image point at offset +12, and the lens pixels from offset
   +26 outward sample the body's 40 HU, because one image pixel spans
   `1 * 2 = 2` device pixels in the lens. The plain magnifier and its
   copy behaviour are unchanged.
3. **Slice intersection** (`tool-sliceinter`, NAV toggle per viewport).
   When on, the viewport draws the plane cut of every other visible
   viewport through `POST /link`'s multi source body, one `source` line
   per requesting viewport, the reply carrying the source cell per
   result, so one request answers every ordered pair. Dragging a cut
   line scrolls the cut's source viewport, and only when `links.scroll`
   is on do targets follow, and only the active source scrolls targets.
   Double clicking a cut jumps the target viewport to the cutting frame
   with `showIndex`. The reference's `rotatable`, `showIntermediateLines`
   and `showBoundaryLines` are not built (N6, the defaults at 25 to 31).
   Slab thickness is named a gap (S8, the round 1 S4 ruling). A viewport
   whose plane does not cut the toggled viewport draws none of its lines
   and the reason names it. While the toggle is on, the viewport's
   ref-lines layer is not drawn, so no line is doubled.
4. **Overlay grid** (`tool-overlaygrid`, NAV toggle per viewport). When
   on, the viewport draws each source image's plane line of every other
   visible viewport's series, one `source` line per image, computed by
   `reference_segment`, refused past the route's declared body cap with
   the count named, and drawing nothing on a parallel target. The reply
   names each result's source image by its SOP Instance UID (D8). The
   equal-division grid is not built.
5. **The multi-source link bounds** (D8). `link.rs` declares
   `LINK_SOURCES`, the most `source` lines one body may carry, set to
   `FRAME_LIST_CAP = 65536` (`preview.rs` 133), the same bound a target
   line's image list already takes, and `serve.rs` 3701 becomes
   `LINK_BODY_CAP = LINK_SOURCES * LINK_SOURCE_LINE_MAX + LINK_TARGETS *
   LINK_TARGET_LINE_MAX`, which is `65536 * 369 + 8 * 23724049 =
   213975176` and stays below `BODY_CAP` through the existing const
   assert at 3702. A body over the cap is refused from its declared
   length, before any of it is read, as today.
6. **Phase 2 files.** `examples/folder-viewer/src/link.rs`, the multi
   source body and reply, `examples/folder-viewer/src/serve.rs`, the cap
   expression (unconditional, D8), `page.html` for the controls,
   `fitScale`, the transforms and the sentences, `tests/preview.rs` for
   the pins, the new browser suite, and `bin/ocelli.sh`.
7. **Phase 2 dependencies and verification.** Depends on the link route's
   planes and on F-202's landing for the painter-gated paths, with the
   merge points of S7 named: `onKey` 6824, `renderInk` 5948,
   `pointReadout` 5479. F-280 lands after phase 2 wherever it touches
   those lines (`F-280-design.md` 327). Verification: the folder-viewer
   Rust checks, `tests/preview.rs`'s link cases, the new browser suite,
   and `npm run lint && npm run typecheck` for the page.

### Phase 3, eraser, sculptor and undo. 3w

1. **Annotation eraser** (`tool-eraser`, DRAW). Click: every mark whose
   drawn geometry comes within 10 canvas pixels of the click is removed in
   one undo step. The near test is per kind geometry, measured in client
   space through `imageToClient`: a point distance for probe and text
   marks, segment distances for length, arrow and bidirectional axes, the
   four segments for a rect, the sampled ring for circle, ellipse,
   contour, spline and livewire. A mark that was not visible is not
   erased. The near function lives in `packages/core/src/sculpt.ts` beside
   `eraseNearest`, which keeps its contract and stays unused by this
   control.
2. **Sculptor** (`tool-sculpt`, DRAW). Drag: the nearest contour, spline or
   livewire mark within the cursor radius is pushed. The contour moves to
   the cursor circle's edge and new points are inserted at no less than
   `minSpacing = 1`, the reference's push. The mark is remeasured and the
   edit is one undo step. A drag that starts with no contour within the
   radius does nothing. The existing grip, `sculptVertex`, stays for
   single vertex moves.
3. **Undo and redo.** The page's marks live in the F-095 annotation-state
   store, one `AnnotationState` for the page, the records per image keyed
   by the record's frame of reference, the tree built by the save path's
   own converters, with no display sidecar (D6). The record's
   `frameOfReference` is the image's (0020,0052) value when the image has
   one and otherwise the page's own `noteKey` for that image, which is
   non-empty and stable, so `putAnnotation`'s refusal at
   `annotation-state.ts` 63 to 65 never fires for it and
   `annotationsForFrame` groups by the same key. Every committed change to
   an image rebuilds that image's record with one `putAnnotation`, so
   create, handle move, erase, Delete at `page.html` 6864 to 6867, Remove
   at 919, Load marks, recolour and sculpt each push exactly one history
   entry, and the store clears redo. The history is capped at 50, the
   oldest dropped (N13), matching the reference's HistoryMemo.
   The key branch for Ctrl+Z, Ctrl+Shift+Z, Cmd+Z and Cmd+Shift+Z sits
   after the modal guard and the `typingTarget` guard (6851, 6852) and
   before the modifier guard (6853) (S4, N2), and does nothing while a
   modal, a draft or a note input is open. Undo and redo restore the
   record list, rebuild the notes from the trees through `groupToMark`,
   and re-measure through the existing `remeasure`. A refused change
   pushes nothing.
4. **The undo record carries every page kind with nothing lost** (D6).
   Each mark's record tree is the TID 1410 or TID 1501 group the save
   path's own converter builds for it, plus locally coded content items
   appended inside that group. The private coding scheme is `99OCELLI`
   (an alphanumeric designator beginning with 99, as PS3.16 Section 8
   requires, citing the sentence transcribed above). TID 1410 and TID
   1501 are both Type Extensible, so additional CONTAINS items beyond the
   template rows are permitted (PS3.16 Section 3, "Extensible Template").
   The locally coded items are:
   - a CODE item (99OCELLI, `KIND`, the page kind name) on every group,
     so angle, ETDRS, spline and livewire records name their kind and the
     rebuild needs no inference from the graphic or the NUMs,
   - a TEXT item (99OCELLI, `COLOUR`) carrying the mark's colour,
   - a NUM item (99OCELLI, `TEXT SIZE`) carrying the text size in the
     unit "1",
   - for a spline, a SCOORD POLYLINE item (99OCELLI, `SPLINE CONTROL
     POINTS`) holding the control points and a CODE item (99OCELLI,
     `SPLINE TYPE`) holding CatmullRom, Linear, BSpline or Cardinal with
     the Cardinal's scale in a NUM item (99OCELLI, `SPLINE SCALE`),
   - for a livewire, a SCOORD POLYLINE item (99OCELLI, `LIVEWIRE
     ANCHORS`) holding the anchors,
   - for an angle, the four arm points as the group's own POLYLINE
     graphic until OQ1 answers, so the record is complete without a NUM,
   - for an ETDRS grid, the centre as a POINT graphic, the radii being
     the fixed constants `marks.ts` 41 to 43 holds.
   The written document does not carry these items: `markToGroup` builds
   the bare standard group and the record builder appends the local items
   afterwards, so Save marks writes exactly the shapes of item 7 of
   phase 1. The rebuild path reads the record's tree through the extended
   `groupToMark`, which needs no image reference and no SOP Instance UID,
   so a mark on an image without either still round-trips. If the
   coordinator rejects the private scheme, the alternative is under Open
   questions. The plan's answer is that locally coded items can carry it:
   the two citations above are sufficient.
5. **Phase 3 files.** `packages/core/src/sculpt.ts` and its test,
   `packages/core/src/annotation-state.ts` and its test (the cap), and
   the record builder, `page.html` for the two controls, the undo wiring
   and the sentences, the new browser suite, and `bin/ocelli.sh`.
6. **Phase 3 dependencies and verification.** Depends on the F-095
   store's exports at `index.ts` 246 to 250, and on phase 1's kinds for
   the record builders. The merge points of S7 apply to `onKey` and
   `renderInk`. Verification: `npm run test` for the store and sculptor
   cases, the folder-viewer Rust checks for `mark-documents.mjs`'s
   neighbours, the new browser suite, and the shared rows at the final
   integration.

### Explicit non-goals

- No segmentation tool class control: F-251 and F-264, S49.
- No crosshair, reference cursor or MIP jump, no trackball, volume rotate,
  orientation controller or volume cropping: F-203, F-252, F-255 and
  F-256, S49 and S50. `mipIndex`, `cropPlanes` and `cropDrag` keep their
  no-caller status and are named in the More row as waiting.
- No ultrasound directional, pleura B-line or video redaction control,
  named unavailable with their reasons in the More row and in the
  disposition table.
- No change to the remote route's own behaviour: while `vp.remoteDisplayed`
  is true, every new control refuses with a named sentence on
  `#remote-state`, beside F-202's existing refusal set. No new wasm export,
  no pixel across the boundary, no second viewer page.
- No tolerance change and no new deviation.

### Compatibility

All existing local routes, suites and sentences are untouched. `DRAW` and
`TOOLS` grow, so every loop over `TOOLS`, for example `syncToolButtons` at
`page.html` 2491, picks the new buttons up by id, and the page pins in
`examples/folder-viewer/tests/preview.rs` that count tools are updated by
name in the same change. The keys of existing controls do not move.
`MEASURE_SHAPE` gains tokens that `MeasureShape::from_token` accepts, so a
stale page asking for an unknown shape is refused by the route's existing
unknown-shape refusal and names it. The saved document format grows by the
kinds above, and the bidirectional group is a shape the existing
`readTid1500Groups` already decodes. The `/link` body grammar grows a
repeated `source` line, and a body over the new cap is refused from its
declared length exactly as today.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `tool-circle`, `tool-height`, `tool-spline`, `tool-livewire` in `page.html` | `POST /measure`, `measure.rs`, extended with Circle, Height, Spline and Livewire over `ocelli-geom` | Image points from `clientToImage`, the F-211 calibration, the caps of `measure.rs` 35 to 40, the livewire body carrying the window centre, width and function | The reply's own text in the mark label, the ring for spline and livewire, one request per placement or edit, and one batched preview request per animation frame while drawing |
| `tool-etdrs` and its readout in `page.html` | `etdrsMarks` and `etdrsRegion` from `@ocelli/core` | Millimetres per pixel from the calibration, patient mm and isotropic only, laterality from (0020,0062) with the row sign flipped by the page | The grid in the ink layer and the region name, refusing nasal and temporal when laterality is unknown |
| `tool-dragprobe` drag in `page.html` | `POST /value`, `serve.rs` 547 | One point per batched move, the index counted from 1 | A transient index and modality value readout, nothing kept |
| `tool-eraser` click in `page.html` | The new per-kind near function in `packages/core/src/sculpt.ts` | 10 canvas pixels, client space through `imageToClient`, visible marks only | The marks removed in one undo step, panel and ink redrawn |
| `tool-sculpt` drag in `page.html` | The new push sculptor beside `sculptVertex` | `minSpacing = 1`, nearest contour, spline or livewire within the radius | The contour pushed and points inserted, the mark remeasured, one undo step |
| `tool-rotate-planar` drag and wheel in `page.html` | The reference's swept angle law and 10 degree step, computed in the page | Degrees on `vp.rotation`, `fitScale` bit-equal at the quadrants, the resample at 4096 to 4102 untouched | The picture, ink and marks turned, numbers unchanged, one-to-one refused while non-quadrant, the plain magnifier refused while non-quadrant |
| The advanced magnify lens in `page.html` | `magnifyCircle`'s advanced arm | Radius 125, the factor list 1.5 to 5 relative to the viewport zoom, re-rendered from the image, sampling per F-246's setting | The placed lens at the chosen factor, the plain magnifier unchanged |
| `tool-overlaygrid` toggle in `page.html` | `POST /link` multi source over `reference_segment` | One source line per image, refused past the declared cap, nothing on a parallel target | Each source image's cut line on the non-parallel target, each reply result naming its source image's UID |
| `tool-sliceinter` toggle in `page.html` | `POST /link` multi source | Every visible viewport, drag to scroll under `links.scroll`, double click jumps | Every other visible viewport's plane cut, a named reason for a pair that does not cut, the source cell per result |
| Save marks and Load marks in `page.html` | `mark-documents.mjs` over `writeTid1500Groups` and `readTid1500Groups` | The kind mappings of phase 1 item 7, the FL and origin rules, the PATIENT_MM gate | The new kinds written and read back, the not-saved sentence naming the angle, etdrs and drag probe |
| Ctrl+Z, Ctrl+Shift+Z, Cmd+Z, Cmd+Shift+Z in `page.html` | The F-095 `AnnotationState` and its undo and redo exports, `index.ts` 246 to 250 | One global history of 50, one entry per committed change, the key branch at 6852 to 6853 | The record list restored, the notes rebuilt and remeasured, nothing pushed for a refused change |
| Every new control while `vp.remoteDisplayed` is true | The F-202 refusal set on `#remote-state` | One named sentence per control | No mark, grid, line or lens over the remote canvas |

Ownership recorded once here. Units, lengths and heights are patient
millimetres through the F-211 calibration rule or pixels when the file
gives no spacing, areas and statistics are in modality units from the local
process, angles are degrees. Rounding, the page prints the reply's own text
and does no measurement arithmetic, and the writers carry `Math.fround` on
every written coordinate. Selection, the marks belong to the image and
frame they were drawn on, keyed by the record's frame of reference,
unchanged. State transitions, the page owns tool choice and the records,
the local process owns every number.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| A drawing tool active, pointer drag on an image | Points committed at completion | One mark in the notes, one `/measure` request, the label and ink drawn, one history entry | A route refusal, a cap, a crossing outline or a degenerate shape leaves no mark and shows the named sentence, the last usable view stands |
| Spline or livewire drawing, pointer move | One batched preview request per animation frame | The returned ring drawn until the next frame's request replaces it | A cap refusal ends the preview with the named sentence, the placed anchors stand |
| A pending `/measure` reply, the mark edited or the image changed | The reply arrives | Applied only while the live record's `revision` matches, the rule at `page.html` 5871 to 5873 | A dropped reply writes no label and no number |
| Eraser click near marks | Marks within 10 client px by kind geometry | One history entry, the marks removed, ink and panel redrawn | A click near nothing pushes nothing, the selection and marks stand |
| Sculptor drag over a contour | The cursor circle over the nearest contour | The contour pushed, points inserted at minSpacing 1, one history entry, one remeasure | A drag with no contour within the radius does nothing, a refusal keeps the contour |
| Planar rotate drag or wheel | Continuous degrees or a 10 degree step | `vp.rotation` updated as the rotation at drag start plus the swept angle, the stage transform and the fit recomputed, ink and marks turn | One-to-one and the plain magnifier refuse while non-quadrant by sentence, the rotation stands |
| Advanced magnify click and drag | Place, drag, resize | The lens placed, re-rendered from the image each frame | A factor at or below 1 refused through `magnifyCircle`, the row names it |
| Slice intersection or overlay grid toggled on | The planes of the visible viewports | One `POST /link` request, the cuts or the source image lines drawn | A pair with no cut or a parallel target draws none of the lines and the reason names it, a body over the cap is refused before reading, the image stands |
| Save marks with the extended kinds | The notes of the open folder | One Comprehensive 3D SR per study, the kinds mapped per phase 1 item 7, the local items stripped | A kind with no image SOP Instance UID is counted and named, the angle named by its refusal |
| Undo or redo key or button | A history entry | The prior or next record list restored, the notes rebuilt and remeasured | An empty stack does nothing, a modal, draft or note input open does nothing, a refused change never entered |
| Remote frame displayed, any new control chosen | The control's trigger | A named refusal sentence on `#remote-state`, the panel visible | No state changes, the remote canvas stands |

Invariants that span consumers. The page does no measurement or spline
arithmetic: every number and every spline and livewire ring comes from the
local process. A measured mark asks the local process once per placement or
edit and drops a reply that arrives after its record changed, the revision
rule at `page.html` 5871 to 5873, and the link request loop stays
page-global with one in flight. A refused change leaves the records, the
ink and the last measured label exactly as they were. A mark's number never
follows the display window, rotation or flip. The ink layer is cleared and
redrawn from the records, so a stale draft never survives a tool change,
which `setTool` at `page.html` 2476 already does through `cancelDraft`.

## Ownership, commit and recovery

For current F-263 phase1 the existing page notes/revision commit path owns
mark publication and remeasurement. It does not call putAnnotation or depend
on the future visible undo migration. The following rows mentioning
putAnnotation/history are historical F-284 planning and do not expand S48.


| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| A mark record | The tool's completion path | The record id and its frame of reference, never an address | The `putAnnotation` push and the ink redraw | A refused shape, cap or outline writes nothing, a repeat draw makes a new id |
| A `/measure` reply | The request loop | The record id plus the `revision` ticket | The label text written to the mark and the ink | A stale reply is dropped by the revision rule, the label keeps its last value |
| The `AnnotationState` history | The page, one global store | The store's identity, not an address | The history entry pushed before the committed change | A cap of 50 drops the oldest, a refused change pushes nothing, redo empties on a new change |
| `vp.rotation` | The planar rotate drag or wheel | The viewport record | The transform written and the fit recomputed | A refused one-to-one request names itself and leaves the rotation |
| The slice-intersection and overlay-grid lines | The `POST /link` reply | The viewport cell and the request ticket | The line elements written into the toggle's layer | A reply after a layout or plane change is dropped by the ticket rule, the layer is cleared first so no stale line survives |
| The saved documents | `mark-documents.mjs` | The SOP Instance UID of each written document | The download started | A refused kind is counted and named, nothing partial is written |
| The advanced magnify lens | The lens placement | The lens id in the viewport record | The next re-render from the image | A refused factor leaves no lens, a repeat click makes a new lens id |

Validation preceding a visible return. Every new control validates its
inputs before it writes: a shape's point count through
`MeasureShape::accepts`, the caps before the region walk, the spline ring's
vertex count before the walk, the livewire window before the search, the
eraser's radius before the scan, the advanced factor through
`magnifyCircle`, the grid's body size before the request. The sequence
valid draw, invalid request, valid retry is exercised for each new route
shape before and after settlement. A refused request never replaces the
last usable mark, label or layer.

The phase3 copy bound is owned by F-284, not this reduced story.
putAnnotation must structurally share unchanged immutable records and copy
only the changed record. Store SCOORD points flat (Float64Array or a flat
number array), never pair objects. Measure peak with node --expose-gc in a
scratch harness:50 snapshots,4000-point rings and several image records.
Record the source/tool/workload and set the acceptance bound from the
measurement with an explicit margin before F-284 approval. The earlier
67KB-per-snapshot/5MB arithmetic is rejected because it omitted the full
record-list snapshots and pair-object overhead.

## Numbered acceptance inventory

Only P1 and applicable SH rows belong to F-263 in S48. P2 belongs to F-283
and P3 to F-284 in S49. Each story independently owns its applicable shared
documentation, feature-profile and review rows. Phase1 completion cannot
claim visible undo/redo, advanced lens or eraser/sculptor delivery.

Add P1-AC16: close a livewire whose searched route would bend around an edge,
and assert the final segment is the straight closing chord. Add P1-AC17:
SIGMOID livewire selection refuses by name before a search because the
pinned toLowHighRange throws for SIGMOID. A valid LINEAR retry succeeds.
Both have permanent geom/browser controls rejecting a searched closure or
silently substituting a linear range.


Fixtures are written first, per the workflow's fixtures-first order, with
the working shown in the test and the values hand-computed from the
transcribed rules, never from reading the implementation.

### Phase 1

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| P1-AC1 | Circle ROI on the fixture with Pixel Spacing "0.5\1.0" (PS3.3 10.7.1.3), slope 2, intercept -1024, stored `512 + row` so the modality value is `2 * row`: centre (100, 50), rim (103, 50) gives radius 3.0 mm, area `PI * 9 = 28.274333882308138` mm2, and the walk over `RegionShape::Ellipse` with `rx = 3.0 / 1.0 = 3.0`, `ry = 3.0 / 0.5 = 6.0` holds exactly 56 contained samples, per row 2, 4, 4, 6, 6, 6, 6, 6, 6, 4, 4, 2 for rows 44 to 55, mean 99.0, population SD 5.8918830363717944, min 88.0, max 110.0, and the label shows Radius and Area before the stats | `fixture` in `tests/measure.rs` written first, citing 10.7.1.3 for the spacing order, C.11.1 for the modality values and C.7.5.1.1.2 for padding, then the browser label read | A pixel-circle implementation with `rx = ry = 3` in index space holds 32 samples and fails the count, the SD, the min and the max, each distinct at the same points. The mean is not a discriminator, both shapes being symmetric about the same centre row, which is why it is absent from this list | Implementation, then integrated browser |
| P1-AC2 | Height on the "0.5\1.0" fixture: points (100, 40) and (100, 44) answer 2.0 mm, and (100, 40) and (104, 44) still answer 2.0 mm because the height is the row span, not the distance | `fixture` citing the F-073 rule and 10.7.1.3, then the browser label read | Answering `hypot(dx, dy)`, which is 4.4721 mm for the second pair and is the length tool's answer, or answering the column span, or answering the reference's own 0 for a vertical height, which is what `HeightTool.js` 329 to 335 returns on an axial image and 333 to 335 on a coronal one | Implementation, then integrated browser |
| P1-AC3 | Spline ROI through (0, 0), (10, 0), (10, 10), (0, 10) on the uncalibrated path: the closed Catmull-Rom ring evaluated at the reference resolution has area 79671100/583443 = 136.55335654039897, against the exact 410/3 = 136.66666666666666 shown by hand, the bulge outside each edge being the integral of `(5t - 5t^2)(5 + 30t - 30t^2)` = 55/6, and the stats come from the evaluated ring | `fixture` asserting the ring area and its vertex count of 84, 21 chords per segment, then the browser read of the drawn ring | Measuring the control polygon, 100, an open ring, or a different density than 21 chords per segment | Implementation, then integrated browser |
| P1-AC4 | Livewire on a step edge fixture where the straight segment crosses a bright region and a dark band's diagonal boundary is the cheap route: the path follows the band's boundary and contains the diagonal steps along it, and its total cost is below the straight route's. On a flat frame from (10, 10) to (50, 30) the path has exactly 41 points and geometric length `20 * sqrt(2) + 20 = 48.284271247461902`, and nothing else is asserted. On a flat frame the `gmax == 0` rule makes the gradient term 1 and the search still answers | `fixture` with the cost terms hand-computed from the transcribed kernel and the flat frame length derived from the 8 connected step count, citing C.11.1 for the values | A straight line ignoring the costs, a 4 connected search which stairs along the diagonal edge, a search that revisits a settled cell, a stored versus modality claim, or the reference's own NaN behaviour on a flat frame, which finds no path at all Also run the pinned LivewireScissors in node on this fixture and record the point-set difference from the exact Ocelli search. The reference256-bucket circular queue may wrap at largest step1.0067, requiring258 buckets. | Implementation, then integrated browser |
| P1-AC5 | ETDRS at 0.5 mm per pixel: the circles have radii 1, 3 and 6 px, the spokes run on the diagonals from the central 0.5 mm circle to the 3 mm circle, the readout names `central`, `outer superior` and `outside` for offsets of 0.4 mm, 2.0 mm up and 7 mm with the page's row sign flip applied, and names nasal or temporal only when Image Laterality (0020,0062) is present, refusing the grid on a detector or uncalibrated source and on an anisotropic pair | Browser case reading the ring extents, the spoke angles and the readout, plus the refusal cases | Radii in raw pixels, cardinal spokes, the reference's 10, 30 and 60 mm diameters, nasal named without laterality, the grid drawn on detector spacing, or the row sign unflipped so a point below the centre reads superior | Implementation, the marks.test.ts cases first, then integrated browser |
| P1-AC6 | Drag probe on a stored value 50 pixel with slope 2, intercept -1024 and window 40/400: the transient readout shows the index counted from 1 and the modality value -924 with its unit during the whole drag, updates per batched move, and on release no mark and no ink remain | Browser case sampling the readout mid-drag and the ink child count after release | A kept mark, a value from the display byte instead of the modality value, a 0-based index, or one request per event instead of per batch | Integrated browser |
| P1-AC7 | Save marks on a study holding one probe: the group is a POINT graphic riding a NUM (111010, DCM, "Center") whose MeasuredValueSequence is value 0 with units (1, UCUM, "no units"), the POINT as the NUM's INFERRED FROM child, exactly `Point$1`'s shape (18031 to 18075). The live modality value is not written as a NUM | `mark-documents.test.ts` asserting the graphic array and both code sequences by name | A probe written without the Center NUM, with an invented code, with the value in the NUM, or with a group-level SCOORD | Implementation, then integrated browser |
| P1-AC8 | Save marks on a study holding one of each new kind, then Load marks: circle as CIRCLE centre then rim on isotropic spacing with the seven NUMs Perimeter, Area, Radius, Maximum, Minimum, Mean, Standard Deviation in dcmjs's order, hand-written values and units asserted per NUM, the Perimeter `2 * PI * r` and the CIRCLE SCOORD as the first NUM's INFERRED FROM child (17908), and as ELLIPSE major axis first on "0.5\1.0", height and cobb and arrow as POLYLINE with their NUM children and units, cobb 285285000 SCT deg with CodingSchemeVersion 1.4, bidirectional as one group of two NUMs, Long Axis 103339001 then Short Axis 103340004, each INFERRED FROM a POLYLINE, probe as P1-AC7, spline and livewire as the closed evaluated ring reloading as freeform marks, the angle refused by name, and the not-saved sentence naming only angle, etdrs and drag probe | `mark-documents.test.ts` per kind with the Graphic Data arrays hand-written from C.18.6-1 and C.18.6.1.2 and the dcmjs shapes, then the browser round trip | A kind silently dropped, a bidirectional written as ELLIPSE or with a group-level Image Region, an angle written with the Cobb code, a NUM with a wrong unit, control points written, or a not-saved sentence naming a saved kind | Implementation, then integrated browser |
| P1-AC9 | A detector or uncalibrated frame's circle, height, cobb and bidirectional marks save with the geometry NUMs withheld (the circle's Perimeter, Area and Radius, the height, the cobb angle, the two axes) under the existing `withoutNumber` rule, while the circle's Mean, Maximum, Minimum and Standard Deviation are written, because those are modality values in the modality's own unit and do not depend on the geometric calibration | `mark-documents.test.ts` over the gating | A geometry NUM written from a detector length, or the modality statistics withheld with it | Implementation |
| P1-AC10 | Linear spline on the square: the ring is the 4 control points themselves, the area exactly 100, exempt from the 21-chord rule because `LinearSpline.js` fixes resolution 0 and scale 0 | `fixture` asserting 4 vertices and area 100 | A 21-chord Linear ring, or an area other than the control polygon's | Implementation |
| P1-AC11 | Closed BSpline on the square at 21 chords: 84 vertices and area 118523200/1750329 = 67.71481247239805, against the continuous 610/9 = 67.77777777777778, and BSpline refuses control point add and delete per `SplineROITool.js` 75 to 80 | `fixture` asserting the area and the vertex count, plus the refusal through the picker | The Catmull-Rom basis, 4 vertices, an area measured on the control polygon, or add and delete enabled on BSpline | Implementation |
| P1-AC12 | Cardinal on the square at scale 1.0, 21 chords: 84 vertices and area 220300/1323 = 166.51549508692366, against the continuous 500/3 = 166.66666666666666, computed by exact rational arithmetic this session | `fixture` asserting the area and the vertex count at that scale | A scale of 0.5 used regardless of the setting, or the Catmull-Rom area at any scale | Implementation |
| P1-AC13 | Spline control point gestures: Shift click adds a control point within `controlPointAdditionDistance` 6, Ctrl click deletes one within `controlPointDeletionDistance` 6 on Windows and Linux, Cmd click on macOS (N10), the ring and stats re-measured after each | Browser cases for add, delete and the BSpline refusal, plus the marks.test.ts unit for the distance rules | A left-click add, a delete that works on BSpline, or a macOS Ctrl click swallowed by the context menu | Implementation, then integrated browser |
| P1-AC14 | The livewire preview latency at the apron-inclusive cap on at least1474x1474 source, with gmax cached by held frame identity/window for the measured run: with the anchors spanning a window of 1470 by1470 padded search cells, within the complete128MiB reservation including the grey apron, on a frame at least1474 per side, one batched preview request is measured in the browser suite with `performance.now()` around the fetch, the median of 5 samples, on a release build, and the recorded figure is under 250 ms | The new browser suite measuring the request, the sample rule and the build named in the case | A search that re-runs per pointer event instead of per batched frame, or a window whose cell count is computed after the allocation instead of refused before it | Integrated browser, the recorded figure written into the acceptance record |
| P1-AC15 | The livewire grey normalisation on the fixture with window centre 40, width 400, LINEAR: the bounds are `40 - 0.5 - 199.5 = -160` and `40 - 0.5 + 199.5 = 239`, so a stored pixel whose modality value is 239 normalises to 1 and 240 to a clamp Also LINEAR centre40 width1 with modality39,39.5,40 yields0,0,1 before search. The zero-span threshold is evaluated before division, with lower-bound <=. A livewire request at that valid width succeeds with no NaN grey. | `fixture` asserting the two bounds through the reply's normalised cost of a chosen pixel | Normalising with `c -+ w/2`, which gives -160 and 240 and is LINEAR_EXACT's rule, moving the upper bound one unit | Implementation |

### Phase 2

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| P2-AC1 | Planar rotate: a drag from (473, 200) to (473, 100) with the cell centre at (300, 200) sweeps 30 degrees counter-clockwise and sets `vp.rotation = 330` within half a degree, the picture, ink and marks turn, a pre-rotation length's label is unchanged, the corner letters stay hidden, the wheel steps 10 degrees with scroll down adding 10, a held one-to-one mode exits to Fit at the non-quadrant angle and re-enters at a quadrant, and the resample at 4096 to 4102 is unchanged. `fitScale` at 30 and at 210 degrees answers the extents 126.80831174438392 by 128.63843876330611 for the 91 by 96 picture, identical between the two angles For a128x96 source with aspectX1,aspectY1.4, rotated30 or210 degrees, rotatedExtents returns178.05125168440813 by180.39381426862855 within1e-12. | Browser case reading the stage transform matrix, the label, the letters, the wheel step and the one-to-one mode, plus `fitScale` unit cases at 0, 90, 30 and 210 degrees holding the exact swap at 0 and 90 and the two computed extents at 30 and 210 | Snapping the drag to quadrants, numbers following the display, a fit from the unrotated extents, one-to-one holding at 30 degrees, a relative-per-move drag that accumulates, or `vp.rotation = 30`, which turns the image against the pointer | Integrated browser, after F-202 lands |
| P2-AC2 | Advanced magnify: clicking places a lens of radius 125 that stays, drags and resizes, and re-renders its disc from the image at the chosen factor from the 1.5 to 5 list, the factor relative to the viewport zoom. On the synthetic at viewport scale 1 and factor 2 with the lens centre at image point (64, 48), the lens pixel at device offset +24 draws the ring's 700 HU grey and the lens offsets+26 through+52 sample columns77 through90 in the lung at-800HU. At+24 sample(76,48), the ring at700HU. Odd+25 uses the declared nearest centre rule at image+12.5, the sampling following F-246's interpolation setting. A factor at or below 1 is refused through `magnifyCircle`, and the plain magnifier refuses at a non-quadrant angle with its named sentence | Browser case reading the lens element's geometry, the re-render source and the fixture's two greys, plus the refusal cases through the function | Copying drawn pixels, a second magnifier implementation, a factor at or below 1 accepted, an absolute factor that ignores the viewport zoom, or a lens that follows the viewport's interpolation setting wrongly | Integrated browser, after F-202 lands |
| P2-AC3 | Slice intersection: a synthetic folder with axial, sagittal and coronal stacks sharing one Frame of Reference, the toggle on in the axial viewport holds one cut segment per cutting viewport, a fourth viewport that does not cut draws none and the reason names it, dragging a cut scrolls its source and, only when `links.scroll` is on, the active source's targets, double click jumps the target to the cutting frame, and the ref-lines layer is not doubled. The body carries one `source` line per requesting viewport and the reply carries the source cell per result | Browser case reading the line elements, the reasons, the scrolled index and the jumped index, the cut geometry hand-checked against `reference_segment`, plus a Rust case for the multi-source body and reply | Only the outlined source's line, a stale line after a layout change, a line for a refused pair, drag to scroll moving a non-active source, a doubled ref-line, or a reply whose results cannot be attributed to their source | Implementation, then integrated browser, after F-202 lands |
| P2-AC4 | Overlay grid: with the toggle on in a non-parallel viewport, one line per source image of the other visible viewports' series, computed by `reference_segment`, the reply naming each result's source image UID, nothing on a parallel target with the reason named, and the request refused past the declared body cap with the count named | Browser case counting the lines and reading the parallel refusal, plus a Rust case asserting the per-image identity and the cap refusal | Interior division lines, lines on a parallel target, an unbounded request, or a reply that loses which image each line belongs to | Implementation, then integrated browser, after F-202 lands |

### Phase 3

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| P3-AC1 | Eraser: draw a length and a rectangle, click within 10 client px of the rectangle's edge but farther than 10 px from the length, the rectangle is removed and the length stands, and Ctrl+Z restores the rectangle with its measured label | Browser case reading the notes count and the ink before, between and after, plus a unit test on the per-kind near function for the segment and ring cases | A removal keyed on a representative point only, a removal that also takes the farther mark, or an undo that does not restore | Implementation, then integrated browser |
| P3-AC2 | Sculptor: draw a freeform of 5 points, push near its middle vertex: the contour moves to the cursor circle's edge, new points are inserted at no less than minSpacing 1, the other marks stand, and the measured area is the new contour's | Browser case reading the points and the new label, plus unit tests on the push at minSpacing 1 | Moving every vertex, using the single vertex grip, or inserting points closer than minSpacing 1 | Implementation, then integrated browser |
| P3-AC3 | Undo and redo: draw a length, draw a rectangle, move the length's handle, erase the rectangle. Ctrl+Z twice restores the rectangle and the unmoved handle, Ctrl+Shift+Z once re-applies the handle move. The key branch sits after the modal and `typingTarget` guards at 6851 and 6852 and before the modifier guard at 6853, and does nothing while a modal, a draft or a note input is open. Delete, Remove, Load marks, recolour and sculpt each push one entry, and a refused change pushes none | Browser case walking the steps with the records and labels read at each, plus the guard cases | A second store, a redo that re-erases, an entry for a refused change, the modifier guard swallowing the key, or an undo running while a draft is open | Implementation, then integrated browser |
| P3-AC4 | The history cap: 51 committed changes hold exactly 50 entries, the oldest dropped, and undo from the top walks the newest 50 | Browser case over 51 changes reading the undo depth | An unbounded history or a cap other than 50 | Implementation, then integrated browser |
| P3-AC5 | The undo record round-trips every page kind with nothing lost: draw an angle, an ETDRS grid, a spline whose type is changed to BSpline and whose control points are moved, a livewire with three anchors, and a mark on an image with no SOP Instance UID and no (0020,0052), then undo to empty and redo to full. Every kind comes back with its geometry, its colour, its text size, the spline's control points and type and scale, the livewire's anchors and the ETDRS centre, from the records' trees alone, through `putAnnotation` whose frame of reference is the `noteKey` when (0020,0052) is absent | Browser case walking the kinds, reading the restored marks, plus a unit test on the record builder and the extended `groupToMark` | A kind that comes back degraded, a colour or size lost, spline control points lost, a mark refused because the image has no UID or frame of reference, or a second store or sidecar doing the carrying | Implementation, then integrated browser |
| P3-AC6 | Structural-sharing store and flat points have a peak bound measured on50 snapshots of4000-point rings across several images, with margin fixed before approval | node --expose-gc scratch harness on the actual changed store, all existing annotation-state tests remain green | Deep-copy every unchanged record, mutable alias or unmeasured5MB estimate | F-284 design/implementation |

### Shared rows

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| SH-AC1 | The remote frame refuses every new control by name on `#remote-state` while `vp.remoteDisplayed` is true, and the local image and marks are unchanged | Browser case displaying the remote synthetic instance and triggering each new control | A control that draws over the remote canvas, or a refusal that clears the local marks | Integrated browser, after F-202 lands |
| SH-AC2 | No new control opens a device or changes the drawn pipeline: the drawn grey bytes of the synthetic image are identical before and after each new control's placement and removal, and `grep -c "requestAdapter" page.html` stays 0 | The existing readout and aspect browser cases re-run unchanged, plus the grep | A control that re-renders the image through a second path, or a device request from the page | Integrated browser |
| SH-AC3 | Every existing viewer-browser suite passes with its local expectations unchanged, and each phase's suite is registered in `bin/ocelli.sh` under `viewer-browser` beside the others | `bin/ocelli.sh gate viewer-browser`, reading the exit code from the command | A changed local expectation counted as coverage, or an unregistered suite | Integrated browser |
| SH-AC4 | The More matrix F-263 row and the Use book name the delivered controls and the named unavailable ones with their reasons, and the sentence carries no story ID | The More snapshot check and a read of the three documents against the implemented behaviour | An overstated row, a row claiming the segmentation or volume classes, or a story ID in product copy | Integration and docs |
| SH-AC5 | The existing S46 workflows still work on the final tree: measurements, region stats, calibration provenance, marks save and load, key images, conformance checks, links, window, presets and corners | The existing suites named under Tests on the final tree | A regression in an unchanged workflow | Integration |

## Approach

The smallest implementation in the transcribed source, per phase.

**Phase 1.** `measure.rs` gains the four shapes over the existing
`ocelli-geom` functions and the factored `region_samples` walk. The circle
is the world radius with the index-space ellipse radii derived from the
spacing. The spline evaluation is a new `ocelli-geom` function that pads
the ring and calls `spline_point` over segments 1..n, 21 points per
segment giving 21 chords, and the Linear, BSpline and Cardinal types are
the basis matrices beside it. The livewire cost and its 8 connected search
are a new `ocelli-geom` function beside `livewire_path`, sharing the
validation and assembly helpers. `mark-documents.mjs` gains the per-kind
writers and the reader arms. The page gains the six DRAW controls and the
save rows. Fixtures first, then the code they judge.

1. **The livewire cost and search.** The route normalises the held frame's
   modality values to `if upper==lower then (v<=lower ?0:1), otherwise clamp((v-lower)/(upper-lower),0,1)` against
   the bounds the request's window centre, width and function give through
   the HLD 18.2 rules, computes the frame's `gmax` in one pre-pass, then
   over the padded window builds the gradient, the Laplace kernel
   threshold flag and the grey. The kernel and the differences read real
   frame grey across the window edge (S2), so the window's grey buffer
   carries a two-pixel apron, and the reference's border rules, the
   gradient's neighbour copy and the two-pixel Laplace border of 1, apply
   only at the frame edge. The edge arms of `_getDeltaX` and `_getDeltaY`
   are the transcribed ones.
2. **The buffers and the cap (D3).** Per cell of the padded window:

   | Buffer | Type | Bytes |
   |--------|------|-------|
   | `dist`, the accumulated path cost | `f64` | 8 |
   | `parent` | `Option<usize>`, `livewire.rs` 258's type | 16 |
   | `settled` | `bool` | 1 |
   | `grad_mag`, `1 - g/gmax` | `f64` | 8 |
   | the Laplace kernel threshold flag | `u8` | 1 |
   | `grey`, the VOI-normalised value | `f64` | 8 |
   | heap slot, for decrease-key | `u32` | 4 |
   | heap entry, `(f64, u32)`, array pre-sized to the cell count | | 16 |
   | Total | | 62 |

   The two gradient components are not stored: the direction term
   recomputes them per step from `grey`, four subtractions and a square
   root per endpoint. Storing `gradX` and `gradY` instead would be 16 more
   bytes per cell and a lower cap, rejected. The heap is an indexed
   binary heap with one live entry per cell through the u32 slot,
   decrease-key where the reference removes the old entry before pushing
   (106 to 111), so the heap never grows past the cell count and its 16
   bytes per entry are in the total. The cap is
   `62*w*h + 8*((w+4)*(h+4)-w*h) <= 134217728` cells, 134070008 bytes at the1470-square case, inside the
   128 MiB the request may keep (`measure.rs` 32 to 34). The round 2
   review's 42-byte lean layout, without the heap, would allow 3195660
   cells. The largest square padded window under the complete apron-inclusive cap is1470 by1470 =
   2160900 cells, so with the 32 pixel padding the anchors span1406
   columns and rows. A window over the cap is refused before any
   allocation.

**Phase 2.** `link.rs` gains the multi source body and the source cell per
result, the existing one-source bodies keeping their meaning and the page's
existing requests byte-identical. `serve.rs` 3701 becomes the new cap
expression. The page gains the rotate control with the reference's swept
angle law and the 10 degree wheel, the generalised `fitScale`, the placed
lens re-rendered from the image, the slice-intersection toggle with drag to
scroll and double click jump, and the overlay grid toggle over
`reference_segment`. Rejected alternatives, recorded so they stay
rejected: mapping the rotation through `rotationDrag`'s horizontal delta,
which is not the reference's law, and drawing the overlay grid from
`overlayGrid`'s division counts, which the reference's tool does not do.

**Phase 3.** `sculpt.ts` gains the per-kind near function beside
`eraseNearest`. The push sculptor lives beside `sculptVertex` and is
distinct from it. The page migrates its mark state onto the F-095 store,
one record per image whose tree is the save path's own container of that
image's groups plus the locally coded items of D6, the cap at 50, and the
key branch at 6852 to 6853. Rejected alternatives, recorded so they stay
rejected: keeping round 1's per-image snapshot stacks, a second store the
lead ruled out, encoding the colour in the Tracking Identifier, which
would change the written documents' TI and the reader's kind slice for a
display-only field, and a full-note sidecar, ruled out by D6.

## Dependencies, write ownership and resources

The operator split is now allocated: F-263 phase1,6w in S48, F-283 phase2,5w
in S49, F-284 phase3,3w in S49. F-264 adds F-284 as a dependency for visible
undo. S49's previous31w plus these8w is39w. F-211 already delivered angle,
Cobb, bidirectional, arrow, probe, region stats, handles and the measurement
list. It is not a calibration-only baseline. F-093's3w sculptor/eraser
library is the phase3 comparison. The total14w provisional estimate stays,
now split6/5/3, subject to measured execution rather than a calendar promise.

Each story has a standalone write set. Phase1 includes geom measure and
livewire modules/tests/lib.rs, core marks.ts/marks.test.ts diagonal ETDRS
spokes, viewer measure.rs/page.html/mark-documents.mjs and its declaration
and tests, browser marks tests, README,Use,More and lld annotations/pixel
geometry/series-open documentation as applicable. Phase2 includes link.rs,
page.html,magnify module/tests, link/browser cases, README,Use,More and lld
viewport/series-open. Phase3 includes sculpt.ts/tests, annotation-state.ts
and tests, mark-documents.mjs/declaration/tests, page.html and browser undo
cases, README,Use,More and lld annotations/public-api. Re-read the complete
per-phase detailed write set before approval, never assume a sibling's set.

Phase2 multi-source /link computes reference_segment only against each
target's shown plane, not every source slice times every target slice.
Phase3 uses one undo record per image,id=noteKey. The Frame of Reference key
may be shared across series, but does not merge images into one undo record.
The in-memory builder lives in mark-documents.mjs. Keep unrounded f64 points,
no pair()/Math.fround on that record path. Omit IMAGE child when SOP UID is
absent for the in-memory record only, route around contentTree's IMAGE
requirement without weakening saved-document validation. Build angle and
ETDRS in-memory groups explicitly. Circle and probe are TID1501 groups and
each INFERRED FROM SCOORD carries a TID320 SELECTED FROM IMAGE child.
groupToMark gains circle and probe. The private99OCELLI mark coding stays
separate from sr.ts's existing non-99 OCELLI provenance designator.


Declared dependencies. F-245 is integrated at `ac962c64` (`git log
--format="%h %s" -1 ac962c64`, run this session), carried in S47 with AC8
owed after a non-idle acquisition, which touches none of this story's
rows. F-211 and F-215 are `done` in `docs/sprints/BACKLOG.md` at lines 357
and 361. F-202 is approved and not built, its plan is
`.claude/plans/F-202-design.md`. What waits on F-202: the remote refusal
rows of every phase, phase 2's rotation and lens, and any sentence that
rides `#remote-state`. Phases 1 and 3 may start without F-202 under the
lead's round 1 ruling, but the round 2 claim that they touch none of
F-202's page.html regions is withdrawn (S7): phase 1 extends `renderInk`
(5948) with the new kinds, phase 3 adds the undo branch to `onKey` (6824),
and both are regions F-202's plan claims. Whichever story lands second
re-reads those regions and merges by the workflow's three-way rule.
F-280 lands after this story wherever they touch the same lines
(`F-280-design.md` 20, 22 and 327). If F-202 has not landed when a phase
that needs it starts, its dependent rows are recorded as implementation
missing and named, not silently skipped.

Source-level dependencies. Phase 1 depends on `ocelli-geom`'s existing
functions and the factored walk. The page controls depend on
`@ocelli/core`'s exports through `loadLibrary()`, which answers null
without the built package, so every control that needs the library reads
unavailable by name, the F-213 pattern. Phase 2's toggles depend on the
link route's planes. Phase 3 depends on the F-095 store's exports at
`index.ts` 246 to 250 and on phase 1's kinds for the record builders.

### Authoritative F-263 phase1 write set

crates/ocelli-geom/src/measure.rs and the livewire module, their test files,
and crates/ocelli-geom/src/lib.rs. packages/core/src/marks.ts and marks.test.ts.
examples/folder-viewer/src/measure.rs, lib.rs, page.html, mark-documents.mjs,
its declaration and tests. The phase1 browser marks/tool fixture suite and
its bin/ocelli.sh registration and description. README.md,use.html,more.html
and the existing lld measurement/annotation/public-api sections identified
by phase1. Delivery ledgers remain coordinator-owned at completion.
No link.rs, advanced lens, annotation-state store or sculpt.ts edits belong
to this phase. If a concrete phase1 provider needs a new path, amend and
independently review this set before implementation.

### Historical all-phase union, F-283/F-284 future planning

1. `examples/folder-viewer/src/measure.rs`, the four shapes and their
   bodies
2. `examples/folder-viewer/tests/measure.rs`, the fixtures
3. `crates/ocelli-geom/src/measure.rs`, the spline evaluation and types
4. `crates/ocelli-geom/src/livewire.rs`, the reference cost and the 8
   connected search, and the crate's tests
5. `examples/folder-viewer/src/lib.rs`, the synthetic builders the new
   fixtures reuse, if the existing ones do not cover the shapes
6. `examples/folder-viewer/src/link.rs`, the multi source body and reply
7. `examples/folder-viewer/src/serve.rs`, the new `LINK_BODY_CAP`
   expression and the multi-source dispatch, unconditional in this set
   (D8)
8. `examples/folder-viewer/src/page.html`, all three phases' controls,
   sentences, records and wiring
9. `examples/folder-viewer/src/mark-documents.mjs` and `.d.mts`, the
   extended kinds, and `examples/folder-viewer/src/mark-documents.test.ts`
10. `packages/core/src/sculpt.ts` and `packages/core/src/sculpt.test.ts`,
    the near function and the push
11. `packages/core/src/marks.ts` and `packages/core/src/marks.test.ts`,
    the ETDRS radii and the diagonal spokes of D6
12. `packages/core/src/annotation-state.ts` and
    `packages/core/src/annotation-state.test.ts`, the cap and the record
    builder
13. `packages/core/src/index.ts`, new exports if any
14. `examples/folder-viewer/tests/preview.rs`, the page pins and the
    multi-source link cases beside the existing link cases
15. `examples/folder-viewer/tests/browser/tools.mjs`, new, the browser
    suites per phase
16. `bin/ocelli.sh`, the suite registrations
17. `README.md`, `examples/folder-viewer/src/use.html` and
    `examples/folder-viewer/src/more.html`
18. `docs/lld/geometry.md`, `docs/lld/public-api.md`,
    `docs/lld/feature-availability.md` and `docs/lld/README.md`

### Files that cannot have concurrent writers

`page.html` is this sprint's contested file. Measured this session by
grep over the S48 plans, F-273 excluded by name: F-202, F-248, F-250,
F-263, F-265, F-274, F-275, F-279 and F-280 each write it. F-249 writes
`decode-worker.js` and F-247 writes `crates/ocelli-wasm/src/remote.rs`,
neither writes page.html, measured this session from their write sets.
`tests/preview.rs` is written by F-202, F-250, F-274, F-277, F-279 and
F-280, the last added by F-280's D4. F-248 also writes `src/measure.rs`,
`tests/measure.rs` and `serve.rs`, and F-279 writes `src/measure.rs` for
`region_extent` (`F-279-design.md` 689 and 775, D9), so F-263 serialises
after F-248 and F-279 and never holds those files across their windows.
F-280 lands after F-263 on page.html and takes `tests/preview.rs` last
(`F-280-design.md` 327 and its D4). The sprint's serial order is one
writer at a time on every contested file. `crates/ocelli-geom`,
`mark-documents.mjs` and `packages/core/src/sculpt.ts` are this story's
alone in S48.

### Exclusive resources

The `viewer-browser` gate runs headless Chromium and is serial, one suite
at a time. The corpus and oracle gates are untouched by this story, which
opens no device and adds no pixel-pipeline stage. No GPU time is needed.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check
ocelli-folder-viewer`, `bin/ocelli.sh test ocelli-folder-viewer`,
`bin/ocelli.sh clippy ocelli-folder-viewer`, `bin/ocelli.sh check
ocelli-geom` and its test and clippy for phase 1's library work,
`npm run test` for the core cases and `mark-documents.test.ts`, and
`bin/ocelli.sh gate viewer-browser` for the browser suites, reading every
exit code from the command itself. The final required profile is the
feature profile on the final staged tree, then the sprint profile at close
under the current workflow. Each phase closes with its own review and
integration before the next starts, and the shared rows run at the final
integration. Reused evidence: the existing link, marks, measure and
corners suites hold the unchanged behaviours, and SH-AC2's no-device claim
reuses the aspect and readout cases rather than inventing a new
instrument. No new benchmark axis is claimed, because no hot path changes:
the new work is request-scoped and event-scoped page state, and HLD
section 26's rule asks for measurement before optimisation, not for a
speculative axis. P1-AC14's latency figure is the one performance claim,
with its workload, build and sample rule named in the row. A final plan,
provider or sentence change invalidates the affected rows' evidence. A
missing browser observation stays open and named, never passed as green.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The new controls write request-scoped and
  event-scoped state, pre-sized per request, the livewire window is
  pre-sized from the D3 cap, and the ink layers are cleared and refilled
  from the records, the existing pattern
- unsafe: none
- Tier A (WebGPU): n/a. The page opens no device for any new control, the
  grey image path stays the CPU preview, and `requestAdapter` count stays
  0, which SH-AC2 holds
- Tier B (WebGL2): n/a, the same reason
- Tier C (CPU): full. Every new number is computed in the local process or
  in the shell's library functions over values the local process already
  serves, which is the tier the folder viewer resolves today

All three rows are required and answered. The remote frame's refusal of
the new controls is the F-202 boundary standing, not a tier answer.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | The four new measure shapes against hand-computed values, each citing PS3.3 10.7.1.3 for the spacing order, C.11.1 for the modality values, C.7.5.1.1.2 for padding left out, 10.7.1.1 for the imager and magnification routes, and the F-073, F-076, F-077 and F-078 local rules for the shape arithmetic | `examples/folder-viewer/tests/measure.rs`, `crates/ocelli-geom` tests |
| unit | The per-kind near function's refusals and tie rules, the push sculptor's minSpacing, the ETDRS radii and diagonal spokes, the annotation-state cap and record builder, the annotation-state pair's unchanged contract | `packages/core/src/sculpt.test.ts`, `packages/core/src/marks.test.ts`, `packages/core/src/annotation-state.test.ts` |
| contract | The round trips per saved kind against the C.18.6 arrays and the dcmjs shapes, the multi-source link body and reply, the page pins for buttons, sentences, keys and refusals | `examples/folder-viewer/src/mark-documents.test.ts`, `examples/folder-viewer/tests/preview.rs` |
| browser | Every AC's browser half in the registered suites, with the mutation controls named per row | `examples/folder-viewer/tests/browser/tools.mjs` |
| mutation | One constant per shape mutated and returned red: the circle's index radii, the height's row span, the spline's 21 chords, the livewire's 0.43 weights, the ETDRS radii, the eraser's 10 px radius, the sculptor's minSpacing, the advanced factor's greater-than-1 rule, the grid's parallel refusal, the undo cap | The same files, recorded in the acceptance execution record |

## Parity surface covered

`docs/hld/B-parity-surface.md`, the Tool classes row, partial. The
delivered controls and dispositions follow. Every name exported from
`@cornerstonejs/tools` 5.8.2 `tools/index.js` line 67, 64 tool classes
plus the three base classes and the two non-class exports, and every
library stub in the tree:

| Name | Disposition |
|------|-------------|
| CircleROITool | built here, Phase 1 |
| HeightTool | built here, Phase 1, with the axial and coronal divergence named |
| SplineROITool | built here, Phase 1, with the Linear, BSpline and Cardinal types |
| LivewireContourTool | built here, Phase 1, measurement region form |
| ETDRSGridTool | built here, Phase 1, the tree's 0.5 to 3 mm radii |
| DragProbeTool | built here, Phase 1 |
| AngleTool | control landed, its saved kind refused here pending the code question |
| CobbAngleTool | control landed, its saved kind built here, Phase 1 |
| BidirectionalTool | control landed, its saved kind built here, Phase 1, two NUMs |
| ProbeTool | control landed, its saved kind built here, Phase 1, the Center NUM |
| ArrowAnnotateTool | control landed, its saved kind built here, Phase 1 |
| LengthTool, RectangleROITool, EllipticalROITool, PlanarFreehandROITool | landed controls, `page.html` 997, F-215 and F-211 |
| LabelTool | covered by the page's text mark, F-215 |
| KeyImageTool | landed, F-215's key images |
| MagnifyTool | covered by the page's magnifier, `page.html` 1088 |
| ScaleOverlayTool | covered by the page's scale bar, the preview reply's source and mm |
| OrientationMarkerTool | covered by the page's corner letters, `page.html` 1089 |
| PlanarRotateTool | built here, Phase 2 |
| AdvancedMagnifyTool | built here, Phase 2 |
| SliceIntersectionTool | built here, Phase 2, with `rotatable`, `showIntermediateLines` and `showBoundaryLines` not built (N6) |
| OverlayGridTool | built here, Phase 2 |
| AnnotationEraserTool, exported as EraserTool | built here, Phase 3 |
| SculptorTool | built here, Phase 3 |
| PanTool, ZoomTool, StackScrollTool, WindowLevelTool, WindowLevelRegionTool | landed NAV controls, `page.html` 1016 |
| CrosshairsTool, WorldCrosshairTool, ReferenceCursors, ReferenceLinesTool | F-252, S49, the page's reference lines are F-209's |
| MIPJumpToClickTool, TrackballRotateTool, VolumeRotateTool, VolumeCroppingTool, VolumeCroppingControlTool, OrientationControllerTool | F-203, F-255 and F-256, S49 and S50 |
| BrushTool, RectangleScissorsTool, CircleScissorsTool, SphereScissorsTool, RectangleROIThresholdTool, RectangleROIStartEndThresholdTool, CircleROIStartEndThresholdTool, SplineContourSegmentationTool, PlanarFreehandContourSegmentationTool, LivewireContourSegmentationTool, RegionSegmentTool, RegionSegmentPlusTool, ClickSegmentTool, WholeBodySegmentTool, SegmentSelectTool, SegmentBidirectionalTool, SegmentLabelTool, LabelMapEditWithContourTool, PaintFillTool, SegmentationIntersectionTool | F-251 and F-264, S49 |
| UltrasoundDirectionalTool | named gap, needs the probe value units route an ultrasound workflow owns |
| UltrasoundPleuraBLineTool | named gap, needs the same ultrasound workflow |
| BaseTool, AnnotationTool, AnnotationDisplayTool, LabelmapBaseTool | base classes, not user-facing tools (N7) |
| measurementTargetFilters, strategies | not classes |
| VideoRedactionTool | exported from the package root, not from tools/index.js, named gap, the export path is F-258's |

Library stubs in the tree:

| Name | Disposition |
|------|-------------|
| `etdrsMarks` and `etdrsRegion`, marks.ts | used here, Phase 1, spokes moved to the diagonals per the round1 spokes ruling |
| `spline_point`, ocelli-geom measure.rs | used here, Phase 1, the closed wrapper is new |
| the advanced arm of `magnifyCircle`, magnify.ts | used here, Phase 2, the refusal is tested through it |
| `sculptVertex`, sculpt.ts | stays, the single vertex grip beside the Phase 3 push |
| `eraseNearest`, sculpt.ts | not used by the eraser, named gap, keeps its contract, the per-kind client-space test is new |
| `overlayGrid`, intersection.ts | not used, the equal-division grid is dropped per D8, named gap |
| `sliceIntersection`, intersection.ts | not used, the cuts come from `reference_segment`, named gap |
| `segmentationIntersection`, intersection.ts | not used, F-251 and F-264's |
| `rotationDrag`, orientation.ts | not the rotate drag law, the reference's swept angle is used, named gap, keeps its F-069 contract |
| `livewire_path`, ocelli-geom livewire.rs | keeps its F-077 per-pixel 4-connected contract, the route's 8-connected step-cost search is a sibling, named |
| `mipIndex`, sculpt.ts | not used, F-203's MIP jump |
| `cropPlanes`, `cropDrag`, crop.ts | not used, F-256's |
| `undoAnnotation`, `redoAnnotation`, `putAnnotation`, annotation-state.ts | used here, Phase 3 |

## Deviations

None. The D-11 pin to 5.8.2 stands, and the plan's divergences from the
reference, the ETDRS radii, the plain angle's refusal, the spline and
livewire measurement regions, the placed lens's canvas form, the
one-group bidirectional reading, the height's row span on an axial image,
and the `gmax == 0` rule, are recorded above with their reasons and are
within the floor rule rather than departures from the HLD. No D-NN row is
created.

## LLD impact

`docs/lld/geometry.md`, the four measure shapes, the spline types and
their areas, the livewire cost, buffers and cap, and the multi-source link
reply. `docs/lld/public-api.md`, the near function and the push signature,
the annotation-state cap and the record builder. 
`docs/lld/feature-availability.md`, the delivered controls and the named
unavailable ones. `docs/lld/README.md`, the contributor and index rows.
Each follows the existing contributor and date process.

## User-facing documentation impact

`README.md`, "Start the local series viewer": the tools step names the new
controls, the save step names the newly saved kinds and the refused angle,
and the rotate step names the continuous rotation and the one-to-one
refusal. `examples/folder-viewer/src/use.html`: the measurement chapter
gains the circle, height, spline and livewire entries with their
hand-computed rules, the documents chapter gains the extended kinds, and
the keys chapter states that the new buttons have no key until OQ3 is
answered. `examples/folder-viewer/src/more.html`: the F-263 row moves to
the delivered state and names the unavailable classes with their reasons.
No story ID appears in any of the three.

## Open questions

None for reduced F-263 phase1. The selected plain-angle save is a named
refusal until a citable code exists, no data-key is added, ETDRS laterality
is L:+x/R:-x, and the operator approved the6/5/3 split. Original alternatives
below are historical rationale, not active recommendations. F-284's measured
undo-memory design still requires its own review before that future story.


1. **The plain angle's measurement code.** No citable code exists this
   session: dcmjs's own Angle rides the Cobb code at 22255, which S5
   forbids copying, pydicom is not installed, no dictionary crate carries
   one, and the dicom-expert skill carries no measurement library. The
   save refuses the angle kind by name until answered. Options: (a) the
   coordinator supplies a cited SCT or DCM code and its source, (b) the
   angle stays refused and the not-saved sentence keeps naming it.
   Recommendation: (a), with the source recorded in the test comment.
   Affects P1-AC8. Deferral cost: the angle's save stays named-refused.
   Owner: the coordinator.
2. **The probe's saved value.** Closed by D7. The round 2 premise that
   dcmjs's Probe writes no NUM was false: `Point$1` writes the Center NUM
   (18031 to 18075, wired at 24212). The reference shape is the
   recommendation over the round 2 option (b), Mean 373098007, because
   Mean is a region statistic and a one-sample Mean stretches the code's
   meaning, and the floor rule prefers the reference's own shape. The
   live modality value stays display-only, exactly as the reference's
   probe does. No owner action is needed.
3. **Keys for the new controls.** All letters and digits are bound, the
   digits 1 to 9 through `chooseRow` at `page.html` 6877. Options: (a) no
   `data-key` on the new buttons, the Link viewports precedent, (b) free
   letters from the operator by reassignment, (c) the unbound keys `,`
   `.` `/` `;` `'` and backtick. Recommendation: (a) for this story, with
   (c) the cheapest deliberate option if the operator wants keys.
   Affects the page pins and the Use book's keys chapter. Deferral cost:
   none, the buttons are reachable by click either way. Owner: the
   coordinator.
4. **The ETDRS laterality mapping.** `temporalIsPositiveX` from Image
   Laterality (0020,0062) needs a side convention. Options: (a) L maps
   temporal to positive x and R to negative, the face-on fundus display
   convention, (b) the inverse, (c) refuse the horizontal names entirely.
   Recommendation: (a), a one-line constant the reviewer can flip.
   Affects P1-AC5. Deferral cost: the horizontal readout names stay
   refused. Owner: the coordinator.
5. **The private coding scheme for the undo record.** The plan answers it
   (D6): TID 1410 and TID 1501 are Extensible and PS3.16 Section 8
   permits the designator `99OCELLI`, both cited in the transcription.
   If the coordinator rejects a private scheme inside the in-memory tree,
   the only remaining option within the ruling is to drop the local
   items and name what the record loses, which is the round 2 behaviour
   the ruling replaced. Affects P3-AC5. Owner: the coordinator, on
   approval of this plan.
6. **Slab thickness in slice intersection.** Closed by S8, citing the
   round 1 S4 ruling: the reference's tool has slab controls
   (`SliceIntersectionTool.js` 31) and the page's CPU preview has no slab
   blending to drive them, so the gap is named in the More row with that
   reason. Affects P2-AC3. Deferral cost: none, the row names it.
7. **The split of F-263.** The estimate is 14w against a 6w row. Options:
   (a) split into three stories with phase 1 kept as F-263, phase 2 and
   phase 3 as new rows scheduled in S49, each keeping this plan's phase
   section as its scope and its AC rows as its acceptance inventory, and
   F-264's dependency cell updated to name the row that delivers what
   segmentation editing needs, (b) keep one story across sprints, F-263
   carried from S48 with a reason, (c) reduce scope by naming floor
   items, the advanced lens and the overlay grid being the cheapest to
   name, as gaps. Recommendation: (a). Cost: three rows and three
   reviews instead of one, the backlog, allocation and F-264 dependency
   edits, and the shared rows SH-AC1 to SH-AC5 run at the final
   integration only. Option (b)'s cost is a carried row across two
   sprints and a 14w story in one review. Option (c)'s cost is a named
   floor gap against the parity rule. Owner: the operator.

## Self-review

Recorded after this plan was written in
`.claude/scratch/F-263-self-review-7.md` and following, each cycle
re-running the changed facts and checking every AC row against its named
wrong implementation.

## Phase 1 close, 2026-11-20

The operator ruled on 2026-11-20 that phase 1 closes with four rows named
open and carried to S49's F-283. They are P1-AC5, P1-AC8, D9 and the Windows
and Linux spline delete chord. The chord stays a pinned row until a run on a
host other than macOS observes Ctrl click deleting a control point, because
every phase 1 browser run so far was on macOS, where the chord is Cmd click.
Nothing in phase 1 claims those four rows. The withheld bidirectional ruling
stands: no group is written, the mark is counted unsaved and the save
sentence names the gate. The open items the phase 1 implementation review
amendment already records still stand beside these four, the P1-AC14
latency deferral, P1-AC4's unrun LivewireScissors comparison and the
SIGMOID browser half. Correction, 2026-11-23: the P1-AC4 LivewireScissors
comparison was run and recorded in docs/lld/geometry.md, and the queue and
snap divergence stays named, D14, not measured, per
.claude/reviews/F-263-phase1-independent-pass-3.md line 53.
