# F-283 design review, pass 1

- Plan: `.claude/plans/F-283-design.md`, 587 lines, read whole
- sha256: `c1d5f434768d422f09481ee2512853bb2075b1acea332eb436cc4965f795df1d`
- Tree: branch `sprint/s49`, base `410a747f`, `examples/folder-viewer/src/page.html` 13,649 lines
- Reference: `tools/oracle/node_modules/@cornerstonejs/tools` version 5.8.2, read at `dist/esm/tools`
- Reviewer: independent adversarial design review, read only

## Lead ruling 1, the plain magnifier claim

Confirmed. `updateMag`'s general branch at page.html 9985-9990 does
`context.rotate(vp.rotation * Math.PI / 180)`, then the flips, then
`context.scale(power * shownX, power * shownY)` with `shownX = vp.scale *
vp.aspectX` and `shownY = vp.scale * vp.aspectY` (9941-9942), then
`drawImage(source, -point.x, -point.y)`. No branch tests the angle, so any
rotation is followed. The point comes from `clientToImage` (9667-9682),
which inverts `-vp.rotation` with `Math.cos` and `Math.sin` at any angle and
divides by the same aspect terms, so the copy is centred on the right stored
point. Only the one-to-one branch (9945-9984) keys on `rotation === 90`,
`180` and `270`, and the story's own exit guard keeps that branch out of
reach at a non-quadrant angle. The obsolete refusal clause can be deleted as
the ruling says. Finding S3 records that the row has not yet been rewritten.

## Findings

### D1. Defect. The fitScale fixture is the wrong input, the wrong API and one ULP off

Plan lines 140-147, 341 (AC1), 488.

Evidence executed:

- `fitScale` (page.html 7528-7536) multiplies `vp.imageWidth * vp.aspectX`
  by `vp.imageHeight * vp.aspectY` and returns a scale, not extents.
- `greyAspect` (5521-5525) gives `x = column / least`, `y = row / least`.
  The synthetic (`src/synthetic.rs` 4, 43) has Pixel Spacing `0.7\0.5`,
  so `aspectX = 1` and `aspectY = 1.4`, and fitScale sees 128 by 134.4.
  The 91 by 96 pair is `oneToOneExtents`' device grid (7579-7583), which
  divides by `aspectY`. fitScale never receives it, so "fit extents for the
  synthetic's aspect-corrected picture, oneToOneExtents' 91 by 96" is false.
- In node, `91*Math.cos(30*Math.PI/180) + 96*Math.sin(...)` gives
  `126.80831174438393`, and `126.80831174438392 === 126.80831174438393` is
  `false`. The plan's literal is the real-number value rounded to 17
  digits, not the double the page computes. `128.63843876330611` and
  `128.6384387633061` are the same double. AC1 pins the first pair with no
  tolerance, so a correct implementation fails it.
- The carried P2-AC1 named a `rotatedExtents` helper. The plan dropped the
  name, so AC1 now asks `fitScale` for values it cannot return.
- The anisotropic pair holds: `128*c + 96*1.4*s` is `178.05125168440813` at
  30 degrees and `178.05125168440816` at 210, both within the 1e-12 stated.
- The fixture cites PS3.3 C.7.6.2.1.1. The arithmetic is the Pixel Spacing
  order, PS3.3 10.7.1.3, which the page's own comment at 7577 cites.

Fix: name a pure helper, for example `rotatedExtents(width, height,
degrees)`, that fitScale calls. Make the synthetic fixture 128 by 134.4
(`96 * 1.4`), expected `178.05125168440813` by `180.39381426862855` within
1e-12, citing PS3.3 10.7.1.3 for Pixel Spacing element 0 being the row
spacing that scales the vertical extent. Keep 91 by 96 only as a plain
formula case, with `126.80831174438393` by `128.6384387633061` or a 1e-12
tolerance, and remove the claim that fitScale sees it.

### D2. Defect. The rotation provider is false and the plan re-derives Rust geometry in JavaScript

Plan lines 280-281, 136-140, 431-433.

Evidence executed:

- The consumer map names `View::set_rotation` (crates/ocelli-viewport/src/view.rs
  145-148) and `Parsed::Rotate` (commands.rs 644) as the concrete provider.
  `grep` over `examples/folder-viewer/src/*.rs` finds no caller of
  `set_rotation` or the command parser. The local page never reaches them.
  The only Rust rotation the page reaches is the remote path through
  `remoteViewAction(vp, "rotate")` (page.html 4204), which this story refuses.
- `View::physical_bounds` (view.rs 386-401) already computes the
  axis-aligned bounds of the rotated image at any angle, and `View::fit`
  (184-194) takes its scale from them. The plan's general-angle box in
  fitScale is a second copy of that arithmetic, and it is not presented as
  reuse of a page-side provider.

Fix: rewrite the row to name the real local providers, `vp.rotation`,
the stage transform at 7785, `clientToImage` and `imageToClient`
(9667-9696). For the general-angle fit, either take it from Rust or state
that it extends the existing page-side `fitScale` and add a cross-check case
asserting the page helper equals `View::fit`'s bounds for the same columns,
rows, spacing and angle at 0, 30, 90 and 210 degrees.

### D3. Defect. The lens fixture contradicts itself and the synthetic

Plan lines 183-189 (Scope item 2), 342 (AC2), 489 (Tests).

Evidence executed, from `src/synthetic.rs` 73-90: the ring is
`36 <= dx*dx + dy*dy <= 144` about (64, 48), the lungs are ellipses about
(46, 48) and (82, 48) with radii 8 by 12, the body is 40 HU elsewhere inside
the outer ellipse. Hand computation at factor 2, scale 1, centre (64, 48):
offset +24 samples +12, column 76, `144`, ring 700 HU. Offsets +26 to +52
sample columns 77 to 90, inside the lung at 82 plus or minus 8, -800 HU.

- AC2 states exactly this and is right.
- Scope item 2 puts the centre at (76, 48) and says offset +26 outward
  samples the body's 40 HU. From (76, 48), +26 samples column 89, lung.
- The Tests row keeps centre (64, 48) but says +26 to +52 sample the 40 HU
  body. That is wrong.
- The lens samples `vp.grey`, the windowed bytes, so the observable is a
  grey byte, not HU. Under the file window centre 40, width 400 `LINEAR`
  (PS3.3 C.11.2.1.2.1), 700 HU is above `c - 0.5 + (w - 1) / 2 = 239` and
  draws 255, and -800 HU is at or below `c - 0.5 - (w - 1) / 2 = -160` and
  draws 0. Neither byte is named.
- "Odd +25 uses the declared nearest centre rule at image +12.5" declares
  no rule. 12.5 is the tie between column 76 (ring) and 77 (lung), so the
  test has no expected value.

Fix: one fixture everywhere, centre (64, 48), +24 to column 76 grey 255,
+26 to +52 to columns 77 to 90 grey 0, citing PS3.3 C.11.2.1.2.1 for the
bytes. Declare the tie rule, for example floor of `offset / 2 + 0.5`, and
give +25's column and byte.

### D4. Defect. The sampling rule ignores rotation, flip and pixel aspect

Plan lines 175-178, 377-381.

Evidence executed: the rule is "offset `d` samples the image point at
offset `d / (scale * factor)`". The existing magnifier scales by
`vp.scale * vp.aspectX` and `vp.scale * vp.aspectY` separately (9941-9942)
and turns by `vp.rotation` (9986). The synthetic's `aspectY` is 1.4, so a
vertical lens offset under this rule lands 1.4 times too far, and at
30 degrees a horizontal lens offset samples along the stored row instead of
the rotated one. The scope says the lens is the tool that "samples from the
image's own bytes at any angle". The rule also mixes device pixels with
`vp.scale`, which is CSS pixels per stored pixel, so at device pixel ratio 2
the fixture's +24 means 12 CSS pixels. "Viewport scale 1" is not a state the
fit layout reaches without a named zoom step.

Fix: map each lens pixel's CSS offset through `clientToImage`'s inverse
rotation, flip and per-axis `vp.scale * vp.aspectX` and `vp.scale *
vp.aspectY`, then divide by the factor about the centre's image point.
State the rule in CSS pixels with the device ratio applied once, name how
the fixture reaches scale 1, and add a fixture row at 30 degrees and one on
the anisotropic axis citing PS3.3 10.7.1.3.

