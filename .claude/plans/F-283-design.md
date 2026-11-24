# F-283, Rotation, advanced magnify, slice intersection and overlay grid controls in the showcase

**Status**: draft
**Epic ref**: E38.71
**Sprint**: S49
**Estimate**: 5w

## Normative source, transcribed

The HLD is thin on viewer features and says nothing about rotation gestures,
magnify lenses, slice intersection lines or overlay grids. What it does say,
quoted:

Appendix B, parity surface (docs/hld/B-parity-surface.md 20, 24-31):

> Measured from cornerstone3D v5.8.9 source. The accompanying backlog maps each of these to the story that covers it.

> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |

The oracle pins the reference at exactly 5.8.2, because "v5.8.9 does not
exist" (docs/hld/DEVIATIONS.md D-11, row at line 28). The four reference
tools are read at that pin under tools/oracle/node_modules/@cornerstonejs/tools/dist/esm.

HLD 19, render graph (docs/hld/19-render-graph.md 36):

> **Dirty tracking.** A viewport re-renders only when camera, VOI, slice, segmentation or data changed. Everything else is a no-op frame.

HLD 3, crate table (docs/hld/03-architecture-and-crates.md 38):

> | ocelli-viewport | Viewport and scene model, camera, presentation state | yes | yes |

HLD 27.2 R3 mandates a fixture for pixel or geometry arithmetic, cited by
F-263's plan for the same reason here.

The LLD carries the camera model this story renders through.
docs/lld/viewport.md 18-20:

> | `View` | Pan, zoom, rotation, the two flips, column and row millimetres, and the column and row index shift |
> | `Zoom` | A scale about the fitted centre. Not a bare `f64` beside `Radians` |
> | `Radians` | A clockwise angle on the y-down canvas |

docs/lld/viewport.md 30-40, the mapping order, quoted in part:

> 3. Rotation is clockwise on the y-down plane. A quarter turn sends `(dx, dy)` to `(-dy, dx)`.

> `fit` sets pan to zero and zoom to 1. It keeps rotation, flip, spacing and the index shift. The scale is the largest one that places the axis-aligned bounds of the transformed image inside the canvas.

The reference tools, cited at the 5.8.2 pin:

- `PlanarRotateTool.js` 17, the wheel step: `const angle = wheel.direction * 10 * (invert ? -1 : 1);`. `wheelListener.js` 18: `const direction = spinY < 0 ? -1 : 1;`, so scroll down gives direction 1. `PlanarRotateTool.js` 34: the drag angle comes from `angleBetweenLines` of the start and current points about the element centre, and the sign flips at 39 to 44 when `vec3.dot(viewPlaneNormal, cross) > 0`, the cross-product law.
- `AdvancedMagnifyTool.js` 22: `const MAGNIFY_VIEWPORT_INITIAL_RADIUS = 125;` and 37-39: `radius: 125, zoomFactor: 3, zoomFactorList: [1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5]`.
- `SliceIntersectionTool.js` 25-31, the defaults: `showCurrentSliceLine: true`, `showSlabThickness: true`, `showBoundaryLines: false`, `showIntermediateLines: false`, `draggable: true`, `rotatable: true`, `slabThicknessControls: true`.
- `ReferenceLinesTool.js` draws the source viewport's image corners as lines in the targets through `getViewportImageCornersInWorld` (20-34).
- `OverlayGridTool.js` 13-15: its configuration is `sourceImageIds: []` and nothing else, one line set per source image.

The provider this story reuses, docs/lld/viewport.md 335 and 358-359:

> `link` holds the geometry of linked scroll and reference lines over a list of planes that need not be uniformly spaced, which `SyncScene`'s `HeldPlane` cannot describe. F-209 added it.

> `reference_segment(source, target)` is where the source plane cuts the target, as two `Pt<Index>` in the target's index space, column `x` and row

## What the specification does not cover

The HLD names no viewer tool behaviour, so every behavioural decision below
comes from the carried F-263 phase 2 design, the operator rulings it records,
and the 5.8.2 reference. Specifically the HLD does not cover:

- The rotation drag law and its sign convention. F-263's S3 decides it,
  quoted in Scope. The HLD says only that `View` carries rotation and that
  `Radians` is "A clockwise angle on the y-down canvas"
  (docs/lld/viewport.md 20).
- The lens radius, factor list and sampling rule. F-263's S10 decides them
  from the reference's constants (AdvancedMagnifyTool.js 22, 37-39).
- The slice intersection and overlay grid scope cuts, which F-263's N6, S8
  and D8 decide against the reference's wider surface.
- The `/link` body growth and its cap, F-263's D8.
- Tier answers for a 2D-canvas page feature. The HLD's tier table governs
  GPU features. This story adds no GPU path, so the tier rows below answer
  from the D-07 requirement to declare a CPU answer rather than from an HLD
  sentence about these controls.

## Problem and reproducer

This is a new feature story. The showcase viewer today has:

- A Rotate 90 button (`#rotate`, page.html 875) whose click handler adds a
  quadrant step, `vp.rotation = (vp.rotation + 90) % 360;`
  (examples/folder-viewer/src/page.html 4206), and whose per-viewport state
  starts at `rotation: 0` (page.html 1948). There is no drag rotation and
  no wheel rotation.
- A Magnifier toggle (`#toggle-mag`, page.html 880) that follows the pointer
  and copies drawn pixels through `drawImage` (the general branch's rotate
  at page.html 9986 and copy at 9990, the one-to-one branch from 9945).
  There is no placed, persistent, resizable lens.
- Reference lines drawn from the outlined viewport only, through `POST
  /link` with one `source` line and one `target` line per target
  (examples/folder-viewer/src/link.rs 241 and 261, the reply builder
  link.rs 130-148). There is no slice intersection toggle and no overlay
  grid.

Reproducer. Open a folder holding three series that share one Frame of
Reference UID (axial, sagittal and coronal stacks) in the 3 by 3 layout,
choose a navigation tool, and try to drag-rotate the picture, to place a
magnifier lens that stays, or to see where another viewport's plane cuts the
one under the pointer. None of the three exists. The reference has all
four: PlanarRotateTool, AdvancedMagnifyTool, SliceIntersectionTool and
OverlayGridTool at the 5.8.2 pin, cited in the transcription.

The story exists because the operator carried F-263's retained phase 2 scope
to F-283 at the S48 close (docs/sprints/AS_BUILT.md 6374) and the backlog
row (docs/sprints/BACKLOG.md 453) allocates it at 5w with dependencies
F-263, F-246, F-202 and F-245.

## Scope, API and compatibility

### In scope, carried from F-263 phase 2

The wording is F-263's phase 2 scope (.claude/scratch/S49-design-extracts/
F-283-from-F-263.md lines 3-105, from .claude/plans/F-263-design.md
1005-1107), renumbered. Line references into page.html are re-measured on
today's tree, because the file has grown since F-263's plan was written.

