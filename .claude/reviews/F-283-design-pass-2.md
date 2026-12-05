# F-283 design review, pass 2

- Plan: `.claude/plans/F-283-design.md`, 763 lines, read whole
- sha256: `d8badb85781421af662cc61826d1d7da8813079cecfb2a426f1cdc8dd842bf1e`
- Pass 1: `.claude/reviews/F-283-design-pass-1.md`, read whole
- Tree: branch `sprint/s49`, HEAD `7c458349`, `examples/folder-viewer/src/page.html` 13,649 lines
- Reference: `tools/oracle/node_modules/@cornerstonejs/tools` version 5.8.2 (package.json), read at `dist/esm`
- Context: `.claude/plans/F-203-design.md` 918-970, the operator ruling of 2026-11-24 moving MPR to a lazily loaded `ocelli-wasm` volume worker drawing into a transferred OffscreenCanvas
- Reviewer: independent adversarial design review, read only

## Pass 1 disposition

| Pass 1 | Status | Evidence |
|--------|--------|----------|
| D1 fitScale fixture | Closed | Plan 143-165 and 643 name `rotatedExtents`, the 128 by 134.4 input and the 91 by 96 formula-only pair. node: `128*c30 + 96*1.4*s30 = 178.05125168440813`, `128*s30 + 96*1.4*c30 = 180.39381426862855`, 210 degrees gives `178.05125168440816`, inside 1e-12. `91*c+96*s = 126.80831174438393`, `91*s+96*c = 128.6384387633061` |
| D2 rotation provider | Closed | Plan 166-174 and 391 name `vp.rotation`, 7785, `clientToImage` and `imageToClient`. `grep set_rotation examples/folder-viewer/src` finds none. New smell NS1 on the cross-check's reach |
| D3 lens fixture | Reopened | The declared tie rule contradicts the page's pixel convention, so the +25 row is wrong. See ND2 |
| D4 sampling rule | Reopened | Rotation, flip and aspect are in (plan 209-215) and the 30 degree point is right. The named route to scale 1 is overwritten by the next fit layout. See NS7 |
| D5 linear in the lens | Closed | Plan 215-221, 456 reject browser smoothing and name the sentence |
| D6 toggles in NAV | Reopened | The two toggles are outside `TOOLS` (plan 247, 265, 376). The lens is "a mode of that toggle" but nothing selects the mode. See ND9 |
| D7 count refusal surface | Closed | Plan 304-306, 417, 458 move the count to the page and `parse`. New smell NS3, no case drives the page half |
| D8 cut geometry | Reopened | The index segment is right, but the reply and the page carry page points, not index points. See ND3 |
| D9 F-280 order | Closed | Plan 565-566. BACKLOG.md 406 shows F-280 done |
| S1 grammar | Reopened | Written out, but the self-pair rule, the image identity, the active-source rule and the line length are each wrong. See ND4, ND5, ND6, ND7 |
| S2 MPR cells | Reopened | Rows 408, 409 and AC14 exist, but the lens row assumes page-held grey bytes, which the GPU route does not give. See ND8 and NS8 |
| S3 rulings carried | Closed | AC2 456, AC10 464, AC12 466, AC13 467, Files 323-333 and Resolved questions 696-717. New smell NS2 on the Cobb write set |
| S4 normalisation | Reopened | The normalisation is written, but the formula it is written in has the wrong sign. See ND1 |
| S5 redraw | Closed | Plan 196-199, 413, 619-622 |
| S6 dispatch merge points | Closed | Plan 336-339, 407, 482-489. `onWheel` 8840, `onPointerDown` 8994, `onPointerMove` 9069 confirmed |
| S7 D9 citation | Closed | Plan 466 cites F-263-design.md 53-56, which is the D9 text |
| N1 to N5 | Closed | Plan 377-380 adds the pin, 391 and 500-503 cite 7828 as one-to-one only, 136-139 state the rounding departure, 410 names the 7686 comment change, 633 cites F-263 phase 1 |

## New findings

### ND1. Defect. The rotation formula gives the value AC1 rejects

Plan 129-134, 406, 479, 455.