### D5. Defect. Linear lens sampling is a second, quietly different interpolation

Plan lines 178-182, 377-381.

Evidence executed: F-246's map (`.claude/plans/F-246-design.md` 378)
blends in Rust through the F-194 kernel, "Apply LUT before blending,
ramp/round once after blending", and its fixture rejects "corners rounded
to bytes first, then blended". The plan's linear lens sets
`imageSmoothingEnabled` over `vp.grey`, which blends already windowed and
rounded bytes in the browser. That is the order F-246 rejects, in a second
implementation, and it would differ from the viewport's own linear image
without saying so. F-246 also says the magnifier "enlarges the currently
presented result", which this lens does not.

Fix: in linear mode, either sample from F-246's Rust provider for the lens
region, or report linear as unavailable in the lens with a named sentence
and sample nearest. Add a row that rejects browser smoothing over `vp.grey`.

### D6. Defect. Per-viewport toggles placed in NAV become one exclusive global tool

Plan lines 190, 205, 393-395, 299.

Evidence executed: `NAV` (1179) holds exclusive tool modes chosen through
`setTool` (5063), and `syncToolButtons` (5097-5102) marks a button active
only when `name === tool`. A per-viewport toggle added to `NAV` deselects
the current tool when clicked and shows active only while it is the tool,
so it cannot be "on in the axial viewport" while the user scrolls with
another tool. The state table also names `tool-magnify-advanced` (299),
while Scope says the existing `#toggle-mag` gains an arm (164).

Fix: keep `tool-rotate-planar` in `NAV`. Make slice intersection and
overlay grid per-viewport state (`vp.sliceInter`, `vp.overlayGrid`) with
their own buttons synced from the active viewport, outside `TOOLS`. Name
one control and id for the advanced lens and say whether it is a tool or a
mode of `#toggle-mag`.

### D7. Defect. The count-named cap refusal cannot come from the cited path

Plan lines 208, 227-228, 304, 344 (AC4), 490.

Evidence executed: serve.rs 3578-3582 refuses from the declared length with
the fixed text "the link request is too large" before reading the body, so
no count exists there to name. `LINK_BODY_CAP` bounds bytes only. A body of
short UIDs and short tokens can carry more than `LINK_SOURCES` source lines
and stay under the byte cap, and nothing in the plan refuses that.

Fix: the page counts source lines before sending and refuses past
`LINK_SOURCES` with the count in its sentence, the constant pinned by a
`tests/preview.rs` case against the Rust value. `parse` refuses more than
`LINK_SOURCES` source lines. The declared-length refusal stays the
backstop with its existing text. AC4 names which surface shows the count.

### D8. Defect. Slice intersection has no hand-computed geometry

Plan lines 343 (AC3), 455-456, 490.

Evidence executed: AC3 checks the cut "hand-checked against
`reference_segment`", which takes the expected value from the
implementation, and no segment value appears anywhere in the plan. The
project rules need a hand-computed geometry fixture with its DICOM section.

Fix: add one, for example target axial 128 by 96, IPP (0, 0, 0), IOP
`1\0\0\0\1\0`, Pixel Spacing `0.7\0.5`. Source sagittal at x = 32, IPP
(32, 0, 50), IOP `0\1\0\0\0\-1`, 96 columns at column spacing 0.5 and 128
rows at row spacing 0.7. The left and right edges are cut, PS3.3
C.7.6.2.1.1, at (32, 0, 0) and (32, 47.5, 0). In target index space, PS3.3
10.7.1.3, Pixel Spacing element 1 (0.5) divides x to give column 64, and
element 0 (0.7) divides y to give rows 0 and `47.5 / 0.7 =
67.857142857142857`. The segment is (64, 0) to (64, 67.857142857142857),
asserted within a stated tolerance in the Rust case and on the page.

### D9. Defect. The F-280 write order is stale

Plan lines 239-241, 418-420.

Evidence executed: `docs/sprints/BACKLOG.md` 406 shows F-280 `done` in S48,
and commit `f912e47f` completed it. "F-283's page.html window closes before
F-280's opens" orders against a story that has already landed.

Fix: delete the F-280 order. Name the S49 page.html writers this story
actually orders against: F-202 (in progress), F-246, F-203 and F-252.