1. **Planar rotate** (`tool-rotate-planar`, NAV). The rotation is absolute
   (S3): the rotation at drag start plus the swept canvas angle, by the
   reference's law, sign from the cross product, applied to `vp.rotation`
   in degrees. Sign convention, stated once: `vp.rotation` is the CSS
   stage rotation, positive clockwise on screen, which the existing 90
   step at page.html 4206 already writes. The pointer's swept angle is
   measured counter-clockwise positive on screen, and the image follows
   the pointer, so a pointer sweep of +30 degrees counter-clockwise gives
   `vp.rotation = 330`. The drag of AC1, from (473, 200) to (473, 100)
   around (300, 200), gives `vp.rotation = 330`, not 30. The written
   angle is normalised
   `vp.rotation = ((Math.round(r + a) % 360) + 360) % 360`, so a sweep
   past 0 or a drag to -90 lands on 270 and the quadrant equality tests
   at page.html 9962-9969 and 7619-7627 still match. The whole-degree
   rounding is a stated departure from the reference, which keeps the
   swept angle continuous (PlanarRotateTool.js 69), made so those
   equality tests on whole quadrants hold. The wheel steps
   10 degrees per notch, scroll down adding 10
   (wheelListener.js 18, PlanarRotateTool.js 17). The general-angle fit
   extends the page's own `fitScale` (page.html 7528-7536), which today
   knows only the `turned` swap, with a pure helper
   `rotatedExtents(width, height, degrees)` that `fitScale` calls. It
   returns the rotated bounding box `w * abs(cos a) + h * abs(sin a)` by
   `w * abs(sin a) + h * abs(cos a)` over the aspect-corrected sizes
   `vp.imageWidth * vp.aspectX` and `vp.imageHeight * vp.aspectY` the
   function already computes, keeping the exact `turned` swap at
   multiples of 90 so those answers stay bit-equal. A cross-check case
   pins the page helper against `View::fit` and `View::physical_bounds`
   (crates/ocelli-viewport/src/view.rs 184-194, 386-401) on the same
   columns, rows, spacing and angle at 0, 30, 90 and 210 degrees,
   including an anisotropic aspect. Hand-computed fixture for the
   synthetic's aspect-corrected picture, 128 by 134.4 (`96 * 1.4`, from
   the Pixel Spacing `0.7\0.5` of src/synthetic.rs 43 through
   `greyAspect` at page.html 5521-5525, PS3.3 10.7.1.3 naming element 0
   the row spacing that scales the vertical extent): at 30 degrees the
   extents are `128 * cos 30 + 134.4 * sin 30 = 178.05125168440813` by
   `128 * sin 30 + 134.4 * cos 30 = 180.39381426862855`, and at 210
   degrees the same within 1e-12, because `abs(cos 210) = cos 30` and
   `abs(sin 210) = sin 30`. The device grid of `oneToOneExtents`, 91 by
   96 (`page.html` 7576-7583, `round(128 * 0.5 / 0.7) = 91`), is a plain
   formula case only, `91 * cos 30 + 96 * sin 30 = 126.80831174438393`
   by `91 * sin 30 + 96 * cos 30 = 128.6384387633061` within 1e-12.
   `fitScale` never receives that pair. The providers for this item are
   page-local: `vp.rotation` (page.html 1948), the stage transform at
   page.html 7785, and the pointer mapping through `clientToImage` and
   `imageToClient` (page.html 9667-9682, 9684-9696).
   `View::set_rotation` (crates/ocelli-viewport/src/view.rs 145-148)
   and `Parsed::Rotate` (crates/ocelli-viewport/src/commands.rs 644)
   have no caller in examples/folder-viewer/src today (grep), so the
   local page reaches no Rust rotation, and the only remote rotate path
   is `remoteViewAction(vp, "rotate")` (page.html 4204), which this
   story refuses on a remote cell. The quadrant-only resample in
   `oneToOneBuffer` (page.html 7612-7626) stays quadrant-only (S3): the
   one-to-one buffer is only reached at multiples of 90, because a held
   one-to-one mode exits at a non-quadrant angle to Fit and can be
   re-entered only at a quadrant, and entering one-to-one while the
   rotation is not a multiple of 90 refuses with the named sentence
   through the `zoomRefusal` field (page.html 1956, written at 8232-8241).
   The general angle renders through the stage transform, which already
   carries `rotate(vp.rotation deg)` at page.html 7785. The corner letters
   stay hidden for any non-zero rotation, as the `turnedOrFlipped` guard
   at page.html 8055 already does. The plain
   magnifier keeps its current behaviour: its general branch
   (page.html 9986-9990) follows any rotation through the 2D context
   transform and its one-to-one branch keeps the quadrant mapping at
   page.html 9962-9969, and the advanced lens is the tool that samples
   from the image's own bytes at any angle. Rotate 90, flip,
   reset and the measurements are unchanged.
2. **Advanced magnify** (one control, the existing `#toggle-mag` at
   page.html 880, whose advanced arm gains the placed lens. The advanced
   lens is a mode of that toggle, not a `TOOLS` entry). Clicking with the advanced magnify control places a lens of
   radius 125 canvas pixels that stays, is draggable and resizable, and
   re-renders its disc from the image's own grey bytes when an input
   changes, not by copying the drawn canvas. The lens redraws only when
   its position, radius, factor, the frame, the window or the view
   changes, and draws nothing on a pointer move that changes none of
   them. The factor comes from the reference's
   list 1.5 to 5 in 0.5 steps (AdvancedMagnifyTool.js 39) and is validated
   in the advanced arm this story adds beside the magnifier's `updateMag`
   (page.html 9923). The carried F-263 wording named `magnifyCircle`'s
   advanced arm, and no such function exists in the tree today (grep over
   examples/folder-viewer/src finds none), so the name is dropped and the
   arm is new work here, and is relative to the viewport
   zoom as the reference's is (S10). The sampling rule (S10), stated in
   CSS pixels with the device ratio applied once, as the magnifier
   applies it through its backing size and power (page.html 9931-9943):
   one lens pixel at CSS offset `(dx, dy)` from the lens centre samples
   the image point reached by dividing the offset by the factor and
   mapping the result through `clientToImage`'s inverse transform about
   the lens centre's image point, the rotation by `-vp.rotation`, the
   flips and the per-axis division by `vp.scale * vp.aspectX` and
   `vp.scale * vp.aspectY` (page.html 9667-9682), so the lens shows
   image radius `125 / (scale * factor)` stored pixels. The lens samples
   nearest only. While F-246's linear display interpolation is selected,
   the lens reports linear unavailable in the lens with a named sentence
   and keeps sampling nearest, until F-246's Rust provider serves the
   lens region. No browser smoothing of windowed bytes is used, because
   blending already windowed and rounded bytes in the browser is the
   order F-246 rejects (.claude/plans/F-246-design.md 378, 68). The
   nearest centre rule is `floor(image offset + 0.5)` on each axis.
   Hand-computed fixture for the synthetic at viewport scale 1, factor 2
   and device ratio 2, the scale reached by writing `vp.scale = 1`
   through `activeViewport()` in the browser case, the page state write
   video.mjs 352 uses: the lens centre placed at the image point (64,
   48), the lens backing pixel at device offset +48 from the centre,
   CSS offset +24, samples the image point (76, 48), the ring's edge at
   700 HU, which the file window centre 40 width 400 `LINEAR` draws as
   the grey byte 255 (PS3.3 C.11.2.1.2.1, 700 HU is above
   `40 - 0.5 + (400 - 1) / 2 = 239`). The lens pixels from CSS offset
   +26 outward to +52, device offsets +52 to +104, sample image points
   (77, 48) to (90, 48), inside the lung at 82 plus or minus 8, -800 HU,
   drawn as the grey byte 0 (-800 HU is at or below
   `40 - 0.5 - 199.5 = -160`). Odd +25, image offset +12.5, the tie
   between column 76 and column 77, resolves by the nearest centre rule
   to column 77 and its grey byte 0. A rotation row: at 30 degrees the
   lens pixel at CSS offset (24, 0) from the same centre samples the
   image point (74.392304845413264, 43.714285714285715) within 1e-9,
   `12 * cos 30` across and `12 * sin 30` down divided by aspectY 1.4,
   where the uncorrected rule would sample along the stored row. An
   anisotropic row: a vertical lens CSS offset +33.6 samples row 60
   (`33.6 / (1 * 1.4 * 2) = 12` image rows), the ring's edge, where the
   aspect-uncorrected rule would land at row 64.8, citing PS3.3
   10.7.1.3 for the spacing order. The plain magnifier and
   its copy behaviour are unchanged.
