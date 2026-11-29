F-252 design review: 11 defects, 11 smells, 7 nitpicks, 4 blocking questions.

Reviewed: `.claude/plans/F-252-design.md` (750 lines, status draft, last commit 7c458349 2026-11-24) against branch `sprint/s49` at HEAD 40cc0b87. Read only. cornerstone3D pin confirmed 5.8.2 (`tools/oracle/node_modules/@cornerstonejs/tools/package.json:3`, `core/package.json:3`).

Verdict: not ready to approve, not implementable now. The plan was drafted against a native `/mpr` route that the operator's GPU route ruling of 2026-11-24 superseded before F-203 was implemented. Every MPR part of F-252 (resolution, position sync, rotation, drawing) is designed against a provider that does not exist. The stack-to-stack half is sound in substance, and its fixtures AC1 to AC3 check out by hand. F-203 is also still `in-progress` (`docs/sprints/BACKLOG.md:432`), so `/start-feature` cannot admit F-252 yet regardless.

## Defects

### D1. The MPR cells cannot be resolved by a native `/cursor` route

Plan lines 319-366 (Scope item 2), 443 (consumer map row "F-203 MPR cells"), 521-524 (Approach step 3), 559-561 (source dependencies).

The plan says the route "resolves each MPR cell's current plane, its volume and its Frame of Reference UID through F-203's Rust plane provider beside the `/mpr` route", and the wire names "the file ids the page received from `POST /file` and posted to `/mpr`".

Evidence:
- There is no `/mpr` route. The route match is `examples/folder-viewer/src/serve.rs:618-660` and has `/preview`, `/waveform`, `/file`, `/value`, `/measure`, `/histogram`, `/link`, `/inspect`, `/region`, `/headers` and others, no `/mpr`.
- F-203's plan, "Operator ruling on the GPU route, 2026-11-24" (`.claude/plans/F-203-design.md:1675-1680`): "This SUPERSEDES the native `/mpr` route." Item 6 (`:1715-1720`): "Everything that named the native process falls: the `/mpr` route, the native `VolumeCache`".
- The volume lives only in the browser's volume worker: `examples/folder-viewer/src/volume-worker.js` messages `stage`, `bytes`, `construct`, `plane`, `window`, `resize`, `probe`, `status`, `release` (`volume-worker.js:1084-1098`), backed by `crates/ocelli-wasm/src/volume.rs:3642-3846`.
- F-203 states the contract F-252 must follow (`F-203-design.md:1058-1059`): "F-252's later cursor is to read positions from the worker's volume geometry, never from a page-side copy."
- The "Pointer value and patient position in an MPR cell" provider the plan cites is `volume_probe` in the worker (`F-203-design.md:1013`, `volume.rs:3825`), not a native one.

Proposed amendment, replacing Scope item 2's MPR lines, the consumer map row and Approach step 3:

> The cursor's one interchange value is a patient point, `Pt<World>` in millimetres, computed in Rust and carried by the page as opaque numbers it never combines. A stack source's point comes from `POST /cursor` (`ImagePoint::to_index` then `index_to_world`). An MPR source's point comes from the volume worker. Stack targets are answered by `POST /cursor` from that point. MPR targets are answered by a new `cursor` message in `volume-worker.js`, backed by a new export in `crates/ocelli-wasm/src/volume.rs`, which projects the point onto each MPR cell's held plane, applies the threshold and the image-membership rule, and names the plane move. Both answers are computed from the same point, so the invariant at plan line 473 holds across the two processes. The page compares no UID, projects nothing and converts no half pixel. The source Frame of Reference UID travels with the point as text, and each side compares it with `same_frame_of_reference` (`crates/ocelli-viewport/src/link.rs:51`).

### D2. The boundary and rejected-alternative claims about wasm are false on this tree

Plan lines 410-414 (non-goal), 537-540 (rejected alternative), 609-614 (Boundary and tier).

The plan says "`ocelli-wasm` exposes no reslice or volume surface today", rejects "a new wasm export" as "the same rejection F-203 records", and states "wasm-bindgen: not touched. The local route needs no export."

