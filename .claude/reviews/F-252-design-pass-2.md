# F-252 design review, pass 2

- Plan: `.claude/plans/F-252-design.md`, 750 lines
- sha256: `1442492c78b56660d6a61594ea599699ff085d968adeb6def03f81b344aec23e` (`shasum -a 256`)
- Pass 1: `.claude/reviews/F-252-design-pass-1.md`, 15 defects, 3 smells, 1 nitpick
- Tree: sprint/s49 at 410a747f, read only
- Binding: the plan's "Lead rulings on the open questions, 2026-11-23", "Lead rulings for design pass 1, 2026-11-23" and "Lead ruling on crosshair rotation, 2026-11-24", plus F-203's three lead ruling sections ("Lead rulings on the open questions", "Lead rulings for design pass 1", "Lead rulings for design pass 2"). Question 5, the remote route, is held for the operator and is not a finding. F-203 body text was not counted as fixed.

Hand computation follows PS3.3 C.7.6.2.1.1 Equation C.7.6.2.1-1: `P = S + X * Δi * i + Y * Δj * j`, where Δi is the column spacing, Pixel Spacing element 1, scaling the row cosine X, and Δj is the row spacing, element 0, scaling the column cosine Y. `ImagePlane::index_to_world` does exactly that (`crates/ocelli-pixel/src/image_plane.rs:218-219`). Scratch arithmetic is `check.py` in this directory.

## Pass 1 disposition

| Pass 1 | Disposition | Evidence |
|--------|-------------|----------|
| D1 rulings not in body | Closed | Plan lines 142-167 state the ruled answers, and "Open questions" (688-698) leaves only the remote question |
| D2 slab tolerance | Closed, with a new test gap in N5 | `within_display_threshold` and `DISPLAY_THRESHOLD_MM` 5.0 named (267-284), AC1 visibility stated (495), AC10 added (504). `ReferenceCursors.js:20` is `displayThreshold: 5` and `:275` is `distance < this.configuration.displayThreshold`, both verified |
| D3 position sync and differences | Closed, with an ordering gap in N4 | Differences listed with citations (169-205), state rows 464-465 added. `ReferenceCursors.js:136-137,282-289,291-310` verified |
| D4 MPR wire and provider | Open | See D4 below |
| D5 wire grammar | Closed | `cursor <uid> <plane> <x> <y>` and `target <cell> <uid> <plane> [<plane> ...]` (328-334), body cap derived like `LINK_BODY_CAP` (`serve.rs:4561-4564` verified), the false `/link` analogy dropped |
| D6 `project_point` signature | Closed | Takes `Pt<Index>` with `z` 0 (261-265). AC1 recomputed: index `(2, 1, 0)` on IPP `(0, 0, 10)` gives `(1.6*2, 0.8*1, 10)` = `(3.2, 0.8, 10.0)` |
| D7 AC1 wrong-implementation arithmetic | Closed | Recomputed: correct `(0.5, 12.5)`, full swap source `(1.6, 1.6, 10)` and target `(2.0, 6.25)`, column-only misscale source `(3.2, 1.6, 10)` and target `(1.0, 6.25)`. All match line 495 |
| D8 nearest slice | Closed | `nearest_slice_to_point` (271-273, 308-317). AC3 recomputed: z = 0, 10, 30, 40, cursor 30, distances 30, 20, 0, 10, nearest 2, tag `30/5 = 6`, first gap `30/10 = 3`, median of 10, 20, 10 is 10, `3`. AC2 tie at z = 5 is 5 and 5, highest index 1. The 5.8.2 walk (`getClosestStackImageIndexForPoint.js:24-56`) returns 1 from every starting index 0, 1 and 2, so the stated tie rule matches |
| D9 zero spacing | Closed | Explicit check stated (294-303), matches `link.rs:121-124` |
| D10 half-pixel owner | Closed | Page coordinates both ways, `ImagePoint::to_index` and `from_index` (`value.rs:67-79`, `PAGE_PIXEL_CENTRE` at `:49`). AC1 page form recomputed: `(2.5, 1.5)` to `(2, 1, 0)`, target `(0.5, 12.5)` to `(1.0, 13.0)` |
| D11 image-bounds rule | Open | See D11 below |
| D12 CrosshairsTool citations | Closed | `CrosshairsTool.js:378` is `viewport.worldToCanvas(this.toolCenter)`, ReferenceCursors transcribed |
| D13 F-203 by line, writer list | Closed for the heading citations, but the fix's writer list carries a new false claim, raised as N2 | Every F-203 reference is by heading. The F-253 sentence at 570-572 is false |
| D14 allocation citation | Closed for the citation, reopened as new finding N1 | `allocation.json:5549` verified. The fix adopted pass 1's own wrong claim that the page has no pointer crosshair |
| D15 subject count | Closed | Seven subjects named by line (597-600), `subjects.json:164,176,188,200,212,224,236` verified |
| S1 gate wiring | Closed | `bin/ocelli.sh` in the write set (573-578), `:70` and `:336-356` verified |
| S2 shared ticket | Closed, with a lifecycle gap in N12 | Own state, ticket and frame slot (383-397), `schedulePreview` at `page.html:9408` verified |
| S3 normative transcription | Closed | PS3.3 C.7.6.2.1.1 Where-clause, 10.7.1.3 and Table C.7-10 transcribed (52-111), `lib.rs:5-8` quoted from one source, HLD 26 lines 20 to 28 in full |
| N1 template and offsets | Closed | Ownership table present (479-486), `link.mjs:10` and `:12-14` correct, AC9 states the attribute-only argument |