3. **Slice intersection** (the `#toggle-sliceinter` button, per-viewport
   state `vp.sliceInter`, outside `TOOLS`). When on in a viewport, that
   viewport draws the plane cut of every other visible
   viewport through `POST /link`'s multi source body, one `source` line
   per requesting viewport, the reply carrying the source cell per
   result, so one request answers every ordered pair. Dragging a cut
   line scrolls the cut's source viewport, and only when `links.scroll`
   is on do targets follow, and only the active source scrolls targets,
   which on the wire is the page applying an answer's index only when
   the answer's source cell names the active viewport's cell.
   Double clicking a cut jumps the target viewport to the cutting frame
   with `showIndex`. The reference's `rotatable`, `showIntermediateLines`
   and `showBoundaryLines` are not built (N6, the defaults at
   SliceIntersectionTool.js 27-31). Slab thickness is named a gap (S8,
   the round 1 S4 ruling). A viewport whose plane does not cut the
   toggled viewport draws none of its lines and the reason names it.
   While the toggle is on, the viewport's ref-lines layer is not drawn,
   so no line is doubled.
4. **Overlay grid** (the `#toggle-overlaygrid` button, per-viewport
   state `vp.overlayGrid`, outside `TOOLS`). When
   on, the viewport draws each source image's plane line of every other
   visible viewport's series, one `source` line per image, computed by
   `reference_segment`, refused past the page-side `LINK_SOURCES` count
   with the count named, and drawing nothing on a parallel target. The reply
   names each result's source image by its SOP Instance UID (D8). The
   equal-division grid is not built. The reference's tool takes
   `sourceImageIds` and nothing else in its configuration
   (OverlayGridTool.js 13-15).
5. **The multi-source link grammar and bounds** (D8, S1). Today's body
   is one `source <uid> <token>` line (link.rs 241-246) and one or more
   `target <cell> <shown> <scroll> (<uid> <token>)*` lines (link.rs
   261-284), answered by `{"targets":[...]}` in body order (link.rs
   130-148). The grown grammar: the body is one or more
   `source <cell> <uid> <token>` lines followed by the target lines as
   they are today. `<cell>` is the requesting viewport's cell, at most
   `COUNT_FIELD_CHARS = 10` digits (link.rs 40) with value at most 8
   (`MAX_SIDE = 3`, `CELLS = 9`, link.rs 50-52). `parse`
   refuses a source line with any field past `<token>`, a `<cell>` past
   8, more than `LINK_SOURCES` source lines, and a target line whose
   `<cell>` equals any source line's `<cell>`, which keeps the self
   pair out of the cross product. Every target line pairs with every
   source line. The reply is
   `{"sources":[{"cell":<cell>,"uid":"<uid>","targets":[...]}]}` with
   one entry per source line in body order, each target entry carrying
   the same fields today's answer carries plus its target cell, so a
   result is attributed to its source on the wire. The scroll answer
   applies per pair: a target line's scroll flag gates every source's
   answer for that target, and the page applies an answer's index only
   when the answer's source cell names the active viewport's cell,
   which is the wire form of "only the active source scrolls targets".
   The toggles ride the existing scheduled request and its one ticket
   (linkState.ticket, page.html 1674, 13441), so a second send never
   drops a first reply (page.html 13460), and `linkWanted`
   (page.html 13387-13389) grows to want the request when any
   viewport's `sliceInter` or `overlayGrid` holds. `link.rs` declares
   `LINK_SOURCES`, the most `source` lines one body may carry, set to
   `FRAME_LIST_CAP = 65536` (examples/folder-viewer/src/preview.rs 132),
   the same bound a target line's image list already takes. The page
   counts its own source lines before sending and refuses past
   `LINK_SOURCES` with the count named. The `LINK_BODY_CAP` expression
   at serve.rs 4563 becomes
   `LINK_SOURCES * LINK_SOURCE_LINE_MAX + LINK_TARGETS *
   LINK_TARGET_LINE_MAX`. The grown source line is
   `6 + 1 + 10 + 1 + 64 + 1 + 296 + 1 = 384`, so
   `LINK_SOURCE_LINE_MAX = 384` and the cap is
   `65536 * 384 + 8 * 23724049 = 214958216`, below `BODY_CAP` (serve.rs
   45, a 1 GiB bound) through the existing const assert at serve.rs
   4564. The other term values are today's:
   `LINK_TARGET_LINE_MAX = 23724049` from `UID_MAX_CHARS = 64`
   (preview.rs 136), `TOKEN_MAX_CHARS = 296` (link.rs 46-49,
   `11 * 24 + 2 * 10 + 12`) and `FRAME_LIST_CAP = 65536` (preview.rs
   132). `LINK_TARGETS = CELLS - 1` (serve.rs 4560) is unchanged,
   because a target line's cell differs from every source cell. A body
   over the cap is refused from its declared
   length, before any of it is read, with the existing text, as today
   (serve.rs 3578-3582).
6. **Files.** `examples/folder-viewer/src/link.rs`, the multi
   source body and reply, `examples/folder-viewer/src/serve.rs`, the cap
   expression (unconditional, D8), `page.html` for the controls,
   `fitScale`, the transforms and the sentences,
   `examples/folder-viewer/src/preview.rs` for the Image Laterality
   inspect field on the `inspect_json` path (preview.rs 3606),
   `packages/core/src/tid1500.ts` for the Cobb unit code's
   CodingSchemeVersion (the TID 1500 writer F-263's plan documents at
   .claude/plans/F-263-design.md 370-378), `tests/preview.rs` for
   the pins, the new browser suite with the synthetic isotropic fixture
   built in the test that needs it, and `bin/ocelli.sh`.
7. **Dependencies and verification, carried.** Depends on the link
   route's planes and on F-202's landing for the painter-gated paths, with
   the merge points of S7 named at today's lines: `onKey` page.html
   11331, `renderInk` page.html 10326, `pointReadout` page.html 9699,
   and the pointer dispatch of S6: `onPointerDown` page.html 8994,
   `onPointerMove` page.html 9069, `onWheel` page.html 8840.
   These lines move as F-202 and the S49 stories land, so the merge
   points are re-measured at implementation start. The page.html
   writers this story orders against are the S49 stories F-202 (in
   progress, docs/sprints/CURRENT_SPRINT.md 20), F-246, F-203 and
   F-252 (docs/sprints/BACKLOG.md 429, 434, 430, 440). Verification:
   the folder-viewer
   Rust checks, `tests/preview.rs`'s link cases, the new browser suite,
   and `npm run lint && npm run typecheck` for the page.

### Explicit non-goals, carried from F-263 lines 1194-1224

- No segmentation tool class control: F-251 and F-264, S49.
- No crosshair, reference cursor or MIP jump, no trackball, volume rotate,
  orientation controller or volume cropping: F-203, F-252, F-255 and
  F-256, S49 and S50. `mipIndex`, `cropPlanes` and `cropDrag` keep their
  no-caller status and are named in the More row as waiting. Free
  rotation by dragging a crosshair on an oblique plane is F-252's,
  recorded in F-252's lead rulings and F-203's ruling 3
  (.claude/plans/F-203-design.md 697-698), so it is not orphaned here.
- No ultrasound directional, pleura B-line or video redaction control,
  named unavailable with their reasons in the More row and in the
  disposition table.
- No change to the remote route's own behaviour: while `vp.remoteDisplayed`
  is true, every new control refuses with a named sentence on
  `#remote-state` (page.html 837, written by `remoteState` at 2256-2258),
  beside F-202's existing refusal set. No new wasm export,
  no pixel across the boundary, no second viewer page.
- No tolerance change and no new deviation.