Evidence:
- `crates/ocelli-wasm/Cargo.toml` declares `volume-worker = ["render-worker", "dep:ocelli-volume", ...]` (the F-203 comment block above it).
- `crates/ocelli-wasm/src/volume.rs:3642-3846` exports `volume_alloc`, `volume_stage`, `volume_construct`, `volume_plane`, `volume_window`, `volume_probe`, `volume_facts`, plus `attachVolumeCanvas`, `resizeVolumeCanvas` and `volumeRecover` (`:4053`, `:4114`, `:4262`).
- F-203 now records the opposite ruling: new exports in a lazily loaded volume module (`F-203-design.md:1682-1693`, item 1 and item 4, "New exports in `ocelli-wasm` only (decision D2)").
- The module has a size record, `ci/wasm-volume-size.json`, first written by HEAD 40cc0b87 at 4,364,767 bytes.

Under D1's amendment, MPR targets need at least one new export. Proposed amendment for "Boundary and tier":

> wasm-bindgen: touched, in `ocelli-wasm` only (D2). New volume-module exports for the cursor projection onto an MPR cell's held plane and for the plane move, each returning a fixed record (no pixel buffer). The module's size is measured against `ci/wasm-volume-size.json` through `scripts/pin_and_size_check.py --accept-volume`, and growth is reported with its attribution. The render, decode and video modules are not touched.

Delete the rejected alternative at plan lines 537-540, and replace the non-goal rationale at 410-414 with D8's amendment.

### D3. F-203's oblique plane cannot be moved through a point or rotated about one

Plan lines 176-182, 198-205, 399-406, 444, 465-466, AC11, AC14.

The plan says "an MPR cell's plane moves through the point" and the line-handle drag "rotates the linked oblique planes about the cursor point".

Evidence:
- `crates/ocelli-volume/src/ortho.rs:530-532`: "The centre is the volume centre whatever the base plane, and the rotation stays centred there: stepping an oblique plane is not part of this story."
- `oblique_plane(volume, base, horizontal_degrees, vertical_degrees)` (`ortho.rs:544-549`) takes no centre and no translation. The centre is always `volume.voxel_world` of the middle voxel (`ortho.rs:569-574`).
- `volume_plane` takes `mode, index, horizontal, vertical` only (`volume.rs:3771-3778`), so the wire offers no other control.

So an oblique target cannot follow the cursor along its normal, and no plane can rotate about a point other than the volume centre, without a new provider in `ocelli-volume`. Proposed amendment, to Scope as a new item and to the Dependencies section:

> Oblique targets need a provider F-203 did not land: `oblique_plane` with an explicit patient-space centre, in `crates/ocelli-volume/src/ortho.rs`, with a fixture citing PS3.3 C.7.6.2.1.1. Until it lands, an oblique MPR target draws the cursor when the threshold admits it and refuses the position sync by name (`oblique-fixed-centre`). The named-plane cells of the 1 by 3 preset are synced through their still index (D10).

Whether that provider is in this story or a follow-up is Q2.

### D4. The rotation design contradicts its parity pin and cannot be represented by F-203's two angles

Plan lines 198-205, 336-345, 399-406, 444, 466, 486, AC14, and the ruling at 742-750.

Evidence, cornerstone3D 5.8.2 `CrosshairsTool.js`:
- The rotation applies only to the *other* viewports: `_getAnnotationsForViewportsWithDifferentCameras` (`:1045`), and `viewportsAnnotationsToUpdate.forEach` transforms each other viewport's `focalPoint`, `position` and `viewUp` (`:1082-1101`). The dragged viewport's camera is not changed. AC14 says the drag "rotates that cell's oblique plane about the cursor point and the other two MPR cells follow", which is the reverse.
- The axis is the dragged viewport's `viewPlaneNormal` (`:1072`) and the centre is `this.toolCenter` (`:1056-1060`), which is a persistent crosshair centre, not a hover position. F-252's cursor follows the pointer (ReferenceCursors semantics), so "the cursor point" moves while the handle is dragged. The plan never says the centre is frozen at drag start.
- The angle is in radians from `vec2.angle` and is rounded to 0.01 rad, `angle = Math.round(angle * 100) / 100` (`:1067-1071`). F-203's wire carries degrees (`volume.rs:3763-3766`).
- The rotation also rotates `viewUp` (`:1090-1096`), so the other cameras roll. F-203's oblique orientation has two degrees of freedom: `rotated_up` about `view_right`, then `display_row` about `rotated_up` (`ortho.rs:566-567`). An orientation has three, so the composition of two drags about different normals is in general not reachable through `(horizontal, vertical)`, and AC14's "the other MPR cells follow" cannot be honoured exactly.
- There is no "line handle". `crosshairLines` returns a horizontal span at `y` and a vertical span at `x` in viewport pixels (`packages/core/src/crosshair.ts:33-52`, `docs/lld/public-api.md:369`). Those lines are not the other planes' intersections, so dragging one rotates nothing a reader can see, and after a rotation they would still be axis aligned while the planes are not. CrosshairsTool's lines are the other viewports' plane intersections (`CrosshairsTool.js:378-380` builds `referenceLines` from `otherViewportAnnotations`).