### S1. Smell. The multi-source grammar and reply are not specified

Plan lines 192-194, 214-223, 383-385.

Evidence executed: today's source line is `source <uid> <token>` with no
cell (link.rs 241-246), so the reply cannot carry "the source cell" unless
the line gains one, which changes `LINK_SOURCE_LINE_MAX = 369`. "One request
answers every ordered pair" makes the active cell a target too, but
`LINK_TARGETS = CELLS - 1` (serve.rs 4560) assumes it never is. Each target
line carries one scroll flag, and `closest_coplanar` would answer per source,
so "only the active source scrolls targets" has no wire form. The existing
reference-line request and the new requests share `linkState.ticket`, so
whichever is sent second drops the first one's reply (13460).
`linkWanted` (13387-13389) sends nothing unless `links.scroll` or
`showReference` holds.

Fix: write the grown grammar character by character, including source cell
or index, self-pair exclusion, which source's scroll answer applies, the
reply shape, and the recomputed cap terms. Say whether the toggles ride the
existing request or have their own ticket, and add the toggles to
`linkWanted`.

### S2. Smell. Behaviour in an F-203 MPR cell is undefined for all four controls

Plan, no row anywhere.

Evidence executed: F-203's lead rulings for design pass 1
(F-203-design.md 709-749, D5) make F-209 links refuse by name in an MPR
cell, which covers slice intersection and overlay grid as designed here.
The lens samples `vp.grey`, and an MPR cell's grey source is undefined.
Planar rotate on an MPR cell has no row. F-203's ruling 3 (697) gives "free
rotation by dragging a crosshair" to F-252 and F-283, while F-252 excludes
rotation handles (F-252-design.md 199, 375) and this plan excludes
crosshairs (248) and rotatable cut lines (199). Nobody owns it.

Fix: add a state row per control on an MPR cell, refusing by name where
F-203 refuses `/link`. Raise the orphaned crosshair rotation with the lead
and name its owner in the non-goals.

### S3. Smell. The binding lead rulings are not carried into the body

Plan lines 342, 350, 352, 353, 229-233, 540-567.

Evidence executed: AC2 still defers to "Open question 2", which is the
laterality question, since the magnifier one is question 1, and has no
assertion of the general branch under a non-quadrant rotation as ruling 1
requires. AC10 names only (0020,0062), while ruling 2 adds (0020,0060)
second and a Rust inspect field. AC12 keeps the coordinator as owner,
although ruling 2 makes the fixture synthetic and built in the test. AC13
still needs "a non-macOS host", while ruling 3 names the first CI Linux
viewer-browser run and leaves Windows open. The Files item lacks the inspect
provider's Rust file, the mark document files for AC11's Cobb
CodingSchemeVersion, and the isotropic fixture.

Fix: rewrite AC2, AC10, AC12 and AC13 and the Files item from the rulings,
and replace the open questions with the answers and where they were given.

### S4. Smell. Rotation is not normalised before quadrant equality tests

Plan lines 295, 364.

Evidence executed: `(r + a) mod 360` in JavaScript `%` gives -30 for a
30 degree counter-clockwise sweep from 0. `oneToOneBuffer` (7616-7629) and
`updateMag`'s one-to-one branch (9962-9969) test `rotation === 90`, `180`
and `270`, so a -90 written by a drag falls to the identity branch and
draws the wrong pixels on re-entry.

Fix: state `vp.rotation = ((Math.round(r + a) % 360) + 360) % 360`, add a
case that drags to -90 and re-enters one-to-one, and assert 270.

### S5. Smell. The lens redraws every frame against the transcribed dirty rule

Plan lines 167, 323, 377, 465-467.

Evidence executed: the plan quotes HLD 19's dirty tracking (26) and then
re-renders the disc "every frame". The standing no-slowdown ruling is
answered by SH-AC2, which is a grey-byte identity check, not a time.

Fix: re-render the lens only when its position, radius, factor, the frame,
the window or the view changes, with a row that rejects an unchanged
redraw. State the no-slowdown claim as open evidence in the sprint's
measurement batch, or make no claim.

### S6. Smell. The pointer dispatch merge points are missing

Plan lines 236-239.