Evidence: plan 128-131 define the swept angle as counter-clockwise positive and say a +30 degree counter-clockwise sweep gives `vp.rotation = 330`. The state row at 406 is "Pointer drag sweeping a degrees counter-clockwise" with result `((Math.round(r + a) % 360) + 360) % 360`. With r = 0 and a = 30 that is 30. AC1's wrong-implementation column rejects exactly `vp.rotation = 30`. The AC1 drag, (473, 200) to (473, 100) about (300, 200), sweeps `atan(100/173) = 30.03` degrees counter-clockwise on the y-down canvas, so the correct write is `-30` normalised to 330. An implementer following the formula ships the rejected value.

Fix: write `vp.rotation = ((Math.round(r - a) % 360) + 360) % 360` with a counter-clockwise positive, in Scope item 1, the state row at 406 and Approach item 1, or define a as clockwise positive on screen and say the AC1 drag has a = -30.

### ND2. Defect. The lens nearest rule is half a stored pixel off the page's own convention

Plan 222, 235-237, 456, 644.

Evidence: the lens centre (64, 48) is a page image point from `clientToImage` (page.html 9667-9682). Page points put cell c on `[c, c + 1)` with its centre at `c + 0.5` (`examples/folder-viewer/src/value.rs` 45-49, `PAGE_PIXEL_CENTRE = 0.5`), and the readout picks the stored column `Math.floor(point.x)` (page.html 9751-9752, written 1-based as `floor + 1`). The plan's rule `floor(image offset + 0.5)` treats integers as pixel centres. CSS +25 at factor 2 gives page x = 76.5, the centre of column 76, which is the ring (synthetic.rs 81: `(76-64)^2 = 144`, inside `36..=144`), grey byte 255. The plan asserts column 77 and grey 0. A correct implementation, one that agrees with the readout and with the drawn picture, fails the +25 row, and an implementation that passes it shows the lens shifted half a stored pixel against the image under it. The 30 degree row also lands on row 44 under the plan's rule and row 43 under the page's (y = 43.714285714285715).

Fix: declare the rule as the stored column `floor(page x)` and row `floor(page y)`, citing value.rs 45-49 and the readout at 9751-9752. Change the +25 expectation to column 76, grey 255. If a tie row is wanted, use CSS +26, page x = 77.0, the edge between columns 76 and 77, which the floor rule gives to column 77, grey 0.

### ND3. Defect. The slice intersection segment is asserted in the wrong space on the reply and the page

Plan 457, 645, 646.

Evidence: recomputed, the sagittal source's left and right edges cut z = 0 at (32, 0, 0) and (32, 47.5, 0) (`reference_segment`, crates/ocelli-viewport/src/link.rs 113-160, corners at pixel centres, 95 * 0.5 = 47.5), and in target index space that is (64, 0) to (64, 67.857142857142857) (47.5 / 0.7). That is `reference_segment`'s output. The `/link` reply writes `ImagePoint::from_index` of it (examples/folder-viewer/src/link.rs 190), which adds `PAGE_PIXEL_CENTRE = 0.5` (value.rs 49, 74-79). So the reply and the page's line carry (64.5, 0.5) to (64.5, 68.357142857142857). The Tests row 645 asserts (64, 0) to (64, 67.857...) "on the page in the browser case too", and AC3 asks the Rust case to assert it on "the multi-source body and reply". A correct implementation fails both, and the cheapest repair is to drop the shift, which moves every existing reference line half a pixel.

Fix: state both values. The index segment (64, 0) to (64, 67.857142857142857) for a direct `reference_segment` call, and the reply and page segment (64.5, 0.5) to (64.5, 68.357142857142857) through `ImagePoint::from_index`, citing value.rs 45-49.

### ND4. Defect. The self-pair rule refuses the default page state whole

Plan 284-288, 297-301, 524-525, 414, 457.