Proposed amendment: move rotation out of this story (Q2). If the lead keeps it, Scope item 4 must say:

> The drag rotates every other MPR cell about the dragged cell's plane normal, through a centre fixed when the drag starts, and leaves the dragged cell's plane unchanged (`CrosshairsTool.js:1045`, `:1072-1101`). The angle is radians rounded to 0.01 as `CrosshairsTool.js:1071` rounds it, signed by `_isClockWise` (`:1615-1617`), computed in Rust. The rotated planes are described by a full orientation (row and column cosines and a centre) through a new `ocelli-volume` provider, never by the two F-203 angles. The handle is the drawn intersection of each other MPR plane with the dragged cell, computed in Rust by a named function, not an F-088 axis-aligned span.

### D5. The drawing layer the plan names does not exist on MPR cells and is in the wrong units

Plan lines 393-397 (Scope item 3), 484 (Ownership row "Overlay segments").

The plan draws "on the overlay layer the reference lines already use", the `.ref-lines` layer.

Evidence:
- `.ref-lines` is a child of `.stage` in the cell template (`examples/folder-viewer/src/page.html:994-996`). `syncStage` hides `.stage` for every MPR cell (`page.html:7866-7878`, `dom.stage.hidden = true`). The MPR plane canvas lives in `.mpr-wrap` (`page.html:1020`) at `z-index: 3` (`page.html:465-469`). An MPR target therefore has no visible overlay.
- `.ref-lines` is in image coordinates: its `viewBox` is the grey image extent (`page.html:7000-7004`) and it takes the ink layer's rotation and flip transform (`page.html:8389-8394`). `crosshairLines` returns viewport pixels (`crosshair.ts:10`, "Coordinates are viewport pixels"). Drawing one into the other draws the spans in the wrong space, and under F-283's continuous rotation (`imageToClient`, `page.html:10515-10526`, reads `vp.rotation`) the "horizontal" span turns with the image.

Proposed amendment for Scope item 3:

> The cursor draws on a new per-cell SVG layer in viewport pixels, a sibling of `.mpr-wrap` above both the stage and the MPR plane, with `pointer-events: none`. A stack target's reply point is placed through the page's existing `imageToClient` (`page.html:10515`), the layout transform the reference lines and marks already use, and an MPR target's through the facts extent and the plane canvas box that `volumeProbePixel` already reads (`page.html:15371-15380`). `crosshairLines` and `referenceCursor` are then called with the cell's width and height. The layer is cleared whenever the cell leaves or enters an MPR mode.

### D6. The claim that the page has no crosshair is false

Plan lines 213-218.

"a grep of `examples/folder-viewer/src/page.html` finds no crosshair of any kind today."

Evidence: the local pointer cross `#cross-h` and `#cross-v` (`page.html:407-415`), shown in `pointReadout` (`page.html:10574-10582`), hidden by `hideCross` (`page.html:10746-10750`), present since F-207 (`git log -S'function hideCross'` gives d2425050, 2026-11-05). F-203's `volumePoint` feeds the same cross on MPR cells (`page.html:16076-16086`, "so the cross and the readout block read it unchanged"). This is the "local pointer crosshair" the allocation note names (`docs/sprints/allocation.json:5549`).

Proposed amendment:

> The allocation note's "local pointer crosshair" is the existing cross `#cross-h` and `#cross-v` (`page.html:407-415`, `:10574-10582`), which follows the pointer in the viewport under it, stack or MPR, and draws nothing in any other viewport. F-252 keeps it as the source cell's marker and adds the cursor to the other cells.

### D7. The performance claim ignores the work position sync triggers

Plan lines 594-605 ("this story adds no decode, no render and no GPU work").

Evidence: position sync is adopted (plan 176-182). It calls `setImageIdIndex` on stack targets (`ReferenceCursors.js:287-288`) and moves the camera of volume targets (`:306`). In this viewer a stack scroll is a decode and a paint, and an MPR plane move is a `volume_plane` reslice and an upload (`volume.rs:3763-3786`, F-203 consumer map `F-203-design.md:1011-1012`). With an always-on cursor that is per animation frame while the pointer moves.

Proposed amendment:

> Position sync makes each pointer frame a possible scroll of every stack target and a possible reslice of every MPR target. That is hot-path work. One new subject, `viewer.cursor_sync`, is registered in `tools/bench/subjects.json` with a runner, start at the page's `/cursor` post and end at the last target's paint or `facts` reply, measured in the end-of-sprint batch on an idle host. `viewer.scroll_rate` (`subjects.json:188`) and `viewer.mpr_plane_step` (`subjects.json:272`) are re-measured in the same batch.

### D8. The remote question's premise is stale

Plan lines 166-167, 410-414, 695-698, 715-716.

The plan holds the remote route "with F-203's open question 1" and "stays draft on that point alone".

Evidence:
- F-203's open question 1 is settled (`F-203-design.md:1527-1535`): remote volumes follow the worker path, as F-203's phase 2.
- Phase 2 has not landed. The page refuses MPR on a DICOMweb cell, "MPR is not available for a DICOMweb series yet." (`page.html:15389-15390`), the AC25 posture (`F-203-design.md:1118`).
- `/link` already skips remote-owned cells as sources and targets (`page.html:14638`, `:14689`).

So the plan is not draft "on that point alone" (see Q1 to Q4), and the point itself can be answered now. Proposed amendment for Open questions:

> 1. Remote route. Settled by default: a remote-owned cell is neither a cursor source nor a cursor target, as `/link` skips it (`page.html:14638`, `:14689`), and a DICOMweb series cannot enter MPR until F-203 phase 2 (`page.html:15389-15390`). The More row and `use.html` name the cut. When F-203 phase 2 lands, remote MPR cells join through the same worker message without a wire change, and that is a follow-up row, not this story.

### D9. AC10's outside point cannot exist and its boundary is untested

Plan line 504 (AC10) and line 636 (Tests).

"A second point 10.0 mm off the same plane is outside."