### Compatibility, carried from F-263 lines 1225-1238

All existing local routes, suites and sentences are untouched. `NAV`
(page.html 1179) grows by `tool-rotate-planar` only, so every loop over
`TOOLS = NAV.concat(DRAW)` (page.html 1180, `DRAW` the sixteen
drawing kinds at page.html 1130), for example `syncToolButtons`
(page.html 5097-5102), picks the new tool up by id. The two toggles
and the advanced lens arm sit outside `TOOLS` as per-viewport state
with their own buttons, so no `TOOLS` loop marks them. No pin over
`NAV`, `DRAW` or `TOOLS` exists in
`examples/folder-viewer/tests/preview.rs` today (grep), so the change
adds one pin over `NAV`'s length and the new button ids in the same
change that adds the buttons. The keys of existing controls do not move,
and the new buttons take no `data-key`, the settlement F-263 phase 1 made
(.claude/plans/F-263-design.md 1748-1750). The `/link` body grammar grows a
repeated `source` line carrying the source cell, and a body over the new
cap is refused from its declared length exactly as today.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Planar rotate drag and wheel, page.html new `tool-rotate-planar` control | Page-local: `vp.rotation` (page.html 1948), the stage transform at page.html 7785, `clientToImage` and `imageToClient` (page.html 9667-9682, 9684-9696). `View::set_rotation(Radians)` (crates/ocelli-viewport/src/view.rs 145-148) and the parsed `Rotate` command (crates/ocelli-viewport/src/commands.rs 644) have no caller in examples/folder-viewer/src today (grep) | The page owns degrees on `vp.rotation` and the sweep sign (S3), positive clockwise on screen, matching `Radians`' "clockwise on the y-down canvas" (docs/lld/viewport.md 20) | The stage transform at page.html 7785 turns the picture and, in fit, the ink and refs layers turn with it as children of `.stage` (page.html 918-921). The explicit ink transform write at 7828 is the one-to-one branch only. The letters hide per the guard at 8055 |
| `fitScale` at a general angle, page.html 7528 | Page-local, the existing `fitScale` extended by the pure `rotatedExtents(width, height, degrees)` helper this story adds | The page owns the quadrant swap exactly and the general formula elsewhere, and a cross-check case pins the helper against `View::fit` and `View::physical_bounds` (crates/ocelli-viewport/src/view.rs 184-194, 386-401) at 0, 30, 90 and 210 degrees, including an anisotropic aspect | Fit extents bit-equal at 0, 90, 180, 270, computed at 30 and 210 |
| Advanced magnify lens, page.html new advanced arm | The viewport's held grey bytes, the same source the one-to-one buffer reads (`vp.grey`, page.html 7598) | Lens radius 125, factor from the 1.5 to 5 list, relative to viewport zoom (S10), nearest sampling only, linear reported unavailable in the lens until F-246's Rust provider serves it | A persistent lens element re-rendered from image bytes only when its inputs change, no canvas copy, no browser smoothing of windowed bytes |
| Slice intersection and overlay grid toggles, page.html `#toggle-sliceinter` and `#toggle-overlaygrid` outside `TOOLS` | `POST /link` (examples/folder-viewer/src/serve.rs 617-618, 2292-2297) over the grown multi-source body, answered by `link_json` (examples/folder-viewer/src/link.rs 130-148) with `closest_coplanar` and `reference_segment` (crates/ocelli-viewport/src/link.rs 72, 113) | One `source` line per requesting viewport or per source image, each carrying its cell, the cap D8, the reply `{"sources":[...]}` attributing each result to its source cell or UID, refusals named in the reply's `reason` field | Cut lines or grid lines on the `.ref-lines` layer (page.html 920, `vp.dom.refLines` at 13070), the toggled viewport's own layer suppressed while slice intersection holds |
| Remote frame, page.html remote view | No new provider. Every new control refuses beside F-202's set | `vp.remoteDisplayed` true means refuse on `#remote-state` (page.html 837) by name | A named sentence, the local image and marks unchanged |

Units, rounding, selection and conversion stay where they are: degrees on
the page, `Radians` in the crate, millimetres inside
`reference_segment`, index points in the reply, and the interpolation
choice owned by F-246.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| `tool-rotate-planar` active, rotation r | Pointer drag sweeping a degrees counter-clockwise | `vp.rotation = ((Math.round(r + a) % 360) + 360) % 360` clockwise on screen, the whole-degree rounding a stated departure from the reference's continuous angle (PlanarRotateTool.js 69), picture and marks turn with the stage transform | A drag on a remote-owned cell refuses through the existing remote path, state unchanged |
| `tool-rotate-planar` active, wheel notch, scroll down | One notch on `onWheel` (page.html 8840), which acts on the viewport under the pointer | The viewport under the pointer rotates `vp.rotation` + 10 degrees normalised mod 360, instead of scrolling | none |
| Planar rotate or the advanced lens on an F-203 MPR cell | Drag, wheel or click | The control acts on the cell's drawn plane as on any image, per the lead ruling of 2026-11-24 in this file | none |
| `#toggle-sliceinter` or `#toggle-overlaygrid` clicked on an F-203 MPR cell | Toggle click | Refusal by name, no request sent, because F-203 refuses F-209 links in an MPR cell (.claude/plans/F-203-design.md 724) | Toggle state unchanged |
| One-to-one held, rotation changed to a non-quadrant angle | Drag or wheel to a non-multiple of 90 | The mode exits to Fit and writes `vp.zoomRefusal` from `zoomRefusalReason` (page.html 1956, 8232-8241), so the re-derivation at 7990-7992 keeps the sentence. The guard comment at page.html 7686, "The drop shows no reason", changes to name the written sentence | The buffer at page.html 7612-7626 is never built at a non-quadrant angle |
| One-to-one requested at a non-quadrant rotation | Click One to one | Refusal with the named sentence on the zoom corner, no layout change | `zoomRefusal` holds the sentence, mode unchanged |
| The magnifier toggle's advanced arm active, click | Click inside a picture cell | A lens element placed, radius 125, kept in the viewport's overlay state | On a remote or waveform cell, the named refusal, no lens |
| Lens placed, drag or resize handle | Pointer move | Lens moves or its radius changes, and the disc re-renders from the grey bytes only when its position, radius, factor, frame, window or view changed | An unchanged state draws nothing |
| `#toggle-sliceinter` toggled on in a viewport | Toggle click | `vp.sliceInter` set, one `POST /link` body with one `source` line per requesting viewport, cut lines drawn per reply | A parallel or non-cutting pair draws nothing with the reason named. The viewport's ref-lines layer is not drawn while the toggle holds |
| Cut line dragged | Pointer drag on a cut line | The cut's source viewport scrolls to the swept index, and when `links.scroll` is on the active source's targets follow (page.html 13484 today for the target follow) | A drag never moves a non-active source's targets |
| Cut line double clicked | Double click | The target viewport jumps to the cutting frame through `showIndex` | none |
| `#toggle-overlaygrid` toggled on | Toggle click | `vp.overlayGrid` set, one `POST /link` body with one `source` line per source image, grid lines per reply, each named by SOP Instance UID | Past `LINK_SOURCES` the page refuses before sending with the count named on the status line, and past the declared body cap the request is refused from its declared length (serve.rs 3578-3582). A parallel target draws nothing, reason named |

Invariants that span consumers: pixel arithmetic stays once in Rust and
pixels never cross the wasm boundary (AGENTS.md, and SH-AC2 pins it). No
allocation in the render loop is untouched by this story because the page
is a 2D-canvas viewer outside the wasm render loop. The one-to-one buffer
is only ever built at a multiple of 90 degrees.

## Ownership, commit and recovery