## Open pass 1 findings

### D4 Defect. The MPR wire cannot name an MPR cell's current plane, and the reply cannot carry the moved plane

Plan lines 330, 332, 356-366, 368-378, 465, 277.

Evidence: F-203's request names "the still index or, for oblique, the two angles" (F-203, "Scope, API and compatibility", first bullet), and its pass 1 ruling Readout and its body say the plane provider computes "the patient point of plane pixel `(c, r)` from the `ObliquePlane` equation". The F-252 lines `cursor mpr <mode> <id> ... <x> <y>` and `target <cell> mpr <mode> <id> ...` carry the mode and the file ids only. An axial MPR cell at still index 7 and one at index 12 send identical lines, so Rust cannot know which plane either shows. F-203 also requires that "the request's page token must own every named id" (F-203, "Scope, API and compatibility", series identity bullet), and the cursor lines carry no page token. For position sync, the reply `drawn <cell> <x> <y> -` (371, 376) has no plane field, so the page cannot post the moved plane to `/mpr`, and `plane_through_point` returns a continuous `ImagePlane` that F-203's named-plane wire, an index on one volume axis, must discretise by an unstated rule. Finally `project_point`, `within_display_threshold` and `nearest_slice_to_point` take `ImagePlane`, while an MPR plane is an `ObliquePlane` (`crates/ocelli-volume/src/ortho.rs:22-37`), whose `column_mm` multiplies the row cosine (`ortho.rs:17-19`). The conversion between the two is a new place the `0.8\1.6` pair can swap, and the plan names no conversion and no fixture for it.

Fix: put the still index or the two angles and the page token on both MPR line forms, exactly as F-203's `/mpr` request carries them. Add a reply field that names the moved plane in F-203's own request terms (the still index for a named plane, stated with its rounding and tie rule), and say what an oblique target does when its plane cannot be expressed in F-203's parameters (see N7). Name the one Rust function that turns an `ObliquePlane` into an `ImagePlane`, mapping `ObliquePlane.row_mm` to `PixelSpacing::new`'s first argument and `column_mm` to its second, and add a fixture over F-203's AC1 sagittal plane (`column_mm` 0.8, `row_mm` 10.0) that fails on the swap.

### D11 Defect. The image-bounds rule has no discriminating case, and its rejection claim cannot be observed where it is tested

Plan lines 452-457, 469, 498.