Evidence (hand computation from AC1's own geometry): AC1's source has 4 columns at column spacing 1.6, so the page range `x` in `[0, 4]` maps through `to_index` (`examples/folder-viewer/src/value.rs:67-69`) to `i` in `[-0.5, 3.5]` and to world `x = 1.6 i` in `[-0.8, 5.6]`. The target plane is `x = 6.4`, so every source point lies between 0.8 mm and 7.2 mm from it. A 10.0 mm point is not on the source image, so the row names no input and no hand-computed value. There is also no row at exactly 5.0 mm, so the strict comparison (`ReferenceCursors.js:275`) can be mutated to `<=` and every row stays green, which fails section 27.3's "mutate one constant" check.

Proposed amendment for AC10:

> Display-threshold fixture, PS3.3 C.7.6.2.1.1 for the plane distance. AC1's point, 3.2 mm off the sagittal target, draws. A second source page point, stated with its index and world value, lies more than 5 mm off the same target and refuses `threshold`. A third lies exactly 5.0 mm off it in binary `f64`, chosen with power-of-two spacings so the distance is exact, and refuses `threshold`, so a `<=` mutation goes red. Each value is hand-computed in the fixture comment.

### D10. The proposed signatures cannot take an MPR plane, and the named-plane index is integral

Plan lines 256-278, 286-303, 517-520.

Evidence:
- All four functions take `&ImagePlane`. MPR planes are `ObliquePlane` (`ortho.rs:22-37`) and `NamedPlane` (`ortho.rs:331-345`), and `ObliquePlane::pixel_world` is "the one home of the equation" (`ortho.rs:618-627`). Converting into `ImagePlane` goes through `ImageOrientationPatient::new`, which renormalises and orthogonalises (`crates/ocelli-pixel/src/image_plane.rs:38-54`), while `ObliquePlane`'s cosines "are not renormalised" (`ortho.rs:18-19`). That conversion is a second representation of the MPR plane geometry, with different values.
- A named plane's still index is a `u32` (`ortho.rs:379-383`), and the worker refuses a fractional index as `PlaneOutOfRange` (`volume.rs:2805-2806`, `index.fract() != 0.0`). `plane_through_point` returning an `ImagePlane` (plan 277) cannot be applied to a named MPR cell. The plan states no rounding rule, which section 27.3 requires a human to check.
- The fractional index through a point already exists: `HeldPlane::index_through_point` (`crates/ocelli-volume/src/sync.rs:41-69`), used by `SyncScene` (`docs/lld/viewport.md:333-353`). The plan does not mention it.

Proposed amendment for Scope item 1:

> `project_point`, `within_display_threshold` and `nearest_slice_to_point` serve stack planes, `&ImagePlane`, in `ocelli_viewport::link`. MPR planes are answered beside `ObliquePlane::pixel_world` in `crates/ocelli-volume/src/ortho.rs`, through its own inverse, never through an `ImagePlane` copy. A named MPR cell's sync index is `HeldPlane::index_through_point` (`sync.rs:41`) rounded to an integer by a named rule in Rust, with the dead zone tested before rounding, each with a fixture citing PS3.3 C.7.6.2.1.1. `plane_through_point` is dropped.

### D11. Stale citations after F-203, F-283 and later page growth

The `/link` contract is no longer the S46 one. F-283 slice A2 (d87c99b4, 2026-11-25) changed it to a multi-source grammar, `source <cell> <purpose> <uid> <plane>` with `ref`, `cut` and `grid` purposes (`examples/folder-viewer/src/link.rs:11-29`). Plan line 545's "reopens a frozen S46 contract (`docs/sprints/BACKLOG.md:358`)" and line 354's `<shown>` at `link.rs:19-21` no longer describe it. Freezing it from F-252's side still stands.

| Plan line | Cited | Current truth |
|---|---|---|
| 220 | `page.html:888` toggle-reference button | `page.html:962` |
| 220 | handler `page.html:1412`, `:4306` | `referenceButton` at `page.html:1528`, listener `page.html:4679` |
| 221 | tooltip `page.html:1271` | `page.html:1385` |
| 226, 387, 477, 507 | `linkState` `page.html:1670-1676`, `:1674` | `page.html:1787-1793` |
| 232-233 | import map `page.html:7`, use `page.html:8702` | import map at 7 holds, `import("@ocelli/core")` at `page.html:9408` |
| 384 | `pointermove` listener `page.html:4443` | `page.html:4833` |
| 385, 441, 483 | `onPointerMove` `page.html:9069` | `page.html:9854` |
| 388, 441, 483 | `schedulePreview` `page.html:9405-9411` | `page.html:10232-10235` |
| 389 | F-263 comment `page.html:1133-1134` | `page.html:1244-1247` |
| 349, 448 | `clampedImagePoint` `page.html:9658-9665` | `page.html:10488-10495` |
| 559 | plane tokens `page.html:1670` | `planeToken` `page.html:14566-14570` |
| 223, 442 | `serve.rs:617` `/link` | `serve.rs:642` |
| 224, 485 | route comment `serve.rs:2292` | `serve.rs:2638` |
| 320, 441 | route table `serve.rs:599-617` | `serve.rs:618-660` |
| 381, 639 | `LINK_BODY_CAP` `serve.rs:4561-4564` | `serve.rs:4957-4961` |
| 323 | `plane_from_token` `link.rs:69` | `examples/folder-viewer/src/link.rs:81` |
| 325 | body discipline `link.rs:11-23` | `link.rs:11-29`, multi-source grammar |
| 377 | `reason_of` `link.rs:185` | `link.rs:306` |
| 353, 614 | `from_index` reply `link.rs:190` | `link.rs:290` |
| 229 | `packages/core/src/index.ts:340` | `index.ts:351` |
| 144, 645 | `B-parity-surface.md:24` "Tool classes" | line 25. Line 24 is "Viewport types" |
| 252, 673 | `docs/lld/viewport.md:331-336` | "Linked viewports" starts at `viewport.md:355` |
| 485, 503 | `viewport.md:335-336` | the no-state sentence is at `viewport.md:358-359` |
| 677 | `docs/lld/public-api.md:361` | `public-api.md:369` |
| 445, 502, 684 | `use.html:844` | `use.html:854` |
| 549-551 | F-203 "pending" at `BACKLOG.md:430`, deps at `:440` | F-203 `in-progress` at `BACKLOG.md:432`, F-252 row at `:442` |
| 417, 660 | F-253 at `BACKLOG.md:441` | `BACKLOG.md:443` |
| 574-578 | `bin/ocelli.sh:336-356`, `:355-356` | arm at `bin/ocelli.sh:322-405`, `link.mjs` at 367, `window-link.mjs` at 387-388, `mpr.mjs` at 395 |
| 600-601 | "the two MPR subjects F-203's ruling 5 registers" | registered: `viewer.mpr_first_plane` `subjects.json:260`, `viewer.mpr_plane_step` `:272` |

Citations that still hold: `image_plane.rs:82-87`, `:180-190`, `:182-184`, `:205-217`, `:218-227`. `crates/ocelli-viewport/src/link.rs:9-10`, `:18`, `:28`, `:47-49`, `:51-59`, `:61-65`, `:72`, `:77-84`, `:85-93`, `:113`, `:121-124`. `value.rs:49`, `:53-54`, `:67-79`. `crates/ocelli-volume/src/lib.rs:5-8`. `crosshair.ts:18-31`, `:38`, `:54`, `:57`. `more.html:160`. `feature-availability.md:40-41`. `allocation.json:5549`. `tests/browser/link.mjs:10-14`. `tests/preview.rs` exists. The HLD lines (`05-rendering.md:20`, `23-performance-rules.md:20-28` and `:26`, `13-core-types.md:26`). Every cornerstone line cited (`ReferenceCursors.js:14,17-23,135-137,274-275,277-310`, `getClosestStackImageIndexForPoint.js:24-56,35,47`, `CrosshairsTool.js:378,572,1064-1088`).

Proposed amendment: re-cite every row above by grep at the re-draft, and cite page functions by name beside the line, because `page.html` (16,227 lines) moves under every same-sprint writer.

## Smells

### S1. No activation control, and an always-on position sync changes existing workflows

Plan lines 242-245, 424-435, AC5, AC7. The plan speaks of the cursor's "enable state" but never defines a control, a default, a tooltip or a preference. cornerstone's `ReferenceCursors` is a tool that must be activated, and its sync runs only while it is (`ReferenceCursors.js:135-137`). An always-on cursor with position sync scrolls every same-frame stack and reslices every MPR cell whenever the pointer crosses any cell, which is a change to existing hover behaviour, so AC7 and "Existing S46 to S48 workflows ... are not modified" (plan 424-425) cannot both hold. Amendment: a toolbar toggle, default off, with its tooltip in the tooltip table (`page.html:1385` pattern), a browser row asserting that hover scrolls nothing while it is off, and AC7 restated against the off state. This is Q3.

### S2. An MPR source point is quantised to pixel centres

`volume_probe(handle, viewport, column: u32, row: u32)` (`volume.rs:3825`) and `ObliquePlane::pixel_world(column: u32, row: u32)` (`ortho.rs:626`) take integer pixels, and `volumePoint` reports `pixel.column + 0.5` (`page.html:16076-16086`). An MPR source therefore emits the patient point of the pixel centre, not the pointer. Amendment: either a fractional `(c, r)` entry beside `pixel_world` in Rust, or a stated difference from cornerstone's continuous `canvasToWorld`, with the bound left for the implementer to measure.

### S3. The MPR side has no Frame of Reference in any reply

The worker holds the volume's UID (`volume.rs:3459-3483`) but the facts record (`volume.rs:3836-3846`, decoded at `volume-worker.js:596-606`) and the probe record (`volume-worker.js:612-622`) carry none. A stack-to-MPR cursor across two series needs a Rust comparison. Amendment: the source UID is sent with the patient point and compared in the worker by `same_frame_of_reference`, with a refusal row for a mismatched series beside the preset.

### S4. The tier answer is attribute-only for a feature that re-renders

Plan lines 503 (AC9) and 620-627. The overlay is DOM and tier-independent, but position sync on an MPR target is an F-203 plane draw, which is tier-specific (F-203 Boundary and tier, `F-203-design.md:1374-1431`, tier B oversize planes refuse `OrthoError::Upload`). A headless run resolves tier C only (`F-203-design.md:2144`, slice E pass 2 ruling D1). Amendment: declare the cursor geometry and overlay as attribute-only on A, B and C, and declare that an MPR target's plane move inherits F-203's three tier rows, refusals included, unchanged.

### S5. Rows the crate functions cannot test

Plan line 638 puts "missing frame of reference" and "`outside` against Rows and Columns" at the crate level, but none of the four signatures (plan 261-277) takes a UID or a page extent. The `outside` rule is in page coordinates through `value.rs:53-54`, which is in the example crate, not `ocelli-viewport`. Also no fixture covers the 0.5 mm dead zone or the named-plane rounding (D10). Amendment: move those two refusals to the route test, and add hand-computed crate fixtures for the dead zone (0.49 and 0.5 mm, absolute, signed both ways) and the rounding rule.

### S6. AC14 has no values, no unit and no DICOM section

AC14 (plan 508) promises "one named drag has its angle hand-computed" but states no drag, no angle, no unit and no section. cornerstone's angle is radians rounded to 0.01 (`CrosshairsTool.js:1067-1071`). Amendment, if rotation stays: name the centre, the two canvas points, the expected `vec2.angle` in radians, the rounded value, the sign from `_isClockWise` (`:1615-1617`) and the expected rotated cosines, cite PS3.3 C.7.6.2.1.1 for the rotated plane, and add a mutation row that flips the sign.

### S7. The `/cursor` cap needs the header-time check too

Plan lines 378-381. Per-path caps are enforced before the body is read in `parse_header` (`serve.rs:3953`, the `/link` arm). Amendment: name both sites, the constant beside `LINK_BODY_CAP` (`serve.rs:4957-4962`) and the header-time arm, with a route test over the cap.

### S8. The wasm size record is not in the verification plan

Once D1 and D2 put exports on the volume module, the user's floor rule (no wasm growth past budget) applies through `ci/wasm-volume-size.json`. Amendment: add `bin/ocelli.sh wasm-volume` and the `--accept-volume` measurement to "Verification and evidence reuse", with the growth attributed.

### S9. The target set is not defined

AC5 says "each linked target", while the plan says the cursor is independent of F-209 links (plan 242). Amendment: targets are every shown cell other than the source that is not remote-owned and that shows a stack image with a plane token or an MPR plane with a held residency. The rule is stated once in the page's request builder, with a browser row for an empty cell and for a remote cell.

### S10. The estimate does not cover the work as scoped

3w (plan line 6) for: four crate functions and five fixtures, a new route with tests, a page state machine and a new overlay layer, new volume-worker messages and wasm exports with a size record (D1, D2), an `ocelli-volume` oblique provider with a centre (D3), rotation with a full-orientation provider (D4), and a browser suite over the MPR preset. For comparison, F-203 was estimated at 6w, needed 12 review passes on slice D alone (`F-203-design.md:1954-2107`) and is still `in-progress`. Reviewer judgement, not a measurement: the stack and named-plane cursor alone is a plausible 3w in four slices (crate and fixtures, route, worker export, page and browser suite). Rotation and oblique sync are each a further multi-week slice. Amendment: split rotation (and oblique centre sync) into its own F-ID, depending on F-252 and on the new `ocelli-volume` provider, and re-estimate F-252 by the lead after the split.

### S11. Story checks must mirror the gate arm

Plan lines 584-587 list only `node .../cursor.mjs`. The `viewer-browser` arm builds the render, decode and volume packs and the trap builds before any suite (`bin/ocelli.sh:337-363`), and the page helpers have vitest suites (`examples/folder-viewer/src/page-volume.test.ts`). Amendment: the per-slice check runs the arm's build chain, `cursor.mjs` in the arm's position after `mpr.mjs` (`bin/ocelli.sh:395`), and the vitest file for any new page helper, and the plan says whether `cursor.mjs` needs a `--browser` variant (`mpr.mjs` and `link.mjs` have none).

## Nitpicks

- N1. Plan line 464 cites `getClosestStackImageIndexForPoint.js:11,24-27` for keeping the shown slice. The keep is `ReferenceCursors.js:287`, `if (closestIndex !== viewport.getCurrentImageIdIndex())`.
- N2. Plan line 294 cites `link.rs:103-104` for the inverse read-back. That is the doc comment. The code is `link.rs:149`.
- N3. Plan line 288 cites `image_plane.rs:204` for `apply`. Line 204 is `index_to_world`'s signature. `apply` is `Transform::apply` in `ocelli-core`.
- N4. Plan line 309, `|n . (p - IPP_k)|`, does not say which `n`. cornerstone uses each image's own plane normal (`getClosestStackImageIndexForPoint.js:15-21`). State "each slice's own `slice_normal`".
- N5. Plan lines 129-131 list the `shadow` and `disableCursor` defaults with no disposition. Say adopted, differed or not applicable.
- N6. Plan lines 331-332, `target <cell> <uid> <plane> [<plane> ...]`, has one UID for the list, while `/link` pairs a UID with every plane (`link.rs:15`). Mirror `/link` or say why not.
- N7. Plan lines 637 and 640 place AC14's fixture "crate or route test beside F-203's plane provider". F-203's provider is in `ocelli-volume` and `ocelli-wasm`, not a route. Name the crate.

## Acceptance inventory, row by row

| Row | Testable | DICOM section and hand values | Notes |
|---|---|---|---|
| AC1 | yes | PS3.3 C.7.6.2.1.1 and 10.7.1.3, values verified by hand: source `(3.2, 0.8, 10.0)`, projection `(6.4, 0.8, 10.0)`, target normal `(0,1,0) x (0,0,-1) = (-1,0,0)`, index `(0.5, 12.5)`, page `(1.0, 13.0)`, inside 3 by 25, 3.2 mm. Wrong pairs `(2.0, 6.25)` and `(1.0, 6.25)` verified | sound |
| AC2 | yes | Table C.7-10, values verified (index 1 against tag 2, tie to 1). The walk agrees for a shown index of 0 or 2 | sound |
| AC3 | yes | Table C.7-10, values verified (2 against 6, 3, 3) | sound |
| AC4 | partly | FoR and spacing rows are route rows, not crate rows | S5 |
| AC5 | yes once S9 and S1 are fixed | browser | target set undefined |
| AC6 | yes | browser | MPR targets also need the residency id and generation the F-203 replies carry (`page.html:16044-16057`) |
| AC7 | conflicts with always-on sync | regression | S1 |
| AC8 | yes | docs | line 854, not 844 |
| AC9 | declaration incomplete | none needed | S4 |
| AC10 | no | point unreachable, no boundary | D9 |
| AC11 | not on this tree | MPR provider missing | D1, D3, D5, D10 |
| AC12 | not on this tree | as AC11 | also needs a layout with a stack cell beside the 1 by 3 preset, which a 1 by 3 layout cannot hold |
| AC13 | yes | browser | the `/link` MPR refusal exists (`page.html:14694-14697`, reason `mpr`) |
| AC14 | no | no values, no unit, semantics reversed | D4, S6 |

Tier answers: A, B and C are each declared (plan 620-627), all three "full". See S4 for the MPR re-plane.

## Boundary and the page

Nothing in F-252 needs pixels to cross the boundary, under the plan or under D1's amendment. Every proposed record is a point, an index, a refusal name or a plane description. Arithmetic in the page is avoidable: the page today already maps client positions to stack image points (`clientToImage`, `imageToClient`, `page.html:10497-10526`) and to MPR plane pixels (`volumeProbePixel`, `page.html:15371-15380`), and those display-layout transforms are the only page arithmetic D5's amendment uses. The forbidden cases the re-draft must rule out by name: a page-side UID comparison, angle accumulation in `vp.mprHorizontal` and `vp.mprVertical` after a drag, and rounding a plane index in JavaScript.

## Open questions and rulings

| Item | State |
|---|---|
| Plan Q1 to Q4 (rulings 1 to 4 of 2026-11-23) | Ruled, but rulings 1 and 4 assumed the native `/mpr` provider. Ruling 1 (`/cursor`) still fits stack targets. Ruling 4 (MPR from the start) now needs Q1 below |
| Plan Q5, ruling 5 (remote) | Answerable now by default, D8 |
| Design pass 1 rulings (D2, D3, D5, D10, S2, D4) | Carried. D3's MPR half needs D3 and D10 here |
| Rotation ruling, 2026-11-24 | Not implementable as written, D4 |

Blocking questions:

- **Q1. Where MPR cursor geometry runs.** Decision needed from the lead: confirm D1's architecture, a patient point as the interchange, stack targets answered by `POST /cursor`, MPR targets answered by a new volume-worker `cursor` message and export, as F-203's own rule (`F-203-design.md:1058-1059`) and the operator's GPU route ruling require, with the volume module's size growth accepted under `ci/wasm-volume-size.json`.
- **Q2. Rotation and oblique sync in or out.** Decision needed from the lead: either split cursor-line rotation and oblique-target position sync into a new F-ID that also lands an `ocelli-volume` oblique provider with an explicit centre and a full orientation, or keep them and rewrite Scope item 4 and AC14 to cornerstone's semantics (D4) with the estimate raised. The reviewer recommends the split.
- **Q3. Activation.** Decision needed from the lead or operator: whether the cursor is a toggled tool (recommended, default off, like `ReferenceCursors`), and whether position sync is on by default when it is enabled. AC7 depends on the answer.
- **Q4. Named-plane rounding.** Decision needed from the lead: the rule that turns `HeldPlane::index_through_point`'s fractional index into F-203's integral still index (nearest, with the tie direction stated), its order against the 0.5 mm dead zone, and the refusal at the volume's edge, since `volume_plane` refuses a fractional or out-of-range index (`volume.rs:2805-2806`).

## Readiness

Not ready to approve. Re-draft against the F-203 tree as delivered (D1 to D5, D10), correct the false claims (D6 to D9, D11), answer Q1 to Q4, and hold implementation until F-203 is `done` in `BACKLOG.md`.
