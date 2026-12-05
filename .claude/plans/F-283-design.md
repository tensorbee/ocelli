# F-283, Rotation, advanced magnify, slice intersection and overlay grid controls in the showcase

**Status**: approved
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
1005-1107), renumbered. Line references into page.html are on the review
tree `7c458349`, because `c1e182a1` after it inserted one line at 7137 and
so shifted every later line by one on HEAD, and they are re-measured at
implementation start.

1. **Planar rotate** (`tool-rotate-planar`, NAV). The rotation is absolute
   (S3): the rotation at drag start plus the swept canvas angle, by the
   reference's law, sign from the cross product, applied to `vp.rotation`
   in degrees. Sign convention, stated once: `vp.rotation` is the CSS
   stage rotation, positive clockwise on screen, which the existing 90
   step at page.html 4206 already writes. The pointer's swept angle is
   measured counter-clockwise positive on screen, and the image follows
   the pointer, so a pointer sweep of +30 degrees counter-clockwise gives
   `vp.rotation = 330`: the clockwise stage rotation loses the
   counter-clockwise sweep. The drag of AC1, from (473, 200) to (473, 100)
   around (300, 200), sweeps about 30 degrees counter-clockwise on the
   y-down canvas and gives `vp.rotation = 330`, not 30. The written
   angle is normalised
   `vp.rotation = ((Math.round(r - a) % 360) + 360) % 360`, so a sweep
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
   pins the page helper against `View::fit` and `View::scale`
   (crates/ocelli-viewport/src/view.rs 184-200) on the same
   columns, rows, spacing and angle at 0, 30, 90 and 210 degrees,
   including an anisotropic aspect, the page value the Rust scale times
   the least spacing 0.5 mm, the page working in aspect units and the
   crate in millimetres, and `physical_bounds` is private (view.rs 386)
   so the cross-check goes through the public `fit` and `scale`.
   Hand-computed fixture for the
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
   page.html 9962-9969, and the lens is the control that samples
   from the image's own bytes at any angle. Rotate 90, flip,
   reset and the measurements are unchanged.
2. **Advanced magnify** (a separate `#toggle-lens` button and a factor
   `<select>` beside it, per-viewport
   state outside `TOOLS`, not a `TOOLS` entry and
   not a mode of `#toggle-mag`, whose plain magnifier stays today's
   control). `#toggle-lens` is a per-viewport `aria-pressed` toggle:
   pressing it arms the lens, and the next primary click inside that
   viewport's picture places one lens of radius 125 canvas pixels
   centred at the clicked image point. That click is consumed before
   `onPointerDown`'s tool dispatch (page.html 8994) so it does not
   reach the active tool, a viewport holds at most one lens, and
   pressing the button again removes the lens. The lens stays, is
   draggable and resizable, and
   re-renders its disc from the image's own grey bytes when an input
   changes, not by copying the drawn canvas. A fresh
   lens takes the reference's default factor 3
   (AdvancedMagnifyTool.js 38). The lens redraws only when
   its position, radius, factor, the frame, the window or the view
   changes, and draws nothing on a pointer move that changes none of
   them. The factor comes from the reference's
   list 1.5 to 5 in 0.5 steps (AdvancedMagnifyTool.js 39), chosen in
   the `<select>`, which holds exactly the eight listed values, and
   validated by membership in that list in the named function
   `lensFactor(value)` this story adds beside the magnifier's `updateMag`
   (page.html 9923), called by the `<select>`'s change handler and when
   placing a lens: any other value is refused with the value named.
   The reference offers the same list through a context action
   (AdvancedMagnifyTool.js 26-28). The carried F-263 wording named `magnifyCircle`'s
   advanced arm, and no such function exists in the tree today (grep over
   examples/folder-viewer/src finds none), so the name is dropped and the
   button is new work here, and its factor is relative to the viewport
   zoom as the reference's is (S10). The lens refuses by name on an
   F-203 MPR cell and in tile mode, and a placed lens hides when its
   cell enters either, because both draw through a transform the
   lens's grey-byte sampling does not describe (the MPR plane is drawn
   by the volume worker, F-203-design.md, its Scope, where each MPR
   cell creates a dedicated canvas element on its first entry to an
   MPR mode and transfers it to the volume worker once, and the
   magnifier itself switches to `tilePoint` in tile mode, page.html
   9913-9914).
   The sampling rule (S10), stated in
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
   nearest stored cell rule is the page's own convention, the stored column
   `floor(page x)` and row `floor(page y)`: page points put cell c on
   `[c, c + 1)` with its centre at `c + 0.5` (value.rs 45-49), and the
   cross readout picks the stored column `Math.floor(point.x)`, written
   1-based as `floor + 1` (page.html 9751-9752).
   Hand-computed fixture for the synthetic at viewport scale 1, factor 2
   and device ratio 2. The fixture sets `vp.zoomMode = "free"` with
   `vp.scale = 1` through `activeViewport()` and calls
   `layoutViewport(vp)`, then re-reads `vp.scale` before each row,
   because `layoutViewport` resets `vp.scale = fitScale(vp)` whenever
   `vp.zoomMode === "fit"` (page.html 7711-7712) and the rotation row
   re-lays the cell out (the layout stamp at page.html 7698-7706 carries
   the rotation), while `zoomAt` keeps a written scale by setting
   `vp.zoomMode = "free"` (page.html 8981-8983). The fixture:
   the lens centre placed at the image point (64,
   48), the lens backing pixel at device offset +48 from the centre,
   CSS offset +24, samples page x 76.0, stored column 76, the ring's edge at
   700 HU, which the file window centre 40 width 400 `LINEAR` draws as
   the grey byte 255 (PS3.3 C.11.2.1.2.1, 700 HU is above
   `40 - 0.5 + (400 - 1) / 2 = 239`, synthetic.rs 84, column 76 is on
   the ring boundary and inside by `<=`). The lens pixels from CSS offset
   +26 outward to +52, device offsets +52 to +104, page x 77.0 to 90.0,
   sample stored columns 77 to 90, inside the lung at 82 plus or minus 8, -800 HU,
   drawn as the grey byte 0 (-800 HU is at or below
   `40 - 0.5 - 199.5 = -160`). Odd +25, page x 76.5, the centre of
   stored column 76, reads column 76 and its grey byte 255, the ring.
   A rule that treats integers as pixel centres reads column 77 and
   grey 0 there, half a stored pixel off the image under the lens and
   against the readout. CSS offset +26, page x 77.0 exactly, the
   boundary between columns 76 and 77, the floor rule gives to column
   77 and grey 0. A rotation row: at 30 degrees the
   lens pixel at CSS offset (24, 0) from the same centre samples the
   image point (74.392304845413264, 43.714285714285715) within 1e-9,
   stored column 74 row 43 under the floor rule,
   `12 * cos 30` across and `12 * sin 30` up divided by aspectY 1.4,
   where the uncorrected rule would sample along the stored row. An
   anisotropic row: a vertical lens CSS offset +33.6 samples row 60
   (`33.6 / (1 * 1.4 * 2) = 12` image rows), the ring's edge, where the
   aspect-uncorrected rule would land at row 64.8, citing PS3.3
   10.7.1.3 for the spacing order. The plain magnifier and
   its copy behaviour are unchanged.