The controls are page-local UI state, so the table is small. There is no
external resource, no staged write and no commit point in the transactional
sense. The one request-response pair with server state is `POST /link`, and
its identity is the ticket.

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `vp.rotation`, lens element, toggle state | The page's per-viewport state object (`vp`, page.html 1948 today holds `rotation: 0, flipH, flipV`) | The viewport cell | The next layout and paint, synchronous in the page | A refused control writes only its named sentence. Repeating a refused action repeats the sentence and changes nothing |
| The `/link` request | `scheduleLink` through `linkState` (page.html 1674, 13387-13468) | `linkState.ticket`, incremented per request (page.html 8128, 13441) | The reply applied per target, line elements built | A stale ticket's reply is dropped (`if (ticket !== linkState.ticket) continue;` page.html 13460). A busy state coalesces wants (`linkState.want`, page.html 13394-13396). An identical repeated request re-asks and re-draws the same lines, which is a no-op visually |
| The lens disc pixels | The lens's own render, from `vp.grey` | The lens element and its radius and factor | Each draw on an input change | A changed position, radius, factor, frame, window or view re-renders from the new bytes, the same rule `refreshMag` applies to the plain magnifier (page.html 9906-9921). An unchanged state draws nothing |

The held `zoomRefusal` string is the recovery state for a refused one-to-one
entry: it is cleared at page.html 6499 and re-derived at 7990-7992, so a
later valid entry replaces the sentence. A refused request never replaces
the last usable mode, because `enterOneToOne` returns false before touching
`vp.zoomMode` (page.html 8229-8243).

## Numbered acceptance inventory

Rows AC1 to AC4 carry F-263's P2-AC1 to P2-AC4, AC5 to AC9 carry the shared
rows SH-AC1 to SH-AC5, and AC10 to AC13 carry the four items the S48 phase 1
close named open and carried to F-283 (.claude/plans/F-263-design.md
1825-1840, docs/sprints/AS_BUILT.md 6374). AC14 carries the MPR-cell
behaviour. The wording is carried, the tree
line references are re-measured.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 (from P2-AC1) | Planar rotate: a drag from (473, 200) to (473, 100) with the cell centre at (300, 200) sweeps 30 degrees counter-clockwise and sets `vp.rotation = 330` within half a degree, the picture and marks turn with the stage transform, a pre-rotation length's label is unchanged, the corner letters stay hidden, the wheel steps 10 degrees with scroll down adding 10 and rotates the viewport under the pointer instead of scrolling it while the tool is active, a held one-to-one mode exits to Fit at the non-quadrant angle writing `vp.zoomRefusal` from `zoomRefusalReason` and re-enters at a quadrant, a drag to -90 followed by re-entering one-to-one finds the normalised 270 and draws the same pixels as a direct 270, and the resample in `oneToOneBuffer` (page.html 7619-7627) is unchanged. `rotatedExtents`, the helper `fitScale` calls, at 30 and at 210 degrees answers 178.05125168440813 by 180.39381426862855 for the synthetic's 128 by 134.4 aspect-corrected picture, identical between the two angles within 1e-12, and 126.80831174438393 by 128.6384387633061 for the plain 91 by 96 formula pair within 1e-12, with the cross-check against `View::fit` at 0, 30, 90 and 210 degrees | Browser case reading the stage transform matrix, the label, the letters, the wheel step and the one-to-one mode, plus `rotatedExtents` unit cases at 0, 90, 30 and 210 degrees holding the exact swap at 0 and 90 and the two computed extents at 30 and 210, plus the Rust cross-check case | Snapping the drag to quadrants, numbers following the display, a fit from the unrotated extents, one-to-one holding at 30 degrees, a relative-per-move drag that accumulates, a -90 left unnormalised so the quadrant tests at 9962-9969 and 7619-7627 miss, or `vp.rotation = 30`, which turns the image against the pointer | Integrated browser, after F-202 lands |
| AC2 (from P2-AC2) | Advanced magnify: clicking places a lens of radius 125 that stays, drags and resizes, and re-renders its disc from the image at the chosen factor from the 1.5 to 5 list, the factor relative to the viewport zoom, redrawing only when its position, radius, factor, frame, window or view changes. On the synthetic at viewport scale 1, factor 2 and device ratio 2, the scale written through `activeViewport()` as video.mjs 352 does, with the lens centre at image point (64, 48), the lens pixel at CSS offset +24 samples image point (76, 48), the ring at 700 HU drawn as grey byte 255 under the file window (PS3.3 C.11.2.1.2.1), the lens pixels at CSS offsets +26 to +52 sample columns 77 to 90 in the lung at -800 HU drawn as grey byte 0, and odd +25 resolves by the declared `floor(image offset + 0.5)` rule to column 77 and grey 0. A 30-degree row samples image point (74.392304845413264, 43.714285714285715) within 1e-9 for CSS offset (24, 0), and a vertical CSS offset +33.6 samples row 60 through aspectY 1.4 (PS3.3 10.7.1.3). With F-246's linear display interpolation selected the lens reports linear unavailable in the lens with a named sentence and keeps sampling nearest. A factor at or below 1 is refused in the advanced arm, the refusal naming the factor. The plain magnifier's own behaviour is today's: its general branch follows any rotation (page.html 9986-9990), asserted in the browser case drawing the rotated copy at a 30-degree rotation, and its one-to-one branch keeps the quadrant mapping (page.html 9962-9969) | Browser case reading the lens element's geometry, the re-render source, the fixture's greys and rows, the unchanged-input no-draw, the linear sentence and the refusal cases through the function | Copying drawn pixels, a second magnifier implementation, browser smoothing over `vp.grey`, a redraw on an unchanged pointer move, a factor at or below 1 accepted, an absolute factor that ignores the viewport zoom, or the rotation and pixel aspect uncorrected in the sampling | Integrated browser, after F-202 lands |
| AC3 (from P2-AC3) | Slice intersection: a synthetic folder with axial, sagittal and coronal stacks sharing one Frame of Reference, the toggle on in the axial viewport holds one cut segment per cutting viewport, a fourth viewport that does not cut draws none and the reason names it, dragging a cut scrolls its source and, only when `links.scroll` is on, the active source's targets, double click jumps the target to the cutting frame, and the ref-lines layer is not doubled. The body carries one `source` line per requesting viewport and the reply carries the source cell per result. The hand-computed geometry fixture: a target axial 128 by 96 with IPP (0, 0, 0), IOP `1\0\0\0\1\0` and Pixel Spacing `0.7\0.5`, cut by a sagittal source at x = 32 with IPP (32, 0, 50), IOP `0\1\0\0\0\-1`, 96 columns at column spacing 0.5 and 128 rows at row spacing 0.7, whose edges cut at (32, 0, 0) and (32, 47.5, 0) (PS3.3 C.7.6.2.1.1), giving the target index segment (64, 0) to (64, 67.857142857142857) (PS3.3 10.7.1.3, element 1 dividing x, element 0 dividing y) | Browser case reading the line elements, the reasons, the scrolled index and the jumped index, plus a Rust case for the multi-source body and reply asserting that segment's endpoints within 1e-9 | Only the outlined source's line, a stale line after a layout change, a line for a refused pair, drag to scroll moving a non-active source, a doubled ref-line, a segment taken from the implementation's own output instead of the hand-computed values, or a reply whose results cannot be attributed to their source | Implementation, then integrated browser, after F-202 lands |
| AC4 (from P2-AC4) | Overlay grid: with the toggle on in a non-parallel viewport, one line per source image of the other visible viewports' series, computed by `reference_segment`, the reply naming each result's source image UID, nothing on a parallel target with the reason named, and, when the source lines would pass `LINK_SOURCES`, the page refusing before sending with the count named on the status line (page.html 5063), while a body past the declared byte cap is refused from its declared length with the existing text (serve.rs 3578-3582) | Browser case counting the lines and reading the parallel refusal, plus a Rust case asserting the per-image identity, the `parse` refusal past `LINK_SOURCES` source lines and the cap refusal, and a `tests/preview.rs` case pinning the page's `LINK_SOURCES` against the Rust value | Interior division lines, lines on a parallel target, an unbounded request, a count refusal without the number, or a reply that loses which image each line belongs to | Implementation, then integrated browser, after F-202 lands |
| AC5 (from SH-AC1) | The remote frame refuses every new control by name on `#remote-state` while `vp.remoteDisplayed` is true, and the local image and marks are unchanged | Browser case displaying the remote synthetic instance and triggering each new control | A control that draws over the remote canvas, or a refusal that clears the local marks | Integrated browser, after F-202 lands |
| AC6 (from SH-AC2) | No new control opens a device or changes the drawn pipeline: the drawn grey bytes of the synthetic image are identical before and after each new control's placement and removal, and `grep -c "requestAdapter" page.html` stays 0 | The existing readout and aspect browser cases re-run unchanged, plus the grep | A control that re-renders the image through a second path, or a device request from the page | Integrated browser |
| AC7 (from SH-AC3) | Every existing viewer-browser suite passes with its local expectations unchanged, and the new suite is registered in `bin/ocelli.sh` under `viewer-browser` beside the others | `bin/ocelli.sh gate viewer-browser`, reading the exit code from the command | A changed local expectation counted as coverage, or an unregistered suite | Integrated browser |
| AC8 (from SH-AC4) | The More matrix F-263 row and the Use book name the delivered controls and the named unavailable ones with their reasons, and the sentence carries no story ID | The More snapshot check and a read of the three documents against the implemented behaviour | An overstated row, a row claiming the segmentation or volume classes, or a story ID in product copy | Integration and docs |
| AC9 (from SH-AC5) | The existing S46 workflows still work on the final tree: measurements, region stats, calibration provenance, marks save and load, key images, conformance checks, links, window, presets and corners | The existing suites named under Tests on the final tree | A regression in an unchanged workflow | Integration |
| AC10 (from P1-AC5) | ETDRS at 0.5 mm per pixel: the circles have radii 1, 3 and 6 px, the spokes run on the diagonals from the central 0.5 mm circle to the 3 mm circle, the readout names `central`, `outer superior` and `outside` for offsets of 0.4 mm, 2.0 mm up and 7 mm with the page's row sign flip applied, and names nasal or temporal only when Image Laterality (0020,0062) is present, read second from Laterality (0020,0060) when (0020,0062) is absent, per PS3.3 C.7.6.1 and C.7.3.1, through the inspect field this story adds on the `inspect_json` path (preview.rs 3606), refusing the grid on a detector or uncalibrated source and on an anisotropic pair | Browser case reading the ring extents, the spoke angles and the readout, plus the refusal cases | Radii in raw pixels, cardinal spokes, the reference's 10, 30 and 60 mm diameters, nasal named without laterality, the grid drawn on detector spacing, or the row sign unflipped so a point below the centre reads superior | Implementation, then integrated browser. The Image Laterality inspect field and the isotropic placement fixture of AC12 are this story's, per the lead ruling of 2026-11-24 |
| AC11 (from P1-AC8) | Save marks on a study holding one of each new kind, then Load marks: the Cobb angle carries CodingSchemeVersion 1.4 on its Measurement Units Code Sequence, the one sequence phase 1 did not extend, and the round trip holds per kind as P1-AC8 wrote it | `mark-documents.test.ts` per kind, then the browser round trip, asserting the CodingSchemeVersion on the Cobb unit code | A Cobb unit code written without the version, or a kind silently dropped | Implementation, then integrated browser |
| AC12 (from D9) | The ETDRS browser placement case has no isotropic fixture in the route today, because the route serves one synthetic study (F-263-design.md 53-56). Per the lead ruling of 2026-11-24 the isotropic fixture is synthetic and built in the test that needs it, and the Image Laterality provider is the inspect field this story adds on the `inspect_json` path (preview.rs 3606), so this story delivers both and runs AC10's placement case in S49, recording open evidence until they land, never a pass | The route's synthetic study inventory, read, and the placement browser case over the fixture built in the new suite | A pass recorded on the anisotropic synthetic in place of the isotropic fixture the row names | Implementation, then integrated browser |
| AC13 (from the phase 1 close) | The Linux spline delete chord: the first CI Linux viewer-browser run after push observes Ctrl click deleting a spline control point, the same route F-265 AC24 uses, because every phase 1 browser run so far was on macOS, where the chord is Cmd click (F-263-design.md 1828-1831). Windows stays an open external observation with that reason, and neither host is claimed by a macOS run | The marks browser suite's delete-chord case, driven by the CI Linux viewer-browser run, the chord recorded with the host class | A macOS Cmd click run counted as the Linux chord, or the row closed without the Linux observation | CI Linux viewer-browser run, then open external observation for Windows |
| AC14 (added this round) | The four controls on an F-203 MPR cell: planar rotate and the advanced lens act on the cell's drawn plane as on any image, and the two toggles refuse by name with no request sent, because F-203 refuses F-209 links in an MPR cell (.claude/plans/F-203-design.md 724) | Browser case over an MPR cell driving each control, reading the rotation, the lens draw and the two named refusals | A control that sends a link request from an MPR cell, or a refusal where the ruling says the control acts | Integrated browser, after F-203 lands |