Evidence executed: the rotate drag, lens drag and resize, and cut line drag
enter through `onPointerDown` (8994), `onPointerMove` (9069) and `onWheel`
(8840), none named. F-252's ruling S2 enters its cursor from "the page's
one `onPointerMove`". The wheel today scrolls the viewport under the pointer,
and the plan does not say what it does while planar rotate is active on
another cell.

Fix: name the three handlers as merge points beside F-252, and add a row
for wheel ownership while planar rotate is the tool.

### S7. Smell. AC12 cites the wrong D9

Plan line 352.

Evidence executed: F-263-design.md 119-120 is "D9, F-279 writes
measure.rs", a write-order finding. The carried D9 is the ETDRS placement
fixture at 53-56.

Fix: cite 53-56 only and drop 119-120.

### N1. Nitpick. No tool-count pins exist

Plan lines 266-268, 425-426, 492. `grep` over `tests/preview.rs` finds no
pin over `NAV`, `DRAW` or `TOOLS`. Say a pin is added or drop the sentence.

### N2. Nitpick. The ink transform citation

Plan lines 280, 372. 7828 is the one-to-one branch only. In fit, ink and
refs are children of `.stage` (920-921) and turn with 7785. Cite both.

### N3. Nitpick. Whole-degree rounding is a departure from the reference

Plan line 364. PlanarRotateTool keeps a continuous angle (69). State the
rounding as a departure and its reason, the quadrant equality tests.

### N4. Nitpick. The held-mode exit changes a documented silent drop

Plan line 297. The guard comment at 7686 says "The drop shows no reason".
Say the comment changes and that the exit writes `vp.zoomRefusal` from
`zoomRefusalReason`, so the 7990-7992 re-derivation keeps it.

### N5. Nitpick. The tier row cites F-245 at a paragraph that is only F-263's

Plan line 478. feature-availability.md 207-216 is F-263 phase 1's paragraph.

## Citations verified clean

page.html 875, 880, 920, 1130, 1179, 1180, 1674, 1948, 1956, 2256-2258,
4206, 5097, 6499, 7528-7536, 7576-7583, 7612-7626, 7691-7697, 7785, 8055,
8128, 8212-8219, 8229-8243, 9699, 9906-9921, 9923, 9938, 9945, 9962-9969,
9986-9990, 10326, 11331, 13069-13070, 13394, 13441, 13460, 13484.
link.rs 46-49, 130-148, 241, 261. serve.rs 45, 617-618, 2292-2297, 3578,
4563-4564. preview.rs 132, 136. ocelli-viewport link.rs 72, 113, view.rs
145-148, commands.rs 644. viewport.md 18-20, 30-40, 335, 358-368, 376.
AS_BUILT 6374, BACKLOG 453, DEVIATIONS 20 and 28, B-parity-surface 20 and
25, 19-render-graph 36, 03 38, more.html 155, README 446-447, bin/ocelli.sh
70 and 317. Reference: PlanarRotateTool.js 17, 34, 39-44, wheelListener.js
18, AdvancedMagnifyTool.js 22, 37-39, SliceIntersectionTool.js 25-31,
OverlayGridTool.js 13-15. ReferenceLinesTool.js calls
`getViewportImageCornersInWorld` at 36, inside the cited `_init` from 22.
AdvancedMagnify's factor is relative to the source's parallel scale
(`_convertZoomFactorToParallelScale`, 807-821), as S10 says.

D8 arithmetic re-derived: `TOKEN_MAX_CHARS = 11*24 + 2*10 + 12 = 296`,
`LINK_SOURCE_LINE_MAX = 6+1+64+1+296+1 = 369`, `LINK_IMAGE_MAX = 362`,
`LINK_TARGET_LINE_MAX = 16 + 65536*362 + 1 = 23724049`,
`65536*369 + 8*23724049 = 213975176 < 1073741824`. Correct for today's
grammar, subject to S1.

AC10 ETDRS values re-derived: diameters 1, 3, 6 mm at 0.5 mm per pixel give
radii 1, 3, 6 px, 0.4 mm is central, 2.0 mm is outer, 7 mm is outside.

## Counts and verdict

Defects 9, Smells 7, Nitpicks 5.

Verdict: not ready. Lead ruling 1's premise is confirmed. The plan needs a
fix round on D1 to D9 and S1 to S7 before approval.