3. **Slice intersection** (the `#toggle-sliceinter` button, per-viewport
   state `vp.sliceInter`, outside `TOOLS`). When on in a viewport, that
   viewport draws the plane cut of every other visible
   viewport through `POST /link`'s multi source body, one `cut`-marked
   `source` line per visible eligible viewport, except a viewport that
   is the only one holding the toggle, each
   cutting viewport sent once however many viewports hold the toggle,
   the reply carrying the
   source cell per result, so one request answers every ordered pair.
   Only the active source's own displayed image scrolls targets when
   `links.scroll` is on, which on the wire is the page applying an
   answer's index only from the `ref` source entry named in item 5.
   Dragging a cut line and double clicking a cut are not built, named
   gaps against the reference beside slab thickness (the defaults at
   SliceIntersectionTool.js 25-31, its double click behind
   `jumpToIntersectionOnDoubleClick: false` at 43 and handled at
   181-203). The reference's `rotatable`, `showIntermediateLines`
   and `showBoundaryLines` are not built (N6, the defaults at
   SliceIntersectionTool.js 27-31). Slab thickness is named a gap (S8,
   the round 1 S4 ruling). A viewport whose plane does not cut the
   toggled viewport draws none of its lines and the reason names it.
   An F-203 MPR cell is excluded as a source with its reason named
   in the toggled viewport, because the cell's drawn plane is the
   worker's, not an acquired frame the link geometry reads
   (F-203-design.md, its Scope, where each MPR cell creates a
   dedicated canvas element on its first entry to an MPR mode and
   transfers it to the volume worker once). A remote-owned cell is
   excluded as a cut or grid source for the same reason, named in the
   toggled viewport: no local link geometry is computed from a cell a
   remote frame owns, which `linkRequest` already applies when it
   skips such a cell as a target (page.html 13414). The cut lines are
   new nodes in the
   `.ref-lines` layer (page.html 920, `vp.dom.refLines` at 13069-13070).
   The hide rule spans all three kinds of node: `drawLine` and
   `clearLine` set the display of the two `vp.dom.refLines` nodes
   only, where today they hide the whole layer through
   `refs.style.display` (the creation hide at page.html 13499, the
   whole-layer `clearLine` at 13517-13522), the layer's own display
   holds while any cut, grid or reference node is visible,
   `setReference(false)` clears only the reference nodes instead of
   today's `clearAllLines` call (page.html 13357-13363), and
   `clearAllLines`, which a refused reply still reaches through
   `sendLink` (page.html 13437-13438), clears all three kinds.
4. **Overlay grid** (the `#toggle-overlaygrid` button, per-viewport
   state `vp.overlayGrid`, outside `TOOLS`). When
   on, the viewport draws each source image's plane line of every other
   visible eligible viewport's series, except a viewport that is the
   only one holding the toggle, one `source` line per image marked
   `grid`, computed by
   `reference_segment`, refused past the page-side `LINK_SOURCES` count
   with the count named, the refusal taking the `grid` lines only while
   the `ref` and `cut` sources still send (item 5), and drawing nothing
   on a parallel target. The
   reply attributes each result to its source by body order, and the
   page maps each reply entry to the source line it sent and so to the
   image, whose identity the page holds when it builds the line
   (page.html 13410, 13421-13423). The
   equal-division grid is not built. The reference's tool takes
   `sourceImageIds` and nothing else in its configuration
   (OverlayGridTool.js 13-15).