## Approach

The smallest implementation in the carried F-263 phase 2 shape:

1. **Rotation.** A `tool-rotate-planar` NAV button beside the existing
   quadrant button (page.html 875, 4201-4210). The drag handler keeps the
   drag-start rotation, measures the swept canvas angle about the cell
   centre with `atan2`, applies the reference's cross-product sign
   (PlanarRotateTool.js 39-44) in the page's on-screen convention, and
   writes `vp.rotation = ((Math.round(r + a) % 360) + 360) % 360`, the
   whole-degree rounding a stated departure from the reference's
   continuous angle (PlanarRotateTool.js 69), made so the quadrant
   equality tests at 9962-9969 and 7619-7627 hold. The wheel handler
   enters through `onWheel` (page.html 8840) and steps
   10 degrees per notch, scroll down positive, from
   `wheelListener.js` 18 and `PlanarRotateTool.js` 17, rotating the
   viewport under the pointer instead of scrolling it while the tool is
   active. The drag and lens dispatches enter through `onPointerDown`
   (page.html 8994) and `onPointerMove` (page.html 9069), beside
   F-252's entries. `fitScale`
   (page.html 7528-7536) gains the general-angle bounding box through
   the pure `rotatedExtents` helper, keeping the
   exact swap at quadrants, with the cross-check case against
   `View::fit` and `View::physical_bounds` (view.rs 184-194, 386-401).
   The one-to-one guards: a non-quadrant rotation
   exits a held mode to Fit inside the existing layout guard
   (page.html 7691-7697 shape), writes `vp.zoomRefusal` from
   `zoomRefusalReason` so the re-derivation at 7990-7992 keeps the
   sentence, and refuses entry through
   `zoomRefusalReason` (page.html 8212-8219) with a new named sentence.
   The stage transform (page.html 7785) already turns at any angle, and
   in fit the ink and refs layers turn with it as children of `.stage`
   (page.html 918-921), so no render change is needed. The explicit
   ink transform write at 7828 is the one-to-one branch only.