Evidence: `parse` is to refuse "a target line whose `<cell>` equals any source line's `<cell>`", and a refused body is a 400 for every line (link.rs 130-131, serve.rs 2297). `showReference` starts true (page.html 1676), so `linkWanted` (13386-13388) holds and `linkRequest` writes `source` for the active cell (13410). The toggles are synced from the active viewport (plan 540-541), so the natural action is switching slice intersection on in the active viewport, which needs that cell as a target. The one shared body then carries the active cell as both source and target, `parse` refuses it, and `sendLink` clears every line (13461-13463). A second combination fails too: slice intersection on in a non-active cell V makes every other shown cell a source, so no third cell can be a target and its reference line and linked scroll from the active cell stop while the toggle holds. `applyLink` also skips the active cell outright (13479), which the plan does not change.

Fix: skip the self pair in the cross product instead of refusing the body, mark each pair's purpose (reference line and scroll from the active cell, cut for a toggled target, grid for an overlay target) so the page draws and applies only the pairs it asked for, let the active cell be a target when it holds a toggle, raise `LINK_TARGETS` to `CELLS` and recompute the cap (`65536 * 380 + 9 * 23724049 = 238420121`, below `BODY_CAP`), and name the `applyLink` change. Add a browser row with `showReference` at its default and slice intersection on in the active viewport.

### ND5. Defect. The overlay grid's per-image identity is not on the wire

Plan 270-271, 279-292, 458, 646.

Evidence: today's source `<uid>` is the Frame of Reference UID, `frameUid(image)` (page.html 13410), parsed into `FrameOfReferenceUid` and used for `same_frame_of_reference` (link.rs 303-312, 158-163). The grown line `source <cell> <uid> <token>` keeps that field, and the reply echoes `"uid":"<uid>"`. Every image of one series shares one Frame of Reference UID and one cell, so the reply cannot name "each result's source image by its SOP Instance UID" (plan 270-271, D8 in F-263-design.md 117-118), and AC4's Rust case "asserting the per-image identity" has nothing to assert.