5. **The multi-source link grammar and bounds** (D8, S1). Today's body
   is one `source <uid> <token>` line (link.rs 241-246) and one or more
   `target <cell> <shown> <scroll> (<uid> <token>)*` lines (link.rs
   261-284), answered by `{"targets":[...]}` in body order (link.rs
   130-148). The grown grammar: the body is one or more
   `source <cell> <purpose> <uid> <token>` lines followed by the target
   lines as they are today. `<cell>` is the viewport whose displayed
   image (`ref`, `cut`) or whose series image (`grid`) the line carries,
   at most `COUNT_FIELD_CHARS = 10` digits (link.rs 40) with value at
   most 8 (`MAX_SIDE = 3`, `CELLS = 9`, link.rs 50-52). `<purpose>` is
   `ref` for the active cell's displayed image, the one pair the page
   draws the reference line from and the only pair whose answer moves a
   target, `cut` for the displayed image of a viewport that cuts a
   toggled viewport and `grid`
   for an overlay-grid source image. `parse`
   refuses a source line with any field past `<token>`, a purpose
   outside the three names, a `<cell>` past
   8, more than one `ref` source line, and more than `LINK_SOURCES`
   source lines. The one-source form is
   no longer accepted: a `parse` whose source line carries no `<cell>`
   and `<purpose>` is refused, so the existing `/link` cases at
   preview.rs 4646 to 5124 are rewritten to the new grammar, each as
   one `ref` source against the same targets with the reply wrapped in
   one `sources` entry and their geometry expectations carried
   unchanged. The existing malformed-body case `two sources`
   (preview.rs 4788-4790, two `source -` lines expected 400 today) is
   rewritten as two `ref` source lines, still 400 under the one-`ref`
   refusal, because two source lines are well formed otherwise and a
   body with no target line is accepted (preview.rs 4766-4767 answers
   `{"targets":[]}` today), with a control case of one `ref` and one
   `cut` line answering 200, and `link_body_cap_admits_the_largest_body` (preview.rs
   4883) is rewritten to 65536 source lines of 385 characters and nine
   targets at the new cap. A target line whose
   `<cell>` equals a source line's `<cell>` is not refused: the self
   pair is skipped in the cross product, so the active cell can be a
   target when it holds a toggle. Every target line pairs with every
   source line except its own cell's. The reply is
   `{"sources":[{"cell":<cell>,"purpose":"<purpose>","uid":"<uid>","targets":[...]}]}` with
   one entry per source line in body order, each target entry carrying
   the same fields today's answer carries (`push_answer` already
   writes the cell, link.rs 215-216). A
   result is attributed to its source by body order, and the page maps
   each reply entry to the source line it sent at that index and so to
   the image. The page's `applyLink` (page.html 13474-13487), which
   skips the active cell outright today at 13479, applies a target
   entry for the active cell only as its cut or grid lines, never a
   scroll index, so a toggle held in the active viewport draws there.
   What the page draws per target entry, so no entry draws in a
   viewport that did not ask for its kind: a `cut` entry only on a
   target whose `vp.sliceInter` holds, a `grid` entry only on a target
   whose `vp.overlayGrid` holds, and a `ref` entry only while
   `showReference` holds and the target does not hold slice
   intersection. The index is gated on the pair's purpose in `answer`:
   it computes and returns an index only when `target.scroll` holds
   and the source's purpose is `ref` (the target line's scroll field
   and today's `target.scroll` gate are link.rs 263-272, 181-187), so
   a `cut` or `grid` entry always answers `"index": null`, which
   carries the pass 2 ruling that cut and grid pairs send scroll 0.
   The page applies an answer's index only from the one `ref` entry.
   A target moved by the reply leaves its pre-move cut and grid nodes
   over the new plane and sends nothing back today: the two image-change
   sites run `clearLine` and schedule the link only for the active cell
   (page.html 6239-6242, comment "Only the active viewport is a source,
   so a target moved by a reply sends nothing back", and 6510-6514,
   `if (vp.cell === activeCell) scheduleLink()`), while the moved cell is
   also a cut source for every toggled viewport and the body carried its
   pre-move token. A user scroll is already covered, because `onWheel`
   makes the viewport under the pointer active (page.html 8841-8851),
   so only the reply-driven move is not. While any shown viewport holds
   `sliceInter` or `overlayGrid`, those two sites schedule the link for
   a non-active cell too, and `clearLine` keeps the meaning item 3
    states, the two `vp.dom.refLines` nodes only (page.html 13519-13523,
    the whole-layer hide today). A second function, `clearImageLines(vp)`,
    replaces `clearLine` at the two image-change sites (page.html
    6239-6242, 6510-6514), at the waveform display
    (`showLocalWaveform`'s `clearLine`, page.html 6153) and at the
    new-study reset (page.html 8160), hiding the refLines pair and that
   cell's cut and grid nodes as well as its refLines, because each
   belongs to the image it was computed for (an index-null entry draws
   against `shown`, the pre-move plane, link.rs 188). The waveform
    display is in the replacement set because a toggled cell stepping
    onto a waveform image returns through `showLocalWaveform` before the
    6239 site (page.html 6175-6179), `drawLine` refuses on
    `vp.signalDisplayed` (page.html 13505), and the `.ref-lines` layer is
    a child of `.stage` (page.html 918-921), which the waveform branch
    unhides. The new cut and grid draw paths refuse on
    `vp.signalDisplayed` as `drawLine` does at 13505. The follow-up
   request converges, because its `ref` answer for the moved cell is the
   shown index.
   `linkRequest` omits only the active cell's `ref` line when that
   cell is remote-owned or has no displayed image, today a null return
   (page.html 13403-13410), and still builds the cut and grid sources
   and their targets, so those pairs survive an active cell that
   cannot be a reference source.
   The toggles ride the existing scheduled request and its one ticket
   (linkState.ticket, page.html 1674, 13441), so a second send never
   drops a first reply (page.html 13460), and `linkWanted`
   (page.html 13386-13388) grows to want the request when any
   viewport's `sliceInter` or `overlayGrid` holds. `link.rs` declares
   `LINK_SOURCES`, the most `source` lines one body may carry, set to
   `FRAME_LIST_CAP = 65536` (examples/folder-viewer/src/preview.rs 132),
   the same bound a target line's image list already takes. The page
   counts its own source lines before sending, in the named function
   `countLinkSources` this
   story adds beside `linkRequest` (page.html 13403-13427), and refuses
   past `LINK_SOURCES` with the count named. The refusal takes the
   `grid` lines only: past `LINK_SOURCES` the page drops the `grid`
   sources from the body, names the count in the sentence, and still
   sends the `ref` and `cut` sources, so the grid's refusal does not
   stop the reference lines or linked scroll, which ride the same body
   beside the grid's. Every bound is a
   named-constant expression, not a literal, beside today's
   `LINK_SOURCE_LINE_MAX` built from named constants (serve.rs 4548).
   The grown source line is
   `SOURCE_WORD + 1 + LINK_PURPOSE_MAX_CHARS + 1 + COUNT_FIELD_CHARS +
   1 + UID_MAX_CHARS + 1 + TOKEN_MAX_CHARS + 1` with
   `LINK_PURPOSE_MAX_CHARS = 4`, which is 385, so
   `LINK_SOURCE_LINE_MAX = 385` and the cap is
   `65536 * 385 + 9 * 23724049 = 238747801`, below `BODY_CAP` (serve.rs
   45, a 1 GiB bound) through the existing const assert at serve.rs
   4564. The other term values are today's:
   `LINK_TARGET_LINE_MAX = 23724049` from `UID_MAX_CHARS = 64`
   (preview.rs 136), `TOKEN_MAX_CHARS = 296` (link.rs 46-49,
   `11 * 24 + 2 * 10 + 12`) and `FRAME_LIST_CAP = 65536` (preview.rs
   132). `LINK_TARGETS = CELLS` (serve.rs 4560's `CELLS - 1` grows),
   because a target line's cell may now equal a source cell when the
   target holds a toggle. A body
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
   .claude/plans/F-263-design.md 370-378),
   `packages/core/src/sr.ts` for the optional per-item field
   `unitVersion?: string` the NUM type gains, written as the unit
   code's CodingSchemeVersion only when present, so only a NUM that
   carries it is written with the version
   (the NUM type at sr.ts 37-44, exported as `ContentItem` from
   packages/core/src/index.ts 242), and
   `examples/folder-viewer/src/mark-documents.mjs` for setting that
   field on the Cobb angle's NUM, whose named gap mark-documents.mjs
   452-458 records,
   `tests/preview.rs` for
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

### Explicit non-goals, carried from F-263 lines 1194-1209

- No segmentation tool class control: F-251 and F-264, S49.
- No crosshair, reference cursor or MIP jump, no trackball, volume rotate,
  orientation controller or volume cropping: F-203, F-252, F-255 and
  F-256, S49 and S50. `mipIndex`, `cropPlanes` and `cropDrag` keep their
  no-caller status and are named in the More row as waiting. Free
  rotation by dragging a crosshair on an oblique plane is F-252's,
  recorded in F-252's lead rulings and F-203's Lead rulings on the open
  questions, 2026-11-23, ruling 3, Oblique control: "Free rotation by
  dragging a crosshair is F-252's and F-283's, not this story's", so it
  is not orphaned here.
- No cut-line drag and no cut-line double click: dragging a cut to
  scroll its source and jumping a target to the cutting frame need
  geometry this story does not define, so both are named gaps beside
  slab thickness against SliceIntersectionTool.js 25-31 and 181-203.
- No ultrasound directional, pleura B-line or video redaction control,
  named unavailable with their reasons in the More row and in the
  disposition table.
- No change to the remote route's own behaviour: while `vp.remoteDisplayed`
  is true, every new control refuses with a named sentence on
  `#remote-state` (page.html 837, written by `remoteState` at 2256-2258),
  beside F-202's existing refusal set. No new wasm export,
  no pixel across the boundary, no second viewer page.
- No tolerance change and no new deviation.

### Compatibility, carried from F-263 lines 1210-1224

All existing local routes, suites and sentences are untouched except the
`/link` cases under Tests, which are rewritten to the grown grammar.
`NAV`
(page.html 1179) grows by `tool-rotate-planar` only, so every loop over
`TOOLS = NAV.concat(DRAW)` (page.html 1180, `DRAW` the sixteen
drawing kinds at page.html 1130), for example `syncToolButtons`
(page.html 5097-5102), picks the new tool up by id. The two toggles
and the lens button sit outside `TOOLS` as per-viewport state
with their own buttons, so no `TOOLS` loop marks them. Saved documents
already written are unchanged: the CodingSchemeVersion rides an
optional per-item field, so only a Cobb angle saved after this story
carries it, and no other NUM's output changes. The exported
`ContentItem` type (packages/core/src/index.ts 242) gains one optional
field, `unitVersion`. No pin over
`NAV`, `DRAW` or `TOOLS` exists in
`examples/folder-viewer/tests/preview.rs` today (grep), so the change
adds one pin over `NAV`'s length and the new button ids in the same
change that adds the buttons. The keys of existing controls do not move,
and the new buttons take no `data-key`, the settlement F-263 phase 1 made
(.claude/plans/F-263-design.md 1748-1750). The `/link` body grammar grows a
repeated `source` line carrying the source cell and purpose, the
one-source form is no longer accepted, the self
pair is skipped rather than refused, the existing `/link` cases at
preview.rs 4646 to 5124 are rewritten to the new grammar with their
geometry expectations carried unchanged, each as one `ref` source
against the same targets with the reply wrapped in one `sources`
entry, except the two-sources case (preview.rs 4788-4790), rewritten
as two `ref` lines still refused 400 by the one-`ref` refusal, with a
control case of one `ref` and one `cut` line answering 200,
`link_body_cap_admits_the_largest_body` (preview.rs 4883) is
rewritten to 65536 source lines of 385 characters and nine targets at
the new cap, and a body over the new
cap is refused from its declared length exactly as today.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Planar rotate drag and wheel, page.html new `tool-rotate-planar` control | Page-local: `vp.rotation` (page.html 1948), the stage transform at page.html 7785, `clientToImage` and `imageToClient` (page.html 9667-9682, 9684-9696). `View::set_rotation(Radians)` (crates/ocelli-viewport/src/view.rs 145-148) and the parsed `Rotate` command (crates/ocelli-viewport/src/commands.rs 644) have no caller in examples/folder-viewer/src today (grep) | The page owns degrees on `vp.rotation` and the sweep sign (S3), positive clockwise on screen, matching `Radians`' "clockwise on the y-down canvas" (docs/lld/viewport.md 20) | The stage transform at page.html 7785 turns the picture and, in fit, the ink and refs layers turn with it as children of `.stage` (page.html 918-921). The explicit ink transform write at 7828 is the one-to-one branch only. The letters hide per the guard at 8055 |
| `fitScale` at a general angle, page.html 7528 | Page-local, the existing `fitScale` extended by the pure `rotatedExtents(width, height, degrees)` helper this story adds | The page owns the quadrant swap exactly and the general formula elsewhere, and a cross-check case pins the helper against `View::fit` and `View::scale` (crates/ocelli-viewport/src/view.rs 184-200) at 0, 30, 90 and 210 degrees, including an anisotropic aspect, the page value equal to the Rust scale times the least spacing 0.5 mm, the page working in aspect units and the crate in millimetres (`physical_bounds` is private, view.rs 386) | Fit extents bit-equal at 0, 90, 180, 270, computed at 30 and 210 |
| Advanced magnify lens, page.html new `#toggle-lens` button | The viewport's held grey bytes, the same source the one-to-one buffer reads (`vp.grey`, page.html 7598) | Lens radius 125, fresh factor 3 from the 1.5 to 5 list (AdvancedMagnifyTool.js 38), relative to viewport zoom (S10), nearest sampling by the stored cell `floor(page x)` and `floor(page y)` (value.rs 45-49), linear reported unavailable in the lens until F-246's Rust provider serves it. Refused by name on an F-203 MPR cell and in tile mode | A persistent lens element re-rendered from image bytes only when its inputs change, no canvas copy, no browser smoothing of windowed bytes |
| Slice intersection and overlay grid toggles, page.html `#toggle-sliceinter` and `#toggle-overlaygrid` outside `TOOLS` | `POST /link` (examples/folder-viewer/src/serve.rs 617-618, 2292-2297) over the grown multi-source body, answered by `link_json` (examples/folder-viewer/src/link.rs 130-148) with `closest_coplanar` and `reference_segment` (crates/ocelli-viewport/src/link.rs 72, 113) | One purpose-marked `source` line per cutting viewport or per source image, each carrying its cell, self pairs skipped, the cap D8, the reply `{"sources":[...]}` attributing each result to its source by body order, the index computed only for a `ref` pair (`target.scroll` and purpose `ref`), the page drawing a `cut` or `grid` entry only on a target whose toggle holds and a `ref` entry only while `showReference` holds without slice intersection, refusals named in the reply's `reason` field. An F-203 MPR cell (F-203-design.md, its Scope, where each MPR cell transfers a dedicated canvas to the volume worker) and a remote-owned cell are excluded as sources, both refusing the toggles by name | Cut lines or grid lines as new nodes on the `.ref-lines` layer (page.html 920, `vp.dom.refLines` at 13069-13070). `drawLine` and `clearLine` set the display of the two `vp.dom.refLines` nodes only (the whole-layer hide today at page.html 13499, 13517-13522), the layer's display holds while any cut, grid or reference node is visible, and `clearAllLines` on a refused reply clears all three kinds |
| Remote frame, page.html remote view | No new provider. Every new control refuses beside F-202's set | `vp.remoteDisplayed` true means refuse on `#remote-state` (page.html 837) by name | A named sentence, the local image and marks unchanged |

Units, rounding, selection and conversion stay where they are: degrees on
the page, `Radians` in the crate, millimetres inside
`reference_segment`, index points in the reply, and the interpolation
choice owned by F-246.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| `tool-rotate-planar` active, rotation r | Pointer drag sweeping a degrees counter-clockwise | `vp.rotation = ((Math.round(r - a) % 360) + 360) % 360` clockwise on screen, the whole-degree rounding a stated departure from the reference's continuous angle (PlanarRotateTool.js 69), picture and marks turn with the stage transform | A drag on a remote-owned cell refuses through the existing remote path, state unchanged |
| `tool-rotate-planar` active, wheel notch, scroll down | One notch on `onWheel` (page.html 8840), which acts on the viewport under the pointer | The viewport under the pointer rotates `vp.rotation` + 10 degrees normalised mod 360, instead of scrolling | none |
| Planar rotate on an F-203 MPR cell | Drag or wheel | The control acts on the cell's drawn plane through the page's stage transform, which does not read page-held bytes, per the pass 1 lead ruling and the pass 2 ruling in this file | none |
| The lens button on an F-203 MPR cell, or a lens placed before its cell enters an MPR mode | Click, or the cell entering the mode | Refusal by name, no lens, because the plane is drawn in the volume worker and the page holds no grey bytes for it (F-203-design.md, its Scope, where each MPR cell creates a dedicated canvas element on its first entry to an MPR mode and transfers it to the volume worker once), per the pass 2 ruling in this file. A placed lens hides with a named sentence | Lens state cleared, no request sent |
| `#toggle-sliceinter` or `#toggle-overlaygrid` clicked on an F-203 MPR cell | Toggle click | Refusal by name, no request sent, because F-203 refuses F-209 links in an MPR cell (F-203-design.md, its Scope, the per-frame refusal bullet: "F-209's link refuses when either cell is in MPR mode and is not extended") | Toggle state unchanged |
| A viewport holding a toggle whose cell enters an MPR mode | Mode change | The toggle clears with a named sentence, so no body later names the cell's acquired frame as a cut or grid source | Toggle state cleared, sentence on the status line |
| One-to-one held, rotation changed to a non-quadrant angle | Drag or wheel to a non-multiple of 90 | The mode exits to Fit and writes `vp.zoomRefusal` from `zoomRefusalReason` (page.html 1956, 8232-8241), so the re-derivation at 7990-7992 keeps the sentence. The guard comment at page.html 7686, "The drop shows no reason", changes to name the written sentence | The buffer at page.html 7612-7626 is never built at a non-quadrant angle |
| One-to-one requested at a non-quadrant rotation | Click One to one | Refusal with the named sentence on the zoom corner, no layout change | `zoomRefusal` holds the sentence, mode unchanged |
| `#toggle-lens` pressed (armed), then a primary click inside a picture cell | The click in the armed viewport | One lens element placed, radius 125, factor from the `<select>` (3 fresh), centred at the clicked image point, kept in the viewport's overlay state, the click consumed before `onPointerDown`'s tool dispatch, a viewport holds at most one lens, and pressing the button again removes the lens | On a remote, waveform, MPR or tile-mode cell, the named refusal, no lens |
| Lens placed, drag or resize handle | Pointer move | Lens moves or its radius changes, and the disc re-renders from the grey bytes only when its position, radius, factor, frame, window or view changed | An unchanged state draws nothing. A lens whose cell enters tile mode hides with the named sentence |
| `#toggle-sliceinter` toggled on in a viewport | Toggle click | `vp.sliceInter` set, one `POST /link` body with one `cut`-marked `source` line per visible eligible viewport, except a viewport that is the only one holding the toggle, each cutting viewport sent once however many viewports hold the toggle, cut lines drawn per reply as new nodes on the `.ref-lines` layer and only on a target whose `vp.sliceInter` holds | A parallel or non-cutting pair draws nothing with the reason named. An MPR cell and a remote-owned cell are excluded as sources with their reasons named. A cut line drawn in a viewport that does not hold the toggle is rejected. `drawLine` and `clearLine` hide only the two `vp.dom.refLines` nodes, the layer's display holds while any cut, grid or reference node is visible, and `setReference(false)` clears only the reference nodes |
| `#toggle-overlaygrid` toggled on | Toggle click | `vp.overlayGrid` set, one `POST /link` body with one `grid`-marked `source` line per source image of a visible eligible viewport's series, except a viewport that is the only one holding the toggle, grid lines per reply, each attributed to its source by body order and mapped to the image the page sent, drawn only on a target whose `vp.overlayGrid` holds | Past `LINK_SOURCES` the page refuses the `grid` lines before sending with the count named on the status line and still sends the `ref` and `cut` sources, and past the declared body cap the request is refused from its declared length (serve.rs 3578-3582). A parallel target draws nothing, reason named. A grid line drawn in a viewport that does not hold the toggle is rejected |
| `links.scroll` on, overlay grid on in a non-active cell T | Reply applied | T follows the active cell's displayed image only, because `answer` computes an index only for a `ref` pair (`target.scroll` and purpose `ref`), so every `cut` and `grid` entry answers `"index": null`, and the page applies an index only from the `ref` entry | T never scrolls to an index taken from a grid source image, and the reply carries no non-null index on a cut or grid entry |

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
behaviour, AC15 the MPR source exclusion and AC16 the tile-mode lens
refusal, AC17 the layer display across the hide paths and AC18 the
request built without the active cell's `ref` line. The wording is
carried, the tree
line references are re-measured.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 (from P2-AC1) | Planar rotate: a drag from (473, 200) to (473, 100) with the cell centre at (300, 200) sweeps 30 degrees counter-clockwise and sets `vp.rotation = 330` within half a degree, the picture and marks turn with the stage transform, a pre-rotation length's label is unchanged, the corner letters stay hidden, the wheel steps 10 degrees with scroll down adding 10 and rotates the viewport under the pointer instead of scrolling it while the tool is active, a held one-to-one mode exits to Fit at the non-quadrant angle writing `vp.zoomRefusal` from `zoomRefusalReason` and re-enters at a quadrant, a drag to -90 followed by re-entering one-to-one finds the normalised 270 and draws the same pixels as a direct 270, and the resample in `oneToOneBuffer` (page.html 7619-7627) is unchanged. `rotatedExtents`, the helper `fitScale` calls, at 30 and at 210 degrees answers 178.05125168440813 by 180.39381426862855 for the synthetic's 128 by 134.4 aspect-corrected picture, identical between the two angles within 1e-12, and 126.80831174438393 by 128.6384387633061 for the plain 91 by 96 formula pair within 1e-12, with the cross-check against `View::fit` at 0, 30, 90 and 210 degrees | Browser case reading the stage transform matrix, the label, the letters, the wheel step and the one-to-one mode, plus `rotatedExtents` unit cases at 0, 90, 30 and 210 degrees holding the exact swap at 0 and 90 and the two computed extents at 30 and 210, plus the Rust cross-check case | Snapping the drag to quadrants, numbers following the display, a fit from the unrotated extents, one-to-one holding at 30 degrees, a relative-per-move drag that accumulates, a -90 left unnormalised so the quadrant tests at 9962-9969 and 7619-7627 miss, or `vp.rotation = 30`, which turns the image against the pointer | Integrated browser, after F-202 lands |
| AC2 (from P2-AC2) | Advanced magnify: pressing `#toggle-lens` arms the lens and the next primary click inside the viewport's picture places one lens of radius 125, centred at the clicked image point, that stays, drags and resizes, and re-renders its disc from the image at the factor chosen in the `<select>` from the 1.5 to 5 list, the factor relative to the viewport zoom, redrawing only when its position, radius, factor, frame, window or view changes, a viewport holds at most one lens, pressing the button again removes the lens, and the placing click is consumed before `onPointerDown`'s tool dispatch so it does not reach the active tool. The `<select>` is driven to 2 before the pixel rows below. On the synthetic at viewport scale 1, factor 2 and device ratio 2, the fixture setting `vp.zoomMode = "free"` with `vp.scale = 1` and calling `layoutViewport(vp)`, re-reading `vp.scale` before each row, with the lens centre at image point (64, 48), the lens pixel at CSS offset +24 samples page x 76.0, stored column 76, the ring at 700 HU drawn as grey byte 255 under the file window (PS3.3 C.11.2.1.2.1), the lens pixels at CSS offsets +26 to +52 sample stored columns 77 to 90 in the lung at -800 HU drawn as grey byte 0, odd +25 samples page x 76.5, the centre of column 76, grey 255, and the edge +26, page x 77.0 exactly, the floor rule gives to column 77 and grey 0. A 30-degree row samples image point (74.392304845413264, 43.714285714285715) within 1e-9 for CSS offset (24, 0), stored column 74 row 43, and a vertical CSS offset +33.6 samples row 60 through aspectY 1.4 (PS3.3 10.7.1.3). With F-246's linear display interpolation selected the lens reports linear unavailable in the lens with a named sentence and keeps sampling nearest. The lens refuses by name on an MPR cell and in tile mode, and a placed lens hides when its cell enters either. A factor outside the list, driven by calling `lensFactor(1.7)` directly because the `<select>` holds only the eight listed values, is refused by the membership check in `lensFactor`, the sentence naming 1.7. The plain magnifier's own behaviour is today's: its general branch follows any rotation (page.html 9986-9990), asserted in the browser case drawing the rotated copy at a 30-degree rotation, and its one-to-one branch keeps the quadrant mapping (page.html 9962-9969) | Browser case reading the lens element's geometry, the re-render source, the fixture's greys and rows, the unchanged-input no-draw, the linear sentence, the tile-mode and MPR refusals and the refusal cases driven through `lensFactor(1.7)` asserting the sentence names 1.7 | Copying drawn pixels, a second magnifier implementation, browser smoothing over `vp.grey`, a redraw on an unchanged pointer move, a value outside the list accepted, an absolute factor that ignores the viewport zoom, the rotation and pixel aspect uncorrected in the sampling, a lens removed only by reload, a second lens on a second click, or a placing click that reaches the active tool | Integrated browser, after F-202 lands |
| AC3 (from P2-AC3) | Slice intersection: a synthetic folder with axial, sagittal and coronal stacks sharing one Frame of Reference, the toggle on in the axial viewport holds one cut segment per cutting viewport, a fourth viewport that does not cut draws none and the reason names it, the ref-lines layer is not doubled because only the two `vp.dom.refLines` nodes are hidden while the toggle holds, and the body carries one `cut`-marked `source` line per visible eligible viewport, except a viewport that is the only one holding the toggle, three lines for the one toggled axial cell (sagittal, coronal and the fourth cell), with the reply carrying the source cell per result. A second browser row puts slice intersection on in two cells, 0 and 1, beside cells 2 and 3: the body carries four `cut` lines, cell 0 draws the cuts of cells 1, 2 and 3 and cell 1 those of cells 0, 2 and 3. A third browser row has cells 0 and 1 holding two axial series of one study, cell 2 sagittal holding slice intersection and `links.scroll` on: scrolling in cell 0 moves cell 1 through the reply, and after the reply cell 2's cut from cell 1 sits at cell 1's new position, because the reply-driven move schedules the follow-up request and the follow-up `ref` answer for cell 1 is its shown index, and with cell 1 also holding slice intersection and the follow-up `POST /link` held back by the test's request interceptor, after cell 1's new grey lands and before the held reply is released cell 1 carries no cut or grid node from s1 (the `clearImageLines` replacement at the image-change sites). A browser row with `showReference` at its default true (page.html 1676) and slice intersection switched on in the active viewport: the body names the active cell as both source and target, the self pair is skipped rather than refused, the reply answers the remaining pairs and both the reference line and the cut draw. The hand-computed geometry fixture: a target axial 128 by 96 with IPP (0, 0, 0), IOP `1\0\0\0\1\0` and Pixel Spacing `0.7\0.5`, cut by a sagittal source at x = 32 with IPP (32, 0, 50), IOP `0\1\0\0\0\-1`, 96 columns at column spacing 0.5 and 128 rows at row spacing 0.7, whose edges cut at (32, 0, 0) and (32, 47.5, 0) (PS3.3 C.7.6.2.1.1). In target index space that is (64, 0) to (64, 67.857142857142857) (PS3.3 10.7.1.3, element 1 dividing x, element 0 dividing y), which a direct `reference_segment` call returns (crates/ocelli-viewport/src/link.rs 113-157), and the reply and the page's line carry (64.5, 0.5) to (64.5, 68.357142857142857), because the reply writes `ImagePoint::from_index` of it (examples/folder-viewer/src/link.rs 190), which adds `PAGE_PIXEL_CENTRE = 0.5` (value.rs 49, 74-79) | Browser case reading the line elements, the reasons and the page segment, plus a Rust case for the multi-source body and reply asserting both segments' endpoints within 1e-9 | Only the outlined source's line, a stale line after a layout change, a line for a refused pair, a refused body when the active cell holds a toggle, cuts hidden with the whole layer, a cut or grid line drawn in a viewport that does not hold its toggle, a doubled ref-line, a segment taken from the implementation's own output instead of the hand-computed values, a page line asserted in index space when it carries page points, or a reply whose results cannot be attributed to their source | Implementation, then integrated browser, after F-202 lands |
| AC4 (from P2-AC4) | Overlay grid: with the toggle on in a non-parallel viewport, one line per source image of the other visible viewports' series, computed by `reference_segment`, the reply attributing each result to its source by body order with the page mapping each entry to the image it sent, nothing on a parallel target with the reason named, and, with `links.scroll` on and the grid on in a non-active cell, that cell follows the active cell's displayed image, never a grid source image, because `answer` computes an index only for a `ref` pair, so every `grid` entry answers `"index": null`. When the source lines would pass `LINK_SOURCES`, the named page function `countLinkSources` beside `linkRequest` refuses the `grid` lines before sending with the count named on the status line (page.html 5063), observed in the browser suite by calling it with a count of 65537 and asserting the sentence names 65537, the sent body carries no `grid` line and still carries the `ref` line, while a body past the declared byte cap is refused from its declared length with the existing text (serve.rs 3578-3582) | Browser case counting the lines, reading the parallel refusal, driving `countLinkSources` with 65537 and asserting the sentence names 65537, the sent body carries no `grid` line and carries the `ref` line, plus a Rust case asserting the body-order attribution, the `parse` refusal past `LINK_SOURCES` source lines, a `grid` source against a coplanar target with scroll 1 answering index null, and the cap refusal, with the rewritten `link_body_cap_admits_the_largest_body` (preview.rs 4883) building 65536 source lines of 385 characters and nine targets at the new cap and staying inside the suite's time, and a `tests/preview.rs` case pinning the page's `LINK_SOURCES` against the Rust value | Interior division lines, lines on a parallel target, an unbounded request, a count refusal without the number, a refusal that stops the `ref` and `cut` sources with the grid, a scroll taken from a grid source image, a cut or grid line drawn in a viewport that does not hold its toggle, or a reply whose entry cannot be mapped back to the image that asked for it | Implementation, then integrated browser, after F-202 lands |
| AC5 (from SH-AC1) | The remote frame refuses every new control by name on `#remote-state` while `vp.remoteDisplayed` is true, and the local image and marks are unchanged | Browser case displaying the remote synthetic instance and triggering each new control | A control that draws over the remote canvas, or a refusal that clears the local marks | Integrated browser, after F-202 lands |
| AC6 (from SH-AC2) | No new control opens a device or changes the drawn pipeline: the drawn grey bytes of the synthetic image are identical before and after each new control's placement and removal, and `grep -c "requestAdapter" page.html` stays 0 | The existing readout and aspect browser cases re-run unchanged, plus the grep | A control that re-renders the image through a second path, or a device request from the page | Integrated browser |
| AC7 (from SH-AC3) | Every existing viewer-browser suite passes with its local expectations unchanged, and the new suite is registered in `bin/ocelli.sh` under `viewer-browser` beside the others | `bin/ocelli.sh gate viewer-browser`, reading the exit code from the command | A changed local expectation counted as coverage, or an unregistered suite | Integrated browser |
| AC8 (from SH-AC4) | The More matrix F-263 row and the Use book name the delivered controls and the named unavailable ones with their reasons, and the sentence carries no story ID | The More snapshot check and a read of the three documents against the implemented behaviour | An overstated row, a row claiming the segmentation or volume classes, or a story ID in product copy | Integration and docs |
| AC9 (from SH-AC5) | The existing S46 workflows still work on the final tree: measurements, region stats, calibration provenance, marks save and load, key images, conformance checks, links, window, presets and corners | The existing suites named under Tests on the final tree | A regression in an unchanged workflow | Integration |
| AC10 (from P1-AC5) | ETDRS at 0.5 mm per pixel: the circles have radii 1, 3 and 6 px, the spokes run on the diagonals from the central 0.5 mm circle to the 3 mm circle, the readout names `central`, `outer superior` and `outside` for offsets of 0.4 mm, 2.0 mm up and 7 mm with the page's row sign flip applied, and names nasal or temporal only when Image Laterality (0020,0062) is present, read second from Laterality (0020,0060) when (0020,0062) is absent, per PS3.3 C.7.6.1 and C.7.3.1, through the inspect field this story adds on the `inspect_json` path (preview.rs 3606), refusing the grid on a detector or uncalibrated source and on an anisotropic pair | Browser case reading the ring extents, the spoke angles and the readout, plus the refusal cases | Radii in raw pixels, cardinal spokes, the reference's 10, 30 and 60 mm diameters, nasal named without laterality, the grid drawn on detector spacing, or the row sign unflipped so a point below the centre reads superior | Implementation, then integrated browser. The Image Laterality inspect field and the isotropic placement fixture of AC12 are this story's, per the lead ruling of 2026-11-24 |
| AC11 (from P1-AC8) | Save marks on a study holding one of each new kind, then Load marks: the Cobb angle carries CodingSchemeVersion 1.4 on its Measurement Units Code Sequence, the one sequence phase 1 did not extend, and the round trip holds per kind as P1-AC8 wrote it | `mark-documents.test.ts` per kind, then the browser round trip, asserting the CodingSchemeVersion on the Cobb unit code | A Cobb unit code written without the version, or a kind silently dropped | Implementation, then integrated browser |
| AC12 (from D9) | The ETDRS browser placement case has no isotropic fixture in the route today, because the route serves one synthetic study (F-263-design.md 53-56). Per the lead ruling of 2026-11-24 the isotropic fixture is synthetic and built in the test that needs it, and the Image Laterality provider is the inspect field this story adds on the `inspect_json` path (preview.rs 3606), so this story delivers both and runs AC10's placement case in S49, recording open evidence until they land, never a pass | The route's synthetic study inventory, read, and the placement browser case over the fixture built in the new suite | A pass recorded on the anisotropic synthetic in place of the isotropic fixture the row names | Implementation, then integrated browser |
| AC13 (from the phase 1 close) | The Linux spline delete chord: the first CI Linux viewer-browser run after push observes Ctrl click deleting a spline control point, the same route F-265 AC24 uses, because every phase 1 browser run so far was on macOS, where the chord is Cmd click (F-263-design.md 1828-1831). Windows stays an open external observation with that reason, and neither host is claimed by a macOS run | The marks browser suite's delete-chord case, driven by the CI Linux viewer-browser run, the chord recorded with the host class | A macOS Cmd click run counted as the Linux chord, or the row closed without the Linux observation | CI Linux viewer-browser run, then open external observation for Windows |
| AC14 (added in pass 1) | The controls on an F-203 MPR cell: planar rotate acts on the cell's drawn plane through the stage transform, and the lens button and the two toggles refuse by name with no request sent, the lens because the plane is drawn in the volume worker and the page holds no grey bytes for it (F-203-design.md, its Scope, where each MPR cell creates a dedicated canvas element on its first entry to an MPR mode and transfers it to the volume worker once), the toggles because F-203 refuses F-209 links in an MPR cell (F-203-design.md, its Scope, the per-frame refusal bullet: "F-209's link refuses when either cell is in MPR mode and is not extended") | Browser case over an MPR cell driving each control, reading the rotation, the lens refusal and the two toggle refusals | A control that sends a link request from an MPR cell, a lens that samples bytes the page does not hold, or a refusal where the ruling says the control acts | Integrated browser, after F-203 lands. Depends on F-203 for the MPR cell, which the backlog row (docs/sprints/BACKLOG.md 453) does not list, and recorded as open evidence, never a pass, if F-203's MPR mode has not landed when this story's browser run happens |
| AC15 (added this round) | A viewport holding slice intersection or overlay grid excludes an F-203 MPR cell as a source with its reason named in the toggled viewport, and a viewport holding a toggle whose cell enters an MPR mode clears the toggle with a named sentence | Browser case with a toggled stack cell beside an MPR cell, reading the exclusion reason, then entering MPR mode in the toggled cell and reading the sentence | A cut or grid line computed from an acquired frame at the MPR cell's plane position, or a toggle silently carried into MPR mode | Implementation, then integrated browser, after F-203 lands |
| AC16 (added this round) | The lens refuses by name in tile mode and a placed lens hides with the named sentence when its cell enters tile mode, because `clientToImage` maps through the single-canvas transform and the magnifier itself switches to `tilePoint` there (page.html 9913-9914) | Browser case placing a lens, entering tile mode in that cell, reading the sentence and the hidden lens | A lens sampling through a transform no tile uses, or a lens left visible over tiles | Implementation, then integrated browser |
| AC17 (added pass 3) | The new nodes and the layer's display across all hide paths: overlay grid on in a cell coplanar with the active cell draws its grid and keeps its grid nodes after a reply whose `ref` entry for that cell has `line: null`, Reference lines switched off with slice intersection on keeps the cuts, `setReference(false)` clears only the reference nodes, the layer's own display holds while any cut, grid or reference node is visible, and `clearAllLines` on a refused reply clears all three kinds | Browser case with overlay grid on in a coplanar cell reading its grid, then calling `drawLine(vp, null)` directly on that cell after its grid has drawn and asserting the grid nodes and the layer stay shown, which holds whatever order the page applies reply entries in, then Reference lines off with slice intersection on reading the cut nodes still visible, and a refused reply clearing the three kinds | A hide of the whole `.ref-lines` layer that removes cut or grid nodes while their toggles hold, for example a whole-layer `refs.style.display = "none"` in `drawLine` or `clearLine` (page.html 13499, 13517-13522 today) | Integrated browser |
| AC18 (added pass 3) | The request built without the active cell's `ref` line: with slice intersection on in a local cell, a remote-owned cell made active keeps the cuts from the other local cells, and an active cell before its first paint does the same, because `linkRequest` omits only the `ref` line when the active cell is remote-owned or has no displayed image, today a null return (page.html 13403-13410) | Browser case toggling slice intersection in a local cell, then making a remote-owned cell active, reading the cut nodes still present | An active cell that is remote-owned or imageless clearing every cut and grid line, today through `sendLink`'s `clearAllLines` on the null request (page.html 13437-13438) | Integrated browser |

## Approach

The smallest implementation in the carried F-263 phase 2 shape:

1. **Rotation.** A `tool-rotate-planar` NAV button beside the existing
   quadrant button (page.html 875, 4201-4210). The drag handler keeps the
   drag-start rotation, measures the swept canvas angle about the cell
   centre with `atan2`, applies the reference's cross-product sign
   (PlanarRotateTool.js 39-44) in the page's on-screen convention, and
   writes `vp.rotation = ((Math.round(r - a) % 360) + 360) % 360`, the
   counter-clockwise sweep subtracted from the clockwise stage rotation, the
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
   `View::fit` and `View::scale` (view.rs 184-200), the page value the
   Rust scale times the least spacing 0.5 mm, because
   `physical_bounds` is private (view.rs 386) and this story does not
   write `crates/ocelli-viewport`.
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
2. **Advanced magnify.** A new `#toggle-lens` button and a factor
   `<select>` beside the
   Magnifier control (page.html 880): pressing the button arms the
   lens, and the next primary click inside that viewport's picture
   places one persistent lens element in the cell's
   overlay layer with radius 125, centred at the clicked image point,
   with the fresh factor 3 from the 1.5 to
   5 list or the `<select>`'s value, the click consumed before
   `onPointerDown`'s tool dispatch so it does not reach the active
   tool, a viewport holds at most one lens, and pressing the button
   again removes it. The `<select>` holds exactly the eight listed
   values and the named function `lensFactor(value)` validates
   membership in the list, called by the `<select>`'s change handler
   and when placing a lens, refusing any other value with the value
   named.
   The lens re-renders from `vp.grey` only when its position, radius,
   factor, frame, window or view changed, through the sampling rule
   S10 in CSS pixels with the device ratio applied once: a lens pixel
   at CSS offset `d` samples the image point reached by dividing the
   offset by the factor and mapping the result through
   `clientToImage`'s inverse rotation, flip and per-axis
   `vp.scale * vp.aspectX` and `vp.scale * vp.aspectY` about the lens
   centre's image point (page.html 9667-9682), the nearest stored cell
   read as `floor(page x)` and `floor(page y)` (value.rs 45-49,
   page.html 9751-9752). The lens samples
   nearest only, `imageSmoothingEnabled = false` as the plain magnifier
   already sets at page.html 9938, and reports linear unavailable in
   the lens with a named sentence while F-246's linear display
   interpolation is selected, until F-246's Rust provider serves the
   lens region. The lens refuses by name on an F-203 MPR cell and in
   tile mode, and a placed lens hides with the named sentence when its
   cell enters either. The
   plain magnifier's code paths are untouched.
3. **Slice intersection and overlay grid.** `link.rs`'s grammar grows from
   one `source` line (link.rs 241-243 shape) to a repeated
   `source <cell> <purpose> <uid> <token>` line, the one-source form is
   no longer accepted, `parse` refuses past
   `LINK_SOURCES` source lines and skips the self pair instead of
   refusing a target whose cell equals a source cell, the reply becomes
   `{"sources":[...]}` with the source cell and purpose per entry,
   attributed by body order, and the page
   draws the returned segments as new nodes on the `.ref-lines` layer it
   already owns
   (page.html 920, 13069-13070): a `cut` entry only on a target whose
   `vp.sliceInter` holds, a `grid` entry only on a target whose
   `vp.overlayGrid` holds, and a `ref` entry only while
   `showReference` holds and the target does not hold slice
   intersection, so no entry draws in a viewport that did not ask for
   its kind. `drawLine` and `clearLine` set the display of the two
   `vp.dom.refLines` nodes only (the whole-layer hide today at
   page.html 13499, 13517-13522), the layer's own display holds while
   any cut, grid or reference node is visible, `setReference(false)`
   clears only the reference nodes, and `clearAllLines` on a refused
   reply clears all three kinds. `clearImageLines(vp)` replaces
    `clearLine` at the two image-change sites (page.html 6239-6242,
    6510-6514), at the waveform display (page.html 6153) and at the
    new-study reset (page.html 8160), hiding the refLines pair and the
    cell's cut and grid nodes, and the new cut and grid draw paths
    refuse on `vp.signalDisplayed` as `drawLine` does (page.html 13505).
    The server builds each target's plane
   stack and its single Frame of Reference once per body and checks
   each source against that one UID, instead of today's per-pair
   Frame of Reference check over every listed image and per-pair
   collection of the planes into a new `Vec` (link.rs 158-175), and
   `answer` computes an index only when `target.scroll` holds and the
   source's purpose is `ref`, so `closest_coplanar`'s stack scan
   (crates/ocelli-viewport/src/link.rs 85-91) runs only on the `ref`
   pair: the cost is `O(targets * images + sources * targets)` per
   body, not the per-pair cross product, which keeps the rewritten
   largest-body case inside the suite's time. The page applies a scroll
   index only from the `ref` entry. An MPR cell and a remote-owned cell
   are excluded as sources with their reasons named, and `linkRequest`
   omits only the active cell's `ref` line when that cell is
   remote-owned or imageless, today a null return (page.html
   13403-13410), still building the cut and grid sources and their
   targets. No cut drag and no double click are wired (the gaps
   named in the non-goals).
   `serve.rs`'s `LINK_BODY_CAP` (4563) becomes the D8 expression with
   `LINK_SOURCES = FRAME_LIST_CAP` and `LINK_TARGETS = CELLS`, every
   term a named constant as today's `LINK_SOURCE_LINE_MAX` is
   (serve.rs 4548), keeping the const assert at 4564 and
   the declared-length refusal at 3578-3582, and the page counts its own
   source lines in the named function `countLinkSources` beside
   `linkRequest`
   (page.html 13403-13427) before sending, refusing the `grid` lines
   past `LINK_SOURCES` with the count named on the status line while
   the `ref` and `cut` sources still send.
4. **Buttons and sentences.** The `tool-rotate-planar` NAV button joins
   `NAV` (page.html 1179) so `syncToolButtons` (5097-5102) and the pointer
   dispatch pick it up. The two toggles and the lens button sit
   outside `TOOLS` as per-viewport state with their own buttons, their
   active marks written from the active viewport's state beside
   `syncToolButtons`. The lens button gains its own help sentence
   beside the magnifier's at page.html 1258. Each new control refuses
   on `#remote-state`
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
AC14 additionally depends on F-203 for the MPR cell, a dependency the
backlog row does not list, and is recorded as open evidence, never a
pass, if F-203's MPR mode has not landed when this story's browser run
happens.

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
  CodingSchemeVersion (.claude/plans/F-263-design.md 370-378), with
  `packages/core/src/sr.ts` for the optional per-item field
  `unitVersion?: string` the NUM type gains (sr.ts 37-44) and
  `examples/folder-viewer/src/mark-documents.mjs` for setting that
  field on the Cobb angle's NUM (mark-documents.mjs 452-458), the
  choice that changes no saved document already written and no other
  NUM's output.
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
  `View::scale` (view.rs 184-200) are read by the
  cross-check case, which cannot reach the private `physical_bounds`
  (view.rs 386).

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
- Tier A (WebGPU): n/a for stack cells. The page draws on the 2D canvas and the arithmetic runs in the native process. The viewer's own GPU path is unchanged by this story. On an F-203 MPR cell the plane is drawn by the volume worker (F-203-design.md, its Scope, where each MPR cell creates a dedicated canvas element on its first entry to an MPR mode and transfers it to the volume worker once), and every control this story adds but planar rotate refuses there, so the story opens no GPU path on that tier either
- Tier B (WebGL2): n/a, same reason as tier A for both stack and MPR cells
- Tier C (CPU): full for stack cells. Every control in this story runs identically on tier C, because the page's 2D-canvas path and the native server are the only paths the story touches, the same tier answer F-263 phase 1's measurement controls declare (docs/lld/feature-availability.md 207-216). On an MPR cell the story adds nothing on any tier: rotate rides the existing stage transform and the lens and the two toggles refuse by name

All rows are stated for D-07. The HLD's tier table governs GPU
features, and this story adds none, so A and B are n/a rather than
degraded, and the CPU row is the honest answer. The MPR-cell rows
follow the pass 2 ruling in this file: no control of this story draws
a worker plane, so no new wasm export is needed and none is added.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture (mandatory, geometry arithmetic) | `rotatedExtents`, the helper `fitScale` calls: the exact swap at 0 and 90, the hand-computed 178.05125168440813 by 180.39381426862855 at 30 and 210 for the synthetic's 128 by 134.4 aspect-corrected picture within 1e-12, citing PS3.3 10.7.1.3 for the Pixel Spacing order, the plain 91 by 96 formula pair 126.80831174438393 by 128.6384387633061 within 1e-12, and the cross-check against `View::fit` and `View::scale` (view.rs 184-200) at 0, 30, 90 and 210 degrees, the page value the Rust scale times the least spacing 0.5 mm | A page module test beside the existing geometry fixtures, named in the new browser suite's unit arm, and the cross-check case in the Rust tests |
| fixture (mandatory, pixel sampling) | The lens fixture at viewport scale 1, factor 2 and ratio 2, the fixture setting `vp.zoomMode = "free"` with `vp.scale = 1` and calling `layoutViewport(vp)` before each row: CSS offset +24 samples page x 76.0, stored column 76, grey byte 255, CSS offsets +26 to +52 sample stored columns 77 to 90 at grey byte 0 (PS3.3 C.11.2.1.2.1), odd +25 samples page x 76.5, the centre of column 76, grey 255, and the edge +26, page x 77.0 exactly, the floor rule gives to column 77 and grey 0, the 30-degree row samples (74.392304845413264, 43.714285714285715) within 1e-9, stored cell (74, 43), and the vertical CSS offset +33.6 samples row 60 through aspectY 1.4 (PS3.3 10.7.1.3) | The same module, values hand-computed from the synthetic's own numbers (src/synthetic.rs 43, 73-90) |
| fixture (mandatory, cut geometry) | The slice intersection segment: target axial 128 by 96, Pixel Spacing `0.7\0.5`, cut by the sagittal source at x = 32, the index segment (64, 0) to (64, 67.857142857142857) within 1e-9 from a direct `reference_segment` call, and the reply and page segment (64.5, 0.5) to (64.5, 68.357142857142857) through `ImagePoint::from_index` (value.rs 49, 74-79), citing PS3.3 C.7.6.2.1.1 and 10.7.1.3 | The Rust link cases assert both segments, the browser case asserts the page segment |
| Rust case | The multi-source `/link` body parses, a source line with a field past `<token>` is refused, an unknown purpose is refused, a body past `LINK_SOURCES` source lines is refused by `parse`, a body carrying more than one `ref` source line is refused, the one-source form is refused, a target whose cell equals a source cell is not refused and the self pair is skipped, the reply attributes each result to its source by body order, a `grid` source against a coplanar target with scroll 1 answers index null, a body over `LINK_BODY_CAP` is refused from its declared length with the existing text, and a parallel pair answers with its named reason | `examples/folder-viewer/tests/preview.rs`: the existing `/link` cases at preview.rs 4646 to 5124 rewritten to the new grammar, each as one `ref` source against the same targets with the reply wrapped in one `sources` entry and their geometry expectations carried unchanged, the two-sources case (preview.rs 4788-4790) rewritten as two `ref` lines, still 400, beside a control case of one `ref` and one `cut` line answering 200, `link_body_cap_admits_the_largest_body` (preview.rs 4883) rewritten to 65536 source lines of 385 characters and nine targets at the new cap, and the new cases beside them |
| Browser case | AC1 to AC7 and AC14 to AC18 as written | The new suite `tests/browser/view-tools.mjs`, registered in `bin/ocelli.sh` at the suite list (line 70) and the gate arm (line 317) |
| Pin | The page carries the new button ids and sentences, the new pin over `NAV`'s length and the new ids holds after the growth, and the page's `LINK_SOURCES` matches the Rust value | `examples/folder-viewer/tests/preview.rs` |

## Parity surface covered

Appendix B's row is the class count, not per-tool rows:

> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |

(docs/hld/B-parity-surface.md 25). This story moves four of the 25
manipulation and utility tools into the showcase's delivered set:
planar rotate, advanced magnify, slice intersection and overlay grid.
Two behaviours of SliceIntersectionTool stay named gaps against
cornerstone3D 5.8.2, cited by line: dragging a cut line to scroll its
source and the double-click jump, both off or absent in this story and
defaulted off in the reference (`jumpToIntersectionOnDoubleClick:
false`, SliceIntersectionTool.js 43, handled at 181-203), beside slab
thickness and the other named gaps. There is no per-tool "Covered by"
column in the tracked file to cite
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
- docs/lld/public-api.md, the NUM paragraph at public-api.md 387 grows
  the optional `unitVersion` field of the exported `ContentItem`
  (packages/core/src/index.ts 242).
- docs/lld/benchmarks.md only if a bench subject is touched, which this
  plan does not propose (tools/bench/subjects.json untouched).

## User-facing documentation impact

- examples/folder-viewer/src/more.html, the F-263 row at more.html 155:
  the delivered controls sentence grows the four controls, moving them out
  of the "still need controls" list, and the unavailable reasons stay
  named (slab thickness, cut-line drag, the cut-line double click, the
  equal-division grid, rotatable cut lines,
  intermediate and boundary lines).
- examples/folder-viewer/src/use.html, the controls chapter: the four new
  controls, their refusals on remote, waveform, MPR and tile-mode cells,
  and the one-to-one
  rotation refusal sentence. The keys chapter states the new buttons take
  no keys (the F-263 phase 1 settlement).
- README.md, the viewer's control list at README.md 446-447, grows the
  four controls beside the existing rotate and magnifier entries.
- page.html's own help text: the lens button gains its help sentence
  beside the magnifier's `toggle-mag` entry at page.html 1258, whose
  "It copies them" stays true of the plain magnifier only.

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

## Lead rulings for design pass 2, 2026-11-24

From `.claude/reviews/F-283-design-pass-2.md`, carried into the body and
the acceptance inventory.

- **Lens on an MPR cell (ND8).** The lens refuses by name on an F-203 MPR
  cell, because the plane is drawn in the volume worker and the page holds
  no samples for it. No new wasm export is added by this story, and the
  tier rows say so for MPR cells. Planar rotate stays as ruled.
- **Cut-line drag and double click (ND10).** Not in this story. The More row
  and the plan's parity section name both as gaps against cornerstone3D
  5.8.2's SliceIntersectionTool, cited by line.
- **Link grammar (ND4, ND5, ND6, ND7).** One redesign, as the review
  describes: self pairs are skipped rather than refusing the body, each pair
  carries its purpose, results are attributed by body order with the page
  mapping the index to the image, the scroll answer applies only from the
  active cell's displayed-image line, cut and grid pairs send scroll 0, and
  every cap is a named-constant expression with its arithmetic recomputed.
- **Lens selection (ND9).** A separate lens button per viewport. The placing
  click does not reach the active tool.
- **Coding scheme version (NS2).** Choose the option that changes no saved
  document already written, and state its write set.

## Lead rulings after the AC14 and AC15 review pass 1, 2026-11-29

- **D1.** On a turned MPR cell, `volumePoint` and `volumeProbePixel` undo the turn with the same rotate step `clientToImage` uses, then map through the canvas's unturned box, so the readout names the drawn pixel. A row at 90 and 180 degrees points at a known corner and asserts the column and row named.
- **D2.** The MPR branch of `paintEdges` treats a turn as the stack branch does, hiding the orientation letters while the cell is turned. A row asserts no letter is drawn at 180 degrees and the letters return at 0.
- **D3.** On an MPR cell the wheel's gate reads the volume plane, never `currentImage(vp)` from the stack, so rotate planar on the wheel acts on every MPR cell, the preset's sagittal cell among them. The scroll-tool wheel's gate on an MPR cell is fixed by the same change. A row on the preset's sagittal cell.
- **S1.** Entering an MPR mode starts the plane unturned, as flips already do, and leaving it restores the stack's own rotation. The README, use.html and More say so.
- **S2.** The AC14 toggle row's fixture holds a stack cell as a link source beside the MPR cell, so deleting a refusal sends a request and the count goes red.
- **S3.** The AC14 and AC15 summary lines print only when their rows held.
- **N1.** The README list keeps its three-space indent. **N2.** The refusal and the clearing name the plane in the same words.

## Lead rulings after the AC14 and AC15 review pass 2, 2026-11-29

- **D1.** `volumeLayout` fits a turned plane through `rotatedExtents`, as the stack route does, so a quarter turn of a non-square plane stays whole in its cell. A row turns the preset's sagittal and coronal planes 90 degrees and asserts the drawn plane's turned box lies inside the cell.
- **S1.** A plane change inside an MPR mode starts the new plane unturned, as entering one does, and the README, use.html and More sentence names both cases. A row turns axial to 30 degrees, picks Sagittal and asserts 0.
- **N1.** The overlay grid and lens refusals name the plane in the clearing's words. **N2.** The AC14 summary line prints only when every AC14 row held, whatever its prefix. **N3.** `wheelTo` has a bound and names its row when it runs out.