2. **Advanced magnify.** The Magnifier control (page.html 880) gains an
   advanced arm: a click places a persistent lens element in the cell's
   overlay layer with radius 125 and the factor from the 1.5 to 5 list.
   The lens re-renders from `vp.grey` only when its position, radius,
   factor, frame, window or view changed, through the sampling rule
   S10 in CSS pixels with the device ratio applied once: a lens pixel
   at CSS offset `d` samples the image point reached by dividing the
   offset by the factor and mapping the result through
   `clientToImage`'s inverse rotation, flip and per-axis
   `vp.scale * vp.aspectX` and `vp.scale * vp.aspectY` about the lens
   centre's image point (page.html 9667-9682). The lens samples
   nearest only, `imageSmoothingEnabled = false` as the plain magnifier
   already sets at page.html 9938, and reports linear unavailable in
   the lens with a named sentence while F-246's linear display
   interpolation is selected, until F-246's Rust provider serves the
   lens region. The
   plain magnifier's code paths are untouched.
3. **Slice intersection and overlay grid.** `link.rs`'s grammar grows from
   one `source` line (link.rs 241-243 shape) to a repeated
   `source <cell> <uid> <token>` line, `parse` refuses past
   `LINK_SOURCES` source lines and a target whose cell equals a source
   cell, the reply becomes `{"sources":[...]}` with the source cell or
   source image UID per result, and the page
   draws the returned segments on the `.ref-lines` layer it already owns
   (page.html 920, 13069-13070). The page suppresses that viewport's own
   reference-line layer while slice intersection is on, and wires the
   drag and double click to the source scroll and the `showIndex` jump.
   `serve.rs`'s `LINK_BODY_CAP` (4563) becomes the D8 expression with
   `LINK_SOURCES = FRAME_LIST_CAP`, keeping the const assert at 4564 and
   the declared-length refusal at 3578-3582, and the page counts its own
   source lines before sending, refusing past `LINK_SOURCES` with the
   count named on the status line.
4. **Buttons and sentences.** The `tool-rotate-planar` NAV button joins
   `NAV` (page.html 1179) so `syncToolButtons` (5097-5102) and the pointer
   dispatch pick it up. The two toggles and the advanced arm sit
   outside `TOOLS` as per-viewport state with their own buttons, their
   active marks written from the active viewport's state beside
   `syncToolButtons`. Each new control refuses on `#remote-state`
   beside F-202's set while the remote frame owns the cell, and on a
   waveform beside the existing "Not available on a waveform." set.

Rejected alternatives: implementing the lens by copying the drawn canvas,
rejected because AC2 demands a re-render from the image bytes. Extending
`SliceIntersectionTool`'s slab, rotatable and intermediate-line surface,
rejected as F-263's N6 non-goal. A second viewer page, refused by the
operator's standing ruling. Any new wasm export or pixel across the
boundary, refused by the pixel-once ruling.

## Dependencies, write ownership and resources

Backlog dependencies (docs/sprints/BACKLOG.md 453): F-263 (the carried
scope and the S48 settlements), F-246 (the interpolation selection whose
linear mode the lens reports unavailable in the lens), F-202 (the painter-gated paths and the remote route the
refusals join), F-245 (the showcase viewer itself). F-202 is in progress
and F-246 pending in S49, so AC1 to AC5 name "after F-202 lands".

Source-level dependencies and write order, from F-263's carried list:

- `examples/folder-viewer/src/page.html` is the contested file of S49.
  The S49 writers this story orders against are F-202 (in progress,
  docs/sprints/CURRENT_SPRINT.md 20), F-246, F-203 and F-252
  (docs/sprints/BACKLOG.md 429, 434, 430, 440). F-280 is done in S48
  (docs/sprints/BACKLOG.md 406), so no F-280 window orders this story.
- `examples/folder-viewer/src/link.rs` and `serve.rs` are this story's
  alone in its window. The cap expression is unconditional (D8), so no
  feature gate orders it. `examples/folder-viewer/src/preview.rs` joins
  the write set for the Image Laterality inspect field on the
  `inspect_json` path (preview.rs 3606), and
  `packages/core/src/tid1500.ts` for the Cobb unit code's
  CodingSchemeVersion (.claude/plans/F-263-design.md 370-378).
- `examples/folder-viewer/tests/preview.rs` is written by several S49
  stories. No pin over `NAV`, `DRAW` or `TOOLS` exists there today
  (grep), so this story adds one over `NAV`'s length and the new button
  ids in the same change that adds the buttons, beside the
  `LINK_SOURCES` pin AC4 names.
- The new browser suite and its `bin/ocelli.sh` registration
  (the suite list at bin/ocelli.sh 70, the gate arm at 317) are this
  story's alone.
- No shader, no GPU exclusive resource, no ledger. `crates/ocelli-viewport`
  is read, not written, by this story: `reference_segment` (link.rs
  113) exists today and needs no change, and `View::fit` and
  `View::physical_bounds` (view.rs 184-194, 386-401) are read by the
  cross-check case.

## Verification and evidence reuse

Focused checks while iterating:

- `bin/ocelli.sh check ocelli-folder-viewer` for the Rust side.
- `cargo test -p ocelli-folder-viewer preview` for the page pins.
- `npm run lint && npm run typecheck` for the page.
- The new browser suite through `bin/ocelli.sh gate viewer-browser`,
  reading the exit code from the command itself, never from the end of a
  pipe (AGENTS.md Commands).

Final required profile and configuration: the integrated browser gate
with the release build of the viewer, the same configuration
`bin/ocelli.sh gate viewer-browser` builds, and the full gate
`bin/ocelli.sh gate --sprint` at close.

Input and source identities: the synthetic study the browser suites write
per run (the link.mjs header documents the pattern, tests/browser/link.mjs
1-16), the pinned Playwright from tools/bench, and the pinned
cornerstone 5.8.2 source for parity citations. The link.rs hand-computed
cut geometry fixtures cite DICOM PS3.3 C.7.6.2.1.1 for the index-space
convention, the same citation docs/lld/viewport.md 376 makes.

What invalidates evidence: a moved page.html line before the pins are
re-measured, an F-202 landing that changes the painter-gated paths between
implementation and the browser run, and any host-state question. Operator
rulings: measurements that need an idle host or the F-216 host class are
recorded as open evidence, never passed on a busy machine. AC13's Linux
half rides the first CI Linux viewer-browser run after push and its
Windows half stays an open external observation.

No performance claim is made. The reference comparisons are behavioural,
and the lens redraws only on an input change. The no-slowdown question is
open evidence for the sprint's end-of-sprint measurement batch, with no
claim made here, because SH-AC2's grey-byte identity check is not a time.
No wasm module change is made, so the size budget is untouched.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The page is outside the wasm render loop and the lens pre-sizes its disc canvas at placement, resized only on a resize drag
- unsafe: none
- Tier A (WebGPU): n/a. The page draws on the 2D canvas and the arithmetic runs in the native process. The viewer's own GPU path is unchanged by this story
- Tier B (WebGL2): n/a, same reason
- Tier C (CPU): full. Every control in this story runs identically on tier C, because the page's 2D-canvas path and the native server are the only paths the story touches, the same tier answer F-263 phase 1's measurement controls declare (docs/lld/feature-availability.md 207-216)