Evidence: Rust now owns `outside` (452-454), which closes the ownership half. Pass 1's fix also asked for "an AC with a zoomed target in which the two rules differ", and none exists. AC4 gives no values for the outside case, and AC1's geometry cannot reach it: the source spans x from `1.6*(0-0.5)` = -0.8 to `1.6*(4-0.5)` = 5.6 and y from -0.4 to 2.0, which projects to target page x between 0.25 and 1.75 of 3, always inside. AC4 is a route test, yet it claims to reject "a page-side inside test", which a route test cannot see.

Fix: add a crate or route fixture on a target shifted to IPP `(6.4, 1.6, 20)`, otherwise AC1's sagittal target. Source page `(2.5, 1.75)` gives world `(3.2, 1.0, 10)` and target page x `(1.0 - 1.6)/1.6 + 0.5` = 0.125, drawn. Source page `(2.5, 1.25)` gives world `(3.2, 0.6, 10)` and target page x -0.125, refused `outside`. Keep away from the exact edge, because a value of exactly 0.0 comes through the general 4 by 4 inverse and is not guaranteed to be bit-exact. Add a `cursor.mjs` row with a zoomed and panned target where the reply is `drawn` and F-088 clips it to nothing, and one where the point is inside the viewport and the reply is `outside`, and move the "page-side inside test" rejection to that row.

## New findings

### N1 Defect. "Finds no crosshair of any kind" is false, the page has a pointer cross

Plan lines 213-217.

Evidence: `grep -n -i cross examples/folder-viewer/src/page.html` finds the `toggle-cross` button "Pointer cross" with key C (`page.html:879`), the `#cross-h`, `#cross-v` and `#cross-read` elements (`:953-955`), its tooltip "Two lines meet at the pointer" (`:1257`), its handler (`:4260-4263`) and its drawing in `pointReadout` (`:9698`, `:9737-9741`). The allocation note "beyond current reference lines and a local pointer crosshair" names exactly this existing feature. Pass 1's D14 fix asked for the false sentence, so the error originated in pass 1.

Fix: state that the page already has a local pointer cross in the cell under the pointer (cite the lines above), that F-252 is the cross-viewport remainder beyond it, and how the two coexist in the source cell (whether the cursor draws in the source at all, and whether it follows `showCross`). Add an AC7 regression line for the existing pointer cross.

### N2 Defect. The same-sprint writer list misstates F-253 and omits F-283 and F-284

Plan lines 565-572.

Evidence: F-253 has no "Approach and dependencies" section (`grep -n '^## ' .claude/plans/F-253-design.md`). Its "Dependencies, write ownership and resources" says "`serve.rs` (the slab request joins the route F-203 is adding), `page.html` (controls) ... F-203, F-251, F-252 and F-254 all touch `page.html` and `serve.rs`". Only F-251's "Approach and dependencies" says no shared page has concurrent writers. F-283 and F-284 are S49 plans that also write `page.html` (55 and 58 mentions, and F-284's line 613 names F-283 as a sibling `page.html` writer), and neither is listed.

Fix: replace the F-251 and F-253 sentence with F-253's actual declaration, quoted from its own heading, and add F-283 and F-284 with their own section names. Name the other writers of `bin/ocelli.sh`'s `viewer-browser` arm (F-203 and F-253 each add a browser case).

### N3 Defect. The cursor's enable state and target set are undefined, and position sync on by default changes existing workflows

Plan lines 242-245, 424-435, 441, 463, 499, 501.

Evidence: the plan says the enable state "does not depend on the F-209 link" but never says what it does depend on. No button, key or default is named (a grep of the plan for toggle, button and enable finds only those sentences), and line 419 excludes "any new tool state". AC5 says "each linked target", which is undefined once linking is not the criterion. With position sync adopted, every pointer move over the outlined cell would scroll every other same-frame stack and move every MPR plane, which contradicts "Existing S46 to S48 workflows ... are not modified" (424-426) and AC7. In 5.8.2 `ReferenceCursors` is a tool the application activates, not an always-on behaviour.