Fix: either add a SOP Instance UID field to the source line, `source <cell> <for-uid> <sop-uid> <token>`, with `LINK_SOURCE_LINE_MAX = 6 + 1 + 10 + 1 + 64 + 1 + 64 + 1 + 296 + 1 = 445` and the cap recomputed, or attribute by body order (the reply's `sources` array is in body order, plan 289-291) and have the page map each index to its SOP Instance UID, saying so in AC4 and the Rust case.

### ND6. Defect. Several source lines from the active cell make linked scroll pick an arbitrary index

Plan 292-296, 255-256, 415.

Evidence: the scroll rule applies "an answer's index only when the answer's source cell names the active viewport's cell". With overlay grid on in a non-active viewport T and `links.scroll` on, the active cell's series contributes one source line per image, all carrying the active cell, and T's scroll flag gates every one of them (plan 292-294). T then receives one `closest_coplanar` index per active-series image, each passing the cell test, and the page scrolls T to whichever it applies last instead of the image the active cell shows. The same happens with the reference-line source and a slice intersection source both naming the active cell.

Fix: apply the scroll answer only from the one source line that is the active cell's displayed image, marked on the wire (the purpose mark of ND4) or by its body index, and send scroll flag 0 on grid and cut pairs. Add a row with `links.scroll` on and overlay grid on in a non-active cell asserting T follows the active cell's displayed image.

### ND7. Defect. The grown source line and the cap are miscounted

Plan 309-312.

Evidence: `6 + 1 + 10 + 1 + 64 + 1 + 296 + 1` is 380, not 384 (node). The cap is then `65536 * 380 + 8 * 23724049 = 214696072`, not 214958216. Today's expression at serve.rs 4548 builds the line max from named constants, so the code gives 380 while a pin written from the plan says 384.

Fix: write 380 and 214696072, or the ND4 and ND5 values if those fixes land, and say the constant is the named-constant expression, not a literal.

### ND8. Defect. The lens cannot act on an MPR cell under the GPU route as written

Plan 408, 468, 755-756, 365, 549, 627-637.

Evidence: under the operator ruling of 2026-11-24 (F-203-design.md 918-970) an MPR cell transfers an OffscreenCanvas to the volume worker, the plane is drawn there with `RenderGraph::show_ortho` or `present_cpu_plane`, and only readout, position and refusals return as events (items 2 to 4, "Bytes in, never pixels out"). The page holds no `vp.grey` for that plane, which is the lens's only named source (plan 393, 507-508). Acting on the drawn plane needs the worker to draw the lens disc, which is a new export on the volume module, against this plan's "No new wasm export" (365, 549) and "wasm-bindgen: not touched" (627). The tier rows (631-633) say A and B are n/a because the page draws on the 2D canvas, which is false for a cell drawn through WebGPU. The binding ruling (755-756) was written against the native `/mpr` route, where plane bytes reached the page.

Fix: raise it to the lead. Either the lens refuses by name on an MPR cell until the volume worker serves a lens draw (amend the ruling, AC14 and row 408), or F-283 or F-203 owns a volume-worker lens export, with "no new wasm export" and the boundary and tier rows rewritten for MPR cells (A and B drawn by the worker, C through `present_cpu_plane`). Planar rotate through the stage transform does not depend on page bytes and can stay as ruled.

### ND9. Defect. Nothing selects the advanced lens

Plan 191-193, 412, 456, 504-506, 753-754.

Evidence: the lens is "a mode of that toggle" (`#toggle-mag`). The toggle today is one global boolean, `showMag` (page.html 1557, 4265-4268), flipped by click and by the `M` key (11432). No state, gesture or control is named that switches the toggle to its advanced arm, so AC2's trigger "clicking places a lens" cannot be performed or told apart from the plain magnifier, and the ruling's "per-viewport state outside `TOOLS`, each with one named control" (753-754) is not met by a global boolean. A click with the lens armed is also undefined against the active tool's own click (a length tool places a point on the same click).

Fix: name the mechanism, for example a three-state `#toggle-mag` cycling off, plain and advanced with `aria-pressed` and the state per viewport, or a separate `#toggle-lens` button, and state that a click with the advanced arm active places the lens and does not reach the active tool. Name the sentence the help text at page.html 1258 gains, since "It copies them" becomes false for the advanced arm.

### ND10. Defect. Cut-line drag and double click have no provider, wire form or fixture

Plan 252-258, 415-416, 457.

Evidence: dragging a cut line "scrolls the cut's source viewport to the swept index", but the grammar carries no pointer point and no answer names a source index for a point in the target. `closest_coplanar` refuses any non-coplanar pair (crates/ocelli-viewport/src/link.rs 72-95), and every pair that draws a cut is non-coplanar, so the existing answer cannot supply it. The double click "jumps the target viewport to the cutting frame", but the target already shows its own frame, and no target frame is coplanar with a cutting source. The reference's double click is off by default and centres the viewport on the point rather than changing frame (SliceIntersectionTool.js 43, 180-203). This is geometry arithmetic with no hand-computed fixture.

Fix: define both. For the drag, a Rust function on `/link` (or a new line) returning the source stack index whose plane is nearest the dragged target point in patient space, with a hand-computed fixture over the AC3 geometry (for example a point at target column 70, page x 70.5, maps to sagittal x = 35 and the source index at that position). For the double click, name what it changes and against which reference behaviour, or cut it as a gap beside slab thickness.

### NS1. Smell. The Rust cross-check names a private function in a crate the story does not write

Plan 150-151, 392, 493, 585-586, 643.

Evidence: `View::physical_bounds` is `fn`, not `pub fn` (crates/ocelli-viewport/src/view.rs 386), and the plan says `crates/ocelli-viewport` is read, not written. A folder-viewer test can reach only `View::fit` and `View::scale` (184-201).

Fix: cross-check through `fit` and `scale()` on a stated canvas, with the page value equal to the Rust scale times the least spacing (`physical_bounds` is in millimetres, the page in aspect units, 0.5 mm here), or add a unit test inside view.rs and put the crate in the write set.

### NS2. Smell. The Cobb CodingSchemeVersion write set is undecided

Plan 329-331, 465, 572-573.

Evidence: `examples/folder-viewer/src/mark-documents.mjs` 452-458 records that the version "rides the MeasurementUnitsCodeSequence version, a field the content tree's NUM item does not carry and `sr.ts` is outside this write set". The NUM type is in `packages/core/src/sr.ts` 40-43, and `tid1500.ts` 546-547 writes one UCUM sequence for every NUM. Writing the version in `tid1500.ts` alone means writing 1.4 on every NUM the package emits, a public output change the Compatibility section does not mention, and carrying it per item needs `sr.ts`.

Fix: choose. Either every UCUM unit carries 1.4 (dcmjs `knownUnits` all do, as the mark-documents.mjs 77 comment says), named as a compatibility change with its round-trip tests, or a per-item field in `sr.ts`, with `sr.ts` and `mark-documents.mjs` in the write set.

### NS3. Smell. The page's count refusal has no observation

Plan 304-306, 417, 458.

Evidence: AC4 rejects "a count refusal without the number", but its tests are a browser line count and parallel refusal, a Rust `parse` refusal, the byte cap and a constant pin. Nothing drives the page past `LINK_SOURCES`, and building more than 65536 images in a browser suite is not proposed.

Fix: put the count check in a named page function and evaluate it in the browser suite with a count of 65537, asserting the sentence carries 65537 and that no `/link` request was sent.

### NS4. Smell. The cut lines are drawn on the layer the plan hides

Plan 263-264, 394, 414, 526-529.

Evidence: cut and grid lines go "on the `.ref-lines` layer", and "the viewport's ref-lines layer is not drawn" while slice intersection holds. The existing hide is the whole layer, `refs.style.display = "none"` (page.html 13499 and 13522). Read literally, the cuts are invisible.

Fix: say the cuts are new nodes in `.ref-lines` and only the two `vp.dom.refLines` nodes are hidden while the toggle holds.

### NS5. Smell. AC14 depends on F-203 with no declared dependency or open-evidence clause

Plan 468, 554-558.

Evidence: the backlog row (BACKLOG.md 453) lists F-263, F-246, F-202 and F-245, not F-203. The operator accepted that the GPU route likely carries part of the volume stories to S50 (F-203-design.md 924-925).

Fix: add F-203 to the dependency text for AC14 only, and record AC14 as open evidence, never a pass, if F-203's MPR mode has not landed when this story's browser run happens.

### NS6. Smell. The lens in tile mode is undefined

Plan 412-413.

Evidence: `clientToImage` maps through the single-canvas transform, and the plain magnifier switches to `tilePoint` in tile mode (page.html 9913-9914, 9941-9942). The lens states only remote and waveform refusals, so a lens placed before tile mode is entered samples through a transform no tile uses.

Fix: refuse the lens by name in tile mode, and hide a placed lens when the cell enters it, with a row.

### NS7. Smell. Writing `vp.scale = 1` does not survive the next layout

Plan 224-226, 456.

Evidence: `layoutViewport` resets `vp.scale = fitScale(vp)` whenever `vp.zoomMode === "fit"` (page.html 7711-7712), and the lens fixture's 30 degree row rotates the cell, which re-lays it out (the stamp at 7698-7706 includes the rotation). `zoomAt` is the path that keeps a scale, by setting `vp.zoomMode = "free"` (8981-8983). video.mjs 352 is an `invert` write, not a scale write.

Fix: the fixture sets `vp.zoomMode = "free"` with `vp.scale = 1` and calls `layoutViewport(vp)`, and re-reads `vp.scale` before each row.

### NS8. Smell. An MPR neighbour as a cut or grid source is undefined

Plan 247-250, 265-268, 409.

Evidence: rows 409 and AC14 cover clicking a toggle on an MPR cell. A stack cell with slice intersection on sends every other visible viewport as a source, and `linkRequest` takes `displayedImage(vp)` (page.html 13410-13414), which for an MPR neighbour would be an acquired slice, not the drawn plane. The cut drawn would be of a plane nobody sees. A cell holding a toggle that then enters an MPR mode is also not covered.

Fix: exclude an MPR cell as a source with its reason named in the toggled viewport, and clear the toggle with a named sentence when its cell enters an MPR mode, each with a row.

### NN1. Nitpick. Stale F-203 ruling citation

Plan 357-358 cites F-203-design.md 697-698 for ruling 3. It is at 833-835.

### NN2. Nitpick. Stale F-203 refusal citation

Plan 409 and 468 cite F-203-design.md 724, a Tests row. The links refusal is at 404, 452, 538 and 861.

### NN3. Nitpick. The lens's default factor is not stated

The reference default is `zoomFactor: 3` (AdvancedMagnifyTool.js 38). The plan gives the list but not the factor a fresh lens takes.

### NN4. Nitpick. The 30 degree row's direction word

Plan 240 says `12 * sin 30` "down". The point moves up, y = 48 - 6/1.4 = 43.714. The value is right.

### NN5. Nitpick. The page help text is missing from the documentation impact

page.html 1258's `toggle-mag` help says the circle copies drawn pixels. The documentation impact (682-694) lists more.html, use.html and README only.

## Values recomputed

- Rotated extents at 30 and 210 degrees, the 91 by 96 formula pair and 96 * 1.4: match within 1e-12 (node).
- AC1 sweep: 30.03 degrees counter-clockwise, written 330 after rounding.
- Lens: +24 to page x 76.0, column 76 ring, grey 255. +26 to +52 to columns 77 to 90, lung (synthetic.rs 73-90, column 90 is on the ellipse boundary and inside by `<=`), grey 0. 700 HU > 239 and -800 HU <= -160 under PS3.3 C.11.2.1.2.1 with c 40, w 400. +25 to page x 76.5, column 76, grey 255 (ND2). 30 degrees: (74.39230484541326, 43.714285714285715). +33.6 vertical: 12.000000000000002 rows, row 60, ring.
- Cut segment: index (64, 0) to (64, 67.85714285714286), page (64.5, 0.5) to (64.5, 68.35714285714286) (ND3).
- Cap: source line 380, cap 214696072 (ND7). With `LINK_TARGETS = CELLS`, 238420121. With a SOP field, line 445.
- ETDRS AC10: radii 1, 3, 6 px, 0.4 mm central, 2.0 mm outer, 7 mm outside.

## Citations verified clean

page.html 837, 875, 880, 918-921, 1130, 1179, 1180, 1674, 1948, 1956, 2256-2258, 4201-4210, 5063, 5097-5102, 5521-5525, 6499, 7528-7536, 7576-7583, 7598, 7612-7627, 7691-7697, 7785, 7828, 7990-7992, 8055, 8128, 8212-8219, 8229-8243, 8840, 8994, 9069, 9667-9696, 9699, 9906-9921, 9923, 9931-9943, 9945, 9962-9969, 9986-9990, 10326, 11331, 13069-13070, 13394-13396, 13441, 13460, 13484. link.rs 40, 46-52, 130-148, 241-246, 261. serve.rs 45, 617-618, 2292-2297, 3578-3582, 4560-4564. preview.rs 132, 136, 3606. view.rs 145-148, 184-194, 386-401. ocelli-viewport link.rs 72, 113. viewport.md 18-20, 30-40, 331, 335, 359, 376. feature-availability.md 207. B-parity-surface.md 20, 25. DEVIATIONS.md 20, 28. 19-render-graph.md 36. 03 38. F-246-design.md 68, 378. more.html 155. README 446-447. AS_BUILT 6374. BACKLOG 406, 429, 430, 434, 440, 453. CURRENT_SPRINT 20. bin/ocelli.sh 70, 317. F-263-design.md 53-56, 117-120, 1005, 1748-1750, 1825-1840. Reference: PlanarRotateTool.js 17, 34, 39-44, 69, wheelListener.js 18, AdvancedMagnifyTool.js 22, 37-39, SliceIntersectionTool.js 25-31, OverlayGridTool.js 13-15, ReferenceLinesTool.js 22-36. `grep -c requestAdapter page.html` is 0.

The reference drag is effectively absolute, as S3 says: `setAngle` adds the start-to-current angle to the current rotation on each move, but the current point's world position is read through the already rotated camera, so the sum is the drag-start rotation plus the swept canvas angle.

## Counts and verdict

Defects 10, Smells 8, Nitpicks 5.

Pass 1: 14 closed (D1, D2, D5, D7, D9, S3, S5, S6, S7 and N1 to N5), 7 reopened (D3, D4, D6, D8, S1, S2 and S4, with S1 carrying four new defects).

Verdict: not ready. ND4, ND5 and ND6 are one grammar redesign and should be fixed together. ND8 needs a lead ruling because the binding MPR ruling predates the GPU route. The rest are local corrections.