All three rows are stated for D-07. The HLD's tier table governs GPU
features, and this story adds none, so A and B are n/a rather than
degraded, and the CPU row is the honest answer.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture (mandatory, geometry arithmetic) | `rotatedExtents`, the helper `fitScale` calls: the exact swap at 0 and 90, the hand-computed 178.05125168440813 by 180.39381426862855 at 30 and 210 for the synthetic's 128 by 134.4 aspect-corrected picture within 1e-12, citing PS3.3 10.7.1.3 for the Pixel Spacing order, the plain 91 by 96 formula pair 126.80831174438393 by 128.6384387633061 within 1e-12, and the cross-check against `View::fit` and `View::physical_bounds` (view.rs 184-194, 386-401) at 0, 30, 90 and 210 degrees | A page module test beside the existing geometry fixtures, named in the new browser suite's unit arm, and the cross-check case in the Rust tests |
| fixture (mandatory, pixel sampling) | The lens fixture at viewport scale 1, factor 2 and ratio 2: CSS offset +24 samples image (76, 48) at grey byte 255, CSS offsets +26 to +52 sample columns 77 to 90 at grey byte 0 (PS3.3 C.11.2.1.2.1), odd +25 resolves by `floor(image offset + 0.5)` to column 77 and grey 0, the 30-degree row samples (74.392304845413264, 43.714285714285715) within 1e-9, and the vertical CSS offset +33.6 samples row 60 through aspectY 1.4 (PS3.3 10.7.1.3) | The same module, values hand-computed from the synthetic's own numbers (src/synthetic.rs 43, 73-90) |
| fixture (mandatory, cut geometry) | The slice intersection segment: target axial 128 by 96, Pixel Spacing `0.7\0.5`, cut by the sagittal source at x = 32, segment (64, 0) to (64, 67.857142857142857) within 1e-9, citing PS3.3 C.7.6.2.1.1 and 10.7.1.3 | The Rust link cases, asserted on the page in the browser case too |
| Rust case | The multi-source `/link` body parses, a source line with a field past `<token>` is refused, a body past `LINK_SOURCES` source lines is refused by `parse`, a target whose cell equals a source cell is refused, the reply attributes each result to its source cell or SOP Instance UID, a body over `LINK_BODY_CAP` is refused from its declared length with the existing text, and a parallel pair answers with its named reason | `examples/folder-viewer/tests/preview.rs` link cases beside the existing ones |
| Browser case | AC1 to AC7 and AC14 as written | The new suite, registered in `bin/ocelli.sh` at the suite list (line 70) and the gate arm (line 317) |
| Pin | The page carries the new button ids and sentences, the new pin over `NAV`'s length and the new ids holds after the growth, and the page's `LINK_SOURCES` matches the Rust value | `examples/folder-viewer/tests/preview.rs` |

## Parity surface covered

Appendix B's row is the class count, not per-tool rows:

> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |

(docs/hld/B-parity-surface.md 25). This story moves four of the 25
manipulation and utility tools into the showcase's delivered set:
planar rotate, advanced magnify, slice intersection and overlay grid.
There is no per-tool "Covered by" column in the tracked file to cite
(D-03 keeps the E-ID mapping in the backlog, docs/hld/DEVIATIONS.md line 20),
so the mapping for these four is this story's F-ID, F-283, in the backlog
row (docs/sprints/BACKLOG.md 453).

## Deviations

None. F-263's D8 rides this story as carried design, not as a new
deviation, because F-263's plan already records it
(.claude/plans/F-263-design.md 117-120). A draft naming a needed deviation
would put it under Resolved questions.

## LLD impact

- docs/lld/viewport.md, the linked-viewports section grows the multi-source
  body and the two toggles beside the F-209 paragraphs (section at
  viewport.md 331, `reference_segment` described at 358-368).
- docs/lld/feature-availability.md, a paragraph declaring the same answer
  in every tier for the four controls, beside the F-263 paragraph
  (feature-availability.md 207-216).
- docs/lld/benchmarks.md only if a bench subject is touched, which this
  plan does not propose (tools/bench/subjects.json untouched).

## User-facing documentation impact

- examples/folder-viewer/src/more.html, the F-263 row at more.html 155:
  the delivered controls sentence grows the four controls, moving them out
  of the "still need controls" list, and the unavailable reasons stay
  named (slab thickness, the equal-division grid, rotatable cut lines,
  intermediate and boundary lines).
- examples/folder-viewer/src/use.html, the controls chapter: the four new
  controls, their refusals on remote and waveform cells, and the one-to-one
  rotation refusal sentence. The keys chapter states the new buttons take
  no keys (the F-263 phase 1 settlement).
- README.md, the viewer's control list at README.md 446-447, grows the
  four controls beside the existing rotate and magnifier entries.

## Resolved questions

Each former open question is answered by a lead ruling recorded in this
file, and the answer is carried into the body.

1. **The plain magnifier's non-quadrant sentence.** Answered by lead
   ruling 1 ("Lead rulings on the open questions, 2026-11-24"): the
   obsolete refusal clause is deleted, and AC2 asserts the general
   branch (page.html 9986-9990) drawing the rotated copy under a
   non-quadrant rotation instead.
2. **The Image Laterality provider and the isotropic fixture (D9).**
   Answered by ruling 2: Laterality is read in Rust on the inspect path,
   (0020,0062) first and (0020,0060) second, per PS3.3 C.7.6.1 and
   C.7.3.1, reaching the page as an inspect field, and the isotropic
   fixture is synthetic, built in the test that needs it. AC10 and AC12
   carry the answer, and the Files item and write set grew for it.
3. **The non-macOS host for AC13.** Answered by ruling 3: the first CI
   Linux viewer-browser run after push, Windows an open external
   observation.
4. **The new browser suite's name.** Answered by ruling 4:
   `tests/browser/view-tools.mjs`, beside the existing naming pattern
   (link.mjs, one-to-one.mjs, marks-tools.mjs).


## Lead rulings on the open questions, 2026-11-24

1. **The plain magnifier's refusal clause.** If the general branch already
   follows every rotation, as the plan reports, the obsolete clause is
   deleted from the carried row and the row asserts the general branch
   under a non-quadrant rotation instead. The review confirms the claim.
2. **Image Laterality and the isotropic fixture.** Laterality is read in
   Rust on the viewer's existing inspect path, Image Laterality (0020,0062)
   first and Laterality (0020,0060) second, per PS3.3 C.7.6.1 and C.7.3.1,
   and reaches the page as an inspect field. The isotropic fixture is
   synthetic, built in the test that needs it.
3. **The non-macOS spline delete chord.** Observed on the first CI Linux
   viewer-browser run after push, the same route F-265 AC24 uses. Windows
   stays an open external observation with that reason. Neither host is
   claimed by a macOS run.
4. **Suite name.** `tests/browser/view-tools.mjs`, added to the
   viewer-browser arm of `bin/ocelli.sh` by name and in its description,
   with every browser-mode variant the arm runs for its neighbours.

## Lead rulings for design pass 1, 2026-11-24

`.claude/reviews/F-283-design-pass-1.md` confirms lead ruling 1. These
rulings settle the other choices it needs, each carried into the body and
the acceptance inventory.

- **Linear in the lens (D5).** The lens samples nearest only. While linear
  display interpolation is selected, the lens reports linear unavailable in
  the lens with a named sentence until F-246's Rust provider serves it. No
  browser smoothing of windowed bytes is used.
- **General-angle fit (D2).** The plan names the real page providers. The
  page's existing derivation of the rotated bounds stays, and a cross-check
  case pins it against `View::fit` and `View::physical_bounds` in Rust on
  the same inputs, including a non-quadrant angle and an anisotropic aspect.
- **Toggles (D6).** Slice intersection, overlay grid and the lens are
  per-viewport state outside `TOOLS`, each with one named control.
- **MPR cells (S2).** Planar rotate and the magnifier act on an F-203 MPR
  cell's drawn plane as on any image. Slice intersection and the overlay
  grid refuse by name in an MPR cell, because F-203 refuses F-209 links
  there. Free crosshair rotation of an oblique plane is F-252's, recorded in
  F-252's lead rulings, so it is not orphaned.
- **Angle normalisation (S4).** Angles are normalised to [0, 360) before any
  quadrant comparison.
- **Redraw (S5).** The lens redraws only when its inputs change, and the
  no-slowdown claim is open evidence for the end-of-sprint batch.