Fix: name the control that turns the cursor on (for example a toolbar toggle beside `toggle-cross`, off by default), state its default, and define the target set precisely (every other shown cell whose Frame of Reference UID equals the source's, independent of F-209). Say whether the source is only the outlined cell or any cell under the pointer, and whether the cursor runs during a pan, zoom, window or measure drag. Add a state row and an AC showing that with the cursor off, a pointer move scrolls nothing, and with it on, that a window drag does not scroll targets unless the plan says it should.

### N4 Defect. For a stack target, the order of slice choice, threshold and projection is unstated, and the refusal reply cannot scroll

Plan lines 267-273, 368-376, 463-464, 468, 504.

Evidence: 5.8.2 calls `updateViewportImage` first (`ReferenceCursors.js:136-137`), which scrolls the stack (`:282-289`), and only then filters by threshold against the viewport's now-current plane (`filterInteractableAnnotationsForElement`, `:144`, `:254-275`). So the threshold is measured against the named slice, and a target whose nearest slice is still beyond 5 mm is scrolled and hidden. The plan never says which plane `within_display_threshold` and `project_point` receive for a stack target, and `refused <cell> threshold` carries no `<shown>`, so a hidden target cannot scroll. Worked case with AC3's stack z = 0, 10, 30, 40 showing index 0 and a cursor at world z = 30: correct is named index 2, distance 0, drawn. Thresholding against the shown slice gives distance 30 and refuses `threshold`. With a cursor at z = 50, the nearest slice is 3 at 10 mm, so 5.8.2 scrolls to 3 and hides the cursor.

Fix: state per stack target: `k = nearest_slice_to_point(p, stack)`, then `within_display_threshold(p, &stack[k])` and `project_point(..., &stack[k])`. Give the refusal line a `<shown>` field, or state as a listed difference that a hidden target does not scroll. Add both worked cases above as fixtures.

### N5 Defect. AC10 cannot fail on a wrong threshold value or a non-strict comparison, and its second point is not on the source

Plan lines 280-284, 504, 636.

Evidence: AC10 tests 3.2 mm (drawn) and 10.0 mm (refused). Any threshold in (3.2, 10] with `<`, or in (3.2, 10) with `<=`, passes, so 8 mm or `<=` both go green, although the plan claims the pin's 5 and "a strict comparison like the filter at `ReferenceCursors.js:274-275`". The 10.0 mm point is also unnamed and cannot come from AC1's source image, whose x span -0.8 to 5.6 puts it between 0.8 and 7.2 mm from the plane x = 6.4.

Fix: make AC10 a crate fixture over world points, with values exact in binary: target plane IPP x = 8.0, normal (-1, 0, 0). Point x = 3.0 is exactly 5.0 mm and is refused (rejects `<=`). Point x = 3.5 is 4.5 mm and is drawn. Point x = 2.5 is 5.5 mm and is refused (rejects any threshold above 5.5). Name each point in the row.

### N6 Defect. Lifecycle challenge: the MPR cursor after `/forget`, eviction or restart

Plan lines 360-366, 485, 594.

Evidence: the ownership row says the `/cursor` route is "stateless per call like `/link` (`serve.rs:2292`)", and `/link` "holds nothing between requests and reads no file". Resolving an MPR cell through F-203's provider reads F-203's `VolumeCache`, which F-203 says is "the first series state in this process", invalidated by both `/forget` forms, emptied by a restart, and repopulated by reassembly on the next request (F-203, "State transitions and invariants", the `/forget` and restart rows). The plan does not say what `/cursor` does on a cache miss. If it reassembles, a pointer move decodes a whole series. If it refuses, no reason is named and no row covers it. The combination is: MPR preset drawn, `/forget page <token>` from another cell or the volume evicted by a second series, then a pointer move over the MPR cell.

Fix: state that `/cursor` never assembles a volume, refuses a cache miss by a named reason (for example `volume-gone`) and keeps the last overlay, and that a gone id returns the same 410 shape as `/mpr`. Correct the ownership row to say the route reads F-203's cache. Add a route test row and a `cursor.mjs` row for the forget-then-move sequence.

### N7 Defect. The rotation design contradicts F-203's design pass 2 ruling, and misstates which plane rotates

Plan lines 198-205, 333-345, 399-406, 444, 466, 486, 508.

Evidence: F-203's "Lead rulings for design pass 2", Oblique (D7), fixes the oblique plane as two angles "centred at the volume centre", the first about the base plane's horizontal axis and the second about its rotated view up. A rotation about the cursor point moves the other planes off the volume centre whenever the cursor is not at the centre. After drags in two different cells, the composed rotation also has an in-plane roll that two angles about a fixed base cannot express. F-203's `/mpr` therefore cannot paint the planes F-252 produces, and the reply grammar (371-372) has no form for a rotated plane. Separately, AC14 (508) and state row 466 say the drag "rotates that cell's oblique plane". A rotation about the dragged cell's own normal through a point on that plane leaves the plane unchanged. 5.8.2 updates only the other viewports (`CrosshairsTool.js:1045-1053` filters to "viewports with different cameras", `:1082-1101` sets their cameras). The scope also says "the linked oblique planes", while the 1 by 3 preset's cells are named axial, sagittal and coronal planes (F-203, "Lead rulings on the open questions", ruling 2), so it is unclear whether a drag converts them to oblique.

Fix: state the plane representation a rotated cell uses (a full plane in Rust, with origin, both cosines and the roll) and how `/mpr` receives it, and raise this as a cross-story question against F-203's pass 2 Oblique ruling rather than improvising around it. Correct AC14 and row 466 to "the other MPR cells' planes rotate about the axis through the cursor point along the dragged cell's normal, and the dragged cell's plane is unchanged". Say what a named cell becomes after a rotation.

### N8 Defect. The rotation fixture has no values, and its axis sign, angle space and rounding are unstated

Plan lines 337-344, 508, 637.

Evidence: the lead ruling requires "a hand-computed fixture", and the plan has no input, no expected angle and no expected plane. Three choices change the answer. First, the axis sign. 5.8.2 rotates about `viewPlaneNormal` (`CrosshairsTool.js:1072`), which is the negative of display row cross display column for every named plane (`mprCameraValues.js:4-16`: axial `[0,0,-1]` against right `[1,0,0]` cross down `[0,1,0]` = `[0,0,1]`, and the same holds for sagittal and coronal). Ocelli's `slice_normal` is row cross column (`image_plane.rs:185-189`). Copying 5.8.2's negation for a clockwise drag (`:1068-1069`, `_isClockWise` at `:1615-1616` is the y-down cross product above 0) while rotating about `slice_normal` reverses the rotation. Second, the angle space. 5.8.2 measures on the isotropic canvas (`:1061-1067`), while the wire carries page coordinates, which `clientToImage` has already divided by `aspectX` and `aspectY` and unflipped (`page.html:9666-9682`). On an anisotropic plane the pixel-space angle is wrong. Third, rounding: `Math.round(angle * 100) / 100` (`:1071`) rounds a half toward positive infinity, so -78.5 gives -78, while Rust's `f64::round` gives -79.

Fix: state the angle in plane millimetres, positive about `slice_normal` when the y-down cross product of the two drag vectors is positive, which equals 5.8.2's negative angle about `viewPlaneNormal`, and state the half rule as `floor(100 * angle + 0.5) / 100`. Use this fixture. Centre at page `C`, previous `C + (10, 0)`, current `C + (10, 10)` pixels. On an isotropic 1 mm plane the angle is `acos(100 / (10 * 14.142))` = 0.7854, and 5.8.2 gives -0.79 about `viewPlaneNormal`. On a plane with `column_mm` 1.0 and `row_mm` 2.0 the millimetre vectors are (10, 0) and (10, 20), angle `atan2(20, 10)` = 1.1071, rounded 1.11 about `slice_normal`. The pixel-space answer, 0.79, is the rejected implementation. For an axial dragged cell, the sagittal normal (1, 0, 0) rotated by 1.11 about (0, 0, 1) gives (0.4447, 0.8957, 0), and the reversed-sign implementation gives (0.4447, -0.8957, 0).

### N9 Defect. The line-drag gesture is not 5.8.2's rotation gesture, and F-088 cannot draw a rotated line

Plan lines 198-205, 393-397, 404-406, 655-661.

Evidence: in 5.8.2, a pointer within proximity of a rotation point sets `OPERATION.ROTATE` (`CrosshairsTool.js:1657-1679`), and a pointer within proximity of a reference line sets `OPERATION.DRAG` (`:1725-1755`), which translates the other planes (`:1024-1040`, `_applyDeltaShiftToSelectedViewportCameras`). So in 5.8.2 dragging a line moves, and only the dedicated rotation handles rotate, which the plan excludes (406, 415-416). The "Rotation. Adopted" bullet and "as cornerstone's centre rotation does" (657-658) therefore state parity for a gesture that 5.8.2 maps to translation. Ruling 3 requires such differences to be listed. The lines themselves are drawn through `crosshairLines` (393-394), which always returns a horizontal segment and a vertical segment across the viewport (`packages/core/src/crosshair.ts:47-50`). That cannot show another plane's intersection after a rotation, and the plan does not say which plane each line stands for or how the line handle is hit-tested.

Fix: list the gesture difference in "What the specification does not cover" with the three citations above. Define each line in an MPR cell as the intersection with one other MPR cell's plane, computed in Rust (for example through `reference_segment`), state that `crosshairLines` is used only where both lines are screen-axis-aligned, and name where the hit test lives and what it compares.

### N10 Defect. "This story adds no decode, no render" is false under position sync

Plan lines 594-605.

Evidence: by the plan's own rows 464-465, each applied reply scrolls a stack target, which draws a new slice through the existing preview decode path, and moves an MPR plane, which posts a new `/mpr` reslice for each moved cell. At one request per animation frame, a sweep across the source can drive two reslices and several slice decodes per frame. No subject measures that path.

Fix: replace the sentence with the work position sync does cause, and either name a subject (for example the latency of a cursor sweep over the 1 by 3 preset) measured in the end-of-sprint batch, as F-203's ruling 5 does for its own subjects, or record it as open evidence with its acquisition prerequisite.

### N11 Defect. AC13's refusal evidence names suites that cannot observe it

Plan line 507.

Evidence: "Existing link browser suites for the refusal". `link.mjs` and `window-link.mjs` predate MPR cells, and the MPR-cell `/link` refusal is new F-203 behaviour that F-203's own pass 1 ruling assigns "each with a test" (F-203, "Lead rulings for design pass 1", Readout and other consumers).

Fix: cite F-203's refusal test by its acceptance row, or assert the refusal in `cursor.mjs` in the same cell as the cursor observation.

### N12 Defect. Lifecycle challenge: AC6's "leaves no stale cursor" fails when the pointer leaves the source or an MPR target is repainting

Plan lines 470, 483, 500.

Evidence: the ownership row says "a refusal or a dropped reply leaves the last drawn overlay". No row clears the cursor when the pointer leaves the source cell or the grid, so the last cursor stays drawn in every target, which is a stale cursor. The page already clears its own cross in that case (`page.html:4448`, `:9709-9718`). The ticket's "plane identity" is a plane list, which an MPR target does not have. After a reply moves an MPR plane, the `/mpr` repaint is in flight, and the plan does not say whether the next `/cursor` request carries the requested plane or the painted one. The first draws a cursor on an image not yet shown, the second requests the same move again on every frame. F-203's "Back to the stack" ruling (N-S6) adds a mode switch mid-request, which row 470 does not name.

Fix: add state rows for pointer leave (targets clear the cursor), for an MPR target whose `/mpr` reply is pending (state which plane the next request carries and that the overlay is applied only after the matching plane paints), and for a target switching between stack and MPR mode mid-flight. Define the MPR target's ticket identity as its mode, still index or angles, and id set. Extend AC6 with these three cases.

### N13 Smell. "The later-applied reply wins that frame" is nondeterministic

Plan lines 429-431, 471.

Evidence: with linked scroll and the cursor both on, `/link` names `closest_coplanar` by IPP distance (`link.rs:85-93`) and `/cursor` names the nearest slice to the pointer. On a tilted or offset stack these can differ, and arrival order then decides which slice is shown, frame by frame. No test can assert an order-dependent outcome.

Fix: state a precedence, for example that while the cursor is on, its position sync owns the scroll of every cursor target and `/link`'s scroll answer is not applied to them, and add a row that asserts it.

### X1 Nitpick. Small citation and wording slips

Plan lines 144, 377-378, 485, 646.

Evidence: "Tool classes | ~63" is `docs/hld/B-parity-surface.md:25`, and line 24 is "Viewport types | 12" (pass 1 also listed `:24` as verified). `reason_of` is defined at `examples/folder-viewer/src/link.rs:206` and called at `:185`, and the `frame-of-reference` and `no-plane` reasons come from `answer` at `:163` and `:166`, not from `reason_of`. The ownership row says "The JSON reply is written" while the draft reply grammar is text lines (370-373).

Fix: cite `:25`, cite `reason_of` at `:206` and the other two reasons at `:163,166`, and make the reply format one thing.

## Citations verified true

`image_plane.rs:82-87,180-190,182-184,197-204,205-217,218-227`, `link.rs:9-10,18,28,47-49,51-59,61-65,72,77-84,85-93,103-104,113,121-124` (viewport crate), `examples/folder-viewer/src/link.rs:11-23,16,19-21,69,185,190`, `value.rs:49,53-54,67-79`, `serve.rs:599-617,617,2292,4561-4564`, `page.html:7,888,1133-1134,1271,1412,1670-1676,1674,4306,4443,8702,9069,9405-9411,9658-9665`, `crosshair.ts:18-31,38,54,57`, `index.ts:340`, `link.mjs:10,12-14`, `bin/ocelli.sh:70,336-356`, `allocation.json:5549`, `subjects.json:164-236`, `BACKLOG.md:279,358,430,440,441`, `23-performance-rules.md:20-28`, `05-rendering.md:20`, `13-core-types.md:26`, `lib.rs:5-8`, `viewport.md:331-336`, `feature-availability.md:40-41`, `public-api.md:361`, `more.html:160`, `use.html:844`, `ReferenceCursors.js:14,17-23,19,20,21,135-137,274-275,277-310,282-289,291-310,297-299`, `getClosestStackImageIndexForPoint.js:11,24-27,28-56,35,47`, `CrosshairsTool.js:378,572,1064-1071,1072-1077,1078-1088`. `crates/ocelli-viewport/tests/link.rs` and `examples/folder-viewer/tests/preview.rs` exist. Tier rows are present for A, B and C. F-203 is cited by heading throughout, and its pass 1 Readout and open questions ruling 2 are cited consistently.

## Counts

Defects 14 (2 open from pass 1, 12 new), smells 1, nitpicks 1.

Pass 1: 13 defects and 3 smells closed (D13 and D14 closed for their original point, each with a new finding raised), 2 open (D4, D11), 1 nitpick closed.

## Verdict

Not ready. The stack geometry, its fixtures and the half-pixel route are now right and recompute exactly. The MPR half is not yet designable. The wire cannot name an MPR cell's plane or return a moved one, the cache lifecycle is unstated, and the rotation contradicts F-203's pass 2 Oblique ruling, rotates the wrong plane, has no fixture values and claims parity for a gesture 5.8.2 maps to translation. The cursor's enable state is undefined, so position sync as written changes every existing workflow. Revise and re-review, and raise N7 with the F-203 owner before the fix round.
