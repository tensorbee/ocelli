# F-264, Segmentation editing and DICOM interchange in the showcase

**Status**: draft
**Epic ref**: E38.59
**Sprint**: S49
**Estimate**: 5w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, lines 20:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section 26, lines 20 and 26:

```text
- No allocation in the render loop.
- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
```

`docs/hld/B-parity-surface.md`, Appendix B, lines 25, 29 and 31:

```text
| Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
| Segmentation representations | 3 | Labelmap, contour, surface |
| Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |
```

`docs/hld/26-differentiating-capabilities.md`, section 32, line 92, the only
HLD mention of writing a SEG:

```text
- Output lands in a labelmap texture and serialises to DICOM SEG carrying model identity, version, the prompt itself, and operator.
```

That sentence describes the future SAM2 capability, not this story. The HLD
says nothing further about segmentation editing controls, about a SEG writer,
or about a DICOM Part 10 encoder. `docs/hld/13-core-types.md`, section 16,
pins the `Pt<Canvas>`, `Pt<World>` and `Pt<Index>` contract quoted in the
intake draft above, and every edit route in this plan maps pointer input
through that contract.

The provider library's own declaration, `crates/ocelli-seg/src/lib.rs:8-18`:

```text
//! F-080 stamps a circle or a sphere into the label grid. F-084 reads a
//! segment, stores a label and reports the longest runs. F-081 erases a
//! rectangle, a circle or a sphere to background. F-082 flood-fills a
//! connected region and paint-fills every copy of one value. F-083 paints
//! a start-end span inside a rectangle or a circle. F-085 paints samples
//! inside a closed index polygon. F-086 writes each between-slice from the
//! nearer key and the union at one half. F-098 copies SEG frames in caller
//! order and keeps each referenced SOP on its own frame. F-099 imports an
//! RTSTRUCT contour when every patient z is within half the slice spacing.
```

Cornerstone3D 5.8.2 is the parity floor (D-11, operator ruling). The twelve
segmentation tool classes exist at
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/segmentation/`:
BrushTool, CircleROIStartEndThresholdTool, CircleScissorsTool,
LabelmapEditWithContour, PaintFillTool, RectangleROIStartEndThresholdTool,
RectangleROIThresholdTool, RectangleScissorsTool, SegmentBidirectionalTool,
SegmentLabelTool, SegmentSelectTool, SphereScissorsTool (directory listing,
read 2026-11-24). `BrushTool.js:15` reads `class BrushTool extends
LabelmapBaseTool` and `BrushTool.js:489` reaches interpolation through
`StrategyCallbacks.Interpolate`. The `@cornerstonejs/adapters` package is
not installed under `tools/oracle/node_modules/@cornerstonejs/` (directory
listing shows core, dicom-image-loader, metadata, tools, utils only), so no
adapters behaviour is cited.

## What the specification does not cover

The HLD names the capability families and the SEG serialisation end state.
It does not make the following decisions, which this plan makes:

1. Where edits run. The HLD is silent on whether segmentation editing is
   client-side or server-side. This plan runs every edit in the viewer's
   native Rust process, on a working labelmap held beside the held store,
   for the same reason F-251 puts ingest and compositing there: the pixel
   arithmetic exists once in Rust, and a labelmap aligned in patient space
   never crosses the wasm boundary (operator ruling).
2. The undo mechanism and its ordering against marks. F-095's
   `AnnotationState` undoes mark records in the page
   (`packages/core/src/annotation-state.ts:116-147`). The HLD says nothing
   about undoing voxel edits. This plan gives the editing session its own
   server-side undo and redo of inverse deltas and wires the page's undo
   control to dispatch to whichever store owns the newest entry in one
   combined journal. The interleaving semantics are Open question 2.
3. The brush radius unit. The provider takes one radius in index units
   (`crates/ocelli-seg/src/brush.rs:20` says "The centre and the radius are
   index units"). On non-square pixels one index radius is not a
   patient-space circle, so this plan exposes the radius in source index
   pixels and never converts it through one spacing for both axes.
4. The SEG writer's module placement and its exact module set. The tree has
   no Part 10 writer (`write_part10` and similar names grep to nothing under
   `crates/`, and the only writer in `ocelli-dicom` is the WFM1 JSON record
   writer at `crates/ocelli-dicom/src/waveform.rs:163-175`). This plan puts
   the writer in `ocelli-dicom`. Open question 1 records the alternative.
5. How the exported file reaches the user. The HLD says nothing about
   download delivery in the showcase. This plan returns the encoded Part 10
   bytes on the edit route and the page saves them with a download control.
   No download route exists in the route table today
   (`examples/folder-viewer/src/serve.rs:599-662` names every route and has
   no Content-Disposition reply, grep run 2026-11-24).
6. The working labelmap budget. F-203 gives volumes a byte budget as a
   `ViewerConfig` field with a named default constant
   (`.claude/plans/F-203-design.md`, Scope). The HLD states no labelmap
   budget. This plan copies that shape for the working labelmap.
7. Whether editing reaches MPR cells or the remote DICOMweb route. F-251
   names both unavailable for display
   (`.claude/plans/F-251-design.md:308-320`). This plan keeps both
   unavailable for editing and records the reasons in the reply and the
   More row, rather than inventing a partial answer.

## Problem and reproducer

At source tree `410a747f4412b7bca8d157fe57f8b061fbce3aa9` (git log, read
2026-11-24), open the folder viewer on any series and attempt to paint a
segmentation, undo it, and export the result as a DICOM SEG.

Expected observation: a brush paints a segment on the displayed frame, the
painting lands on the anatomy the pointer touched, undo removes exactly that
stroke, and an exported SEG re-imported through the same viewer shows the
same voxels on the same grid.

Current behaviour: nothing to attempt. The More matrix row for this story
reads "Not yet", "No complete viewer editing workflow"
(`examples/folder-viewer/src/more.html:172`). F-251 explicitly defers this
surface: "Segment editing, drawing tools, per-segment visibility toggles,
segment statistics and writing DICOM. They are F-264's"
(`.claude/plans/F-251-design.md:321-323`). The library providers all exist
(`crates/ocelli-seg/src/lib.rs:37-57` exports stamp_brush, cut_scissor,
flood_fill, paint_fill, threshold_roi, label_segment, segment_at,
segment_bidirectional, edit_labelmap_with_contour, interpolate_labelmap,
LabelGrid, LabelColourLut, present_labelmap and the SEG frame copy pair),
so the gap is the showcase wiring, the working labelmap lifecycle and the
DICOM interchange, not the providers. This is a story because the operator
allocated it to complete the usable segmentation library surface in the one
viewer, where "No disconnected panel or serialized payload alone is
acceptance" (BACKLOG allocation note, `docs/sprints/BACKLOG.md:452`).

## Scope, API and compatibility

### In scope, the local route end to end

The route shape follows F-203's MPR route and F-251's ingest route: the
native process produces the result, the page paints final bytes, and no
pixel arithmetic leaves Rust. F-251 lands first and this plan builds on its
module `examples/folder-viewer/src/segmentation.rs`, its `/preview`
segmentation field and its ingest refusals
(`.claude/plans/F-203-design.md:196-226`, `.claude/plans/F-251-design.md:202-266`).

- **The working labelmap.** One editable labelmap per held source series,
  stored in the viewer state beside F-251's ingest caches. It lives on the
  source series' own grid: one `LabelGrid`
  (`crates/ocelli-seg/src/labelmap.rs:56-63`, `width`, `height`,
  `width * height` u16 `indices`) per source frame, with the per-frame
  patient geometry F-203's `frame_plane` already derives. Created empty on
  the first edit, or seeded by F-251's ingest when a SEG is posted. The
  bytes are `frame count * width * height * 2`, checked against a
  `ViewerConfig` budget field whose default is a named constant beside the
  route, in the shape of F-203's volume budget
  (`.claude/plans/F-203-design.md:253-258`). Over budget refuses by name
  and the page keeps its current view.
- **Edit route.** A new `POST /seg-edit` route in the route table
  (`examples/folder-viewer/src/serve.rs:577-662`, where every data route is
  declared). The request names the held source series id, the cell, the
  action and its parameters, and one commit token. Actions and the
  providers they call, all verified present:
  - `brush` with shape `circle` or `sphere`, centre and radius in source
    index units, and the segment number, through `stamp_brush`
    (`crates/ocelli-seg/src/brush.rs:65`, signature
    `stamp_brush(grids: &mut [LabelGrid], brush: Brush)` where `Brush`
    carries `shape`, `center_x`, `center_y`, `center_z`, `radius`,
    `segment`, `brush.rs:22-32` for the fields read and the `segment`
    field shown by the scissors construction at `scissors.rs:81-110`).
  - `erase` through `cut_scissor`
    (`crates/ocelli-seg/src/scissors.rs:81`, `ScissorShape::Circle`,
    `Rectangle` or `Sphere`, which erases by stamping segment 0,
    `scissors.rs:81-110`).
  - `flood_fill` and `paint_fill`
    (`crates/ocelli-seg/src/fill.rs:35` and `:69`, both take
    `grid: &mut LabelGrid`, an `x`, a `y` and a `segment`).
  - `threshold` through `threshold_roi`
    (`crates/ocelli-seg/src/threshold.rs:81`, signature
    `threshold_roi(grid: &mut LabelGrid, values: &[f64], roi: ThresholdRoi)`).
    The route passes the source frame's stored values after the modality
    transform, so the span is in the same units the readout shows. An
    inside value that is not finite refuses `ThresholdError::Frame`
    (`threshold.rs:65`).
  - `polygon` through `edit_labelmap_with_contour`
    (`crates/ocelli-seg/src/contour_edit.rs:49`, takes
    `polygon: &[IndexPoint]` in grid index units, refuses fewer than three
    points at `:54-56`).
  - `interpolate` through `interpolate_labelmap`
    (`crates/ocelli-seg/src/interpolate.rs:37`, takes
    `grids: &mut [LabelGrid]` and one `segment`, writes each between-slice
    from the nearer key and the union at one half, `interpolate.rs:30`).
  - `select` and `label` through `segment_at` and `label_segment`
    (`crates/ocelli-seg/src/segment_tools.rs:60` and `:76`).
- **Pointer to index, the story's alignment rule.** The page sends canvas
  coordinates inside one batched request per animation frame, riding the
  existing preview job discipline (`page.html:9405-9411`,
  `schedulePreview` stores one job and one `requestAnimationFrame` sends
  it, and HLD section 26's batch rule quoted above). The route maps the
  canvas point through the cell's `View` mapping
  (`docs/lld/viewport.md:23-36`), through the display frame's
  `FrameGeometry::index_to_world`
  (`crates/ocelli-dicom/src/frame_geometry.rs:333`, cited by F-251), and
  then through the inverse of the working labelmap's own frame geometry to
  a source index. The mapping goes through patient space in both steps and
  never by a ratio of pixel sizes. The route names the frame the pointer
  landed on from the working labelmap's per-frame z positions, ordered by
  the source frames' own projected IPPs, never from a
  SpacingBetweenSlices tag (the defect class,
  `docs/sprints/CURRENT_SPRINT.md:61`).
- **Display.** The working labelmap is drawn by F-251's composite path: the
  `/preview` reply composites the overlay after the presentation mask
  post-pass in Rust (`.claude/plans/F-251-design.md:251-266`). After every
  committed edit the edit reply carries the counts the F-251 reply already
  names, plus the changed sample count the provider returns
  (`brush.rs:39-46` `BrushCoverage`, `fill.rs:13-20` `FillCoverage`,
  `threshold.rs:53-60` `ThresholdCoverage`, `interpolate.rs:12-19`
  `InterpolateCoverage`, `contour_edit.rs:21-28` `ContourEditCoverage`).
- **Undo and redo.** Each committed edit step stores an inverse delta: the
  touched index positions with their previous and new segment numbers, as
  run-length spans, never a full grid copy. The route accepts `undo` and
  `redo` actions on the same session. The redo stack clears on any new
  edit, the behaviour F-284 documents for the marks store
  (`packages/core/src/annotation-state.ts:93`, cited in
  `.claude/plans/F-284-design.md:311-313`). The stack is capped and the
  cap is a named constant beside the route, in the spirit of F-284's 50
  entry cap (`.claude/plans/F-284-design.md:312-314`). The page's undo and
  redo controls, delivered by F-284, dispatch to the editing session when
  the newest entry of one combined page-side journal is a segmentation
  step. F-284 orders before this story's visible undo acceptance
  (`docs/sprints/BACKLOG.md:452`, `docs/sprints/AS_BUILT.md:6374`).
- **Export.** A `POST /seg-export` action on the edit route (or a sibling
  route, decided at implementation design) encodes the working labelmap
  and the source geometry as a DICOM SEG file and returns the Part 10
  bytes. The writer is new. The tree has no Part 10 writer: grep for
  `write_part10`, `encode_part10` and similar names under `crates/`
  returns nothing (grep run 2026-11-24), `crates/ocelli-seg/src/seg_roundtrip.rs:1-6`
  states "This is not a Part 10 file", and `ocelli-dicom`'s only writer is
  the WFM1 JSON record writer (`crates/ocelli-dicom/src/waveform.rs:163-175`).
  The new writer lands in `crates/ocelli-dicom` as a new module beside the
  parse side. Written content, per PS3.3 C.8.20, C.7.6.16 and C.7.6.2:
  - File Meta Information with Media Storage SOP Class UID
    1.2.840.10008.5.1.4.1.1.66.4 (Segmentation Storage, PS3.6) and
    Explicit VR Little Endian (1.2.840.10008.1.2.1, PS3.5).
  - Frame of Reference UID (0020,0052) copied from the source series. A
    source whose frames disagree on it refuses the export by name.
  - Per-frame: a Per-frame Functional Groups Sequence item
    (5200,9230) per source frame, each carrying Plane Position Sequence
    (0020,9113) with that frame's own Image Position Patient (0020,0032),
    and Segment Identification Sequence (0062,0008) with the Referenced
    Segment Number (0062,0006). The IPPs are the source's own projected
    values, never values synthesised from a spacing tag.
  - Shared groups: Plane Orientation Sequence (0020,9117) with Image
    Orientation Patient (0020,0037), and Pixel Measures Sequence
    (0020,9116) with Pixel Spacing (0028,0030) in DICOM's row-then-column
    order (`crates/ocelli-pixel/src/image_plane.rs:82-87` documents the
    same order) and Slice Thickness (0018,0050).
  - The Segmentation Image module: Segmentation Type (0062,0001) BINARY,
    Bits Allocated 1, and a Segment Sequence (0062,0002) item per segment
    with its Recommended Display CIELab Value (0062,000D) encoded back
    from the segment's sRGB through the inverse of F-251's decode path
    (`cie_lab_to_linear_srgb` and `encode_srgb`,
    `crates/ocelli-pixel/src/icc.rs:482` and `:461`, cited by F-251). A
    segment whose colour has no CIELab inverse is named, not silently
    re-quantised.
  - Per-frame Referenced SOP Instance UIDs as F-251's ingest reads them
    (`crates/ocelli-seg/src/seg_roundtrip.rs:14` documents the field's
    meaning, "Referenced SOP instance UID. Empty is refused").
- **Import round trip.** F-251's ingest reads the exported file back
  through `parse_part10` (`crates/ocelli-dicom/src/parse.rs:309`) and the
  round-trip fixture compares the re-read voxels, frame by frame, against
  the working labelmap that produced the export, on the source grid.
- **Page controls.** Per-cell segmentation tool controls in `page.html`
  beside F-251's representation control, riding the same one-batched-
  request-per-frame discipline. A tool control sets the active editing
  action. The brush cursor is drawn by mapping the index-space brush
  boundary through the cell's view mapping, so on the synthetic series'
  non-square pixels (`0.7\0.5`, `examples/folder-viewer/src/synthetic.rs:6`)
  the on-screen cursor is the true ellipse of the index circle, never a
  circle invented in screen pixels.
- **Files.** No new crate dependency is needed for the writer:
  `examples/folder-viewer/Cargo.toml:19` already depends on
  `ocelli-dicom`, and F-251 adds `ocelli-seg`
  (`.claude/plans/F-251-design.md:301-304`). The More matrix F-264 row
  (`more.html:172`) moves from "Not yet" to the actual state.

### Explicit non-goals

- Editing on the remote DICOMweb route and in F-203's MPR cells, the same
  provider cut F-251 records (`.claude/plans/F-251-design.md:308-320`).
  Both reply with the named reason.
- Surface editing. No mesher and no DICOM Surface Segmentation parser exist
  (`crates/ocelli-seg/src/surface.rs` has no builder, and F-251's Open
  question 1 owns surface input, `.claude/plans/F-251-design.md:282-292`).
- Editing RTSTRUCT contour representations. `import_rtstruct_contour`
  (`crates/ocelli-seg/src/contour.rs:695-710`) imports, and F-251 displays.
  Writing RTSTRUCT is not in this story, and the operator's scope for the
  round trip is the SEG.
- A separate demo page, a text-only panel, or any pixel arithmetic in
  JavaScript (operator rulings, restated in the intake draft above).
- FRACTIONAL and UNSIGNED segmentation types, following F-251's refusal
  (`.claude/plans/F-251-design.md:215-216`).

### Compatibility

Existing workflows are unchanged. A `/preview` request without the
segmentation field returns today's reply exactly (F-251's compatibility
rule, `.claude/plans/F-251-design.md:330-335`). A `/seg-edit` request
against a series with no working labelmap creates it or refuses by name,
never touches the held store's frames. The route table's existing entries
are not modified except by adding the new route
(`examples/folder-viewer/src/serve.rs:599-662`). F-251's display path is
reused, not changed.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `POST /seg-edit`, new, route table `serve.rs:577-662` | `stamp_brush` `brush.rs:65`, `cut_scissor` `scissors.rs:81`, `flood_fill` `fill.rs:35`, `paint_fill` `fill.rs:69`, `threshold_roi` `threshold.rs:81`, `edit_labelmap_with_contour` `contour_edit.rs:49`, `interpolate_labelmap` `interpolate.rs:37`, `segment_at` `segment_tools.rs:60`, `label_segment` `segment_tools.rs:76` | The route owns canvas-to-source-index mapping, the commit token and single-flight per series | Edit reply with coverage counts and named refusals. A refusal leaves the working labelmap byte-identical (every provider documents that a refusal leaves the grid unchanged, e.g. `fill.rs:29` and `threshold.rs:72-73`) |
| `POST /seg-edit` `undo` and `redo` actions | The session's own inverse-delta stacks in the viewer state | One combined page-side journal decides which store the page's undo control dispatches to | The working labelmap returns to the prior step's exact bytes and the next `/preview` redraws it |
| `POST /seg-export`, new, on or beside the edit route | New SEG writer module in `crates/ocelli-dicom` beside `parse.rs:309` | The route owns geometry assembly and the Frame of Reference and segment tables | Part 10 bytes the page downloads. Refusals are named and return no bytes |
| `/preview` with F-251's segmentation field, `serve.rs:1132` | F-251's `composite_overlay` in `examples/folder-viewer/src/segmentation.rs` | Pure reader of the working labelmap. Never mutates it | The composited reply bytes after the mask post-pass |
| Page tool controls, `page.html` beside F-251's representation control | The two new routes above | One batched edit or preview job per animation frame (`page.html:9405-9411`) | Cursor geometry and painted overlay bytes |
| More matrix F-264 row, `more.html:172` | The actual reachable workflow and its named limits | Standing workflow test pattern | Row states the usable editing and interchange workflow and the unavailable cells with reasons |
| Existing S46 to S49 workflows | Unchanged providers | No change to any existing route entry `serve.rs:599-662` | Today's replies bit for bit |

Units and conversions have one owner each: the route owns canvas-to-index
mapping and its inverse. The providers own index-unit geometry
(`brush.rs:20`). F-251's ingest owns CIELab decode, the new writer owns the
CIELab encode. The page owns no conversion except passing canvas
coordinates and rendering the cursor by mapping through the existing view
mapping (`docs/lld/viewport.md:23-36`).

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Series displayed, no working labelmap | First `brush` action | Working labelmap created on the source grid within the budget, stamp applied, edit reply with coverage | Over-budget or refused source geometry: no labelmap created, page keeps its plain view, refusal named |
| Working labelmap exists | `brush`, `erase`, fills, `threshold`, `polygon`, `interpolate`, `select`, `label` | Provider mutates the grid, inverse delta pushed, redo cleared, edit reply counts | Provider error (e.g. `BrushError`, `FillError`, `ThresholdError::Degenerate`): grid unchanged, no history entry, refusal named |
| Working labelmap exists | `undo` | Grid restored to the prior step's bytes from the inverse delta, entry moves to redo | Empty stack: named refusal, grid unchanged |
| Working labelmap exists | `redo` | Grid restored forward | Empty stack or cleared redo: named refusal, grid unchanged |
| Pending edit in flight | Source `/forget`, cell change or frame change before commit | Stale reply discarded by the generation the request carries, same discipline as F-251's AC11 and AC12 (`.claude/plans/F-251-design.md:432-433`) | No old reply paints a new source or frame |
| Working labelmap exists | `export` | SEG bytes built from the current grids and the source geometry | Frames disagreeing on Frame of Reference UID, an empty labelmap, or a budget-level inconsistency refuse by name and return no bytes |
| Exported SEG posted back as a file | F-251 ingest on the new held file | Same voxels re-read on the source grid (AC round trip) | A file that fails F-251's named ingest refusals stays inspectable and draws nothing |
| Any state | Repeated identical edit request with the same commit token | Applied once. A second application with a new token stamps again, the provider's documented semantics (`brush.rs:65` has no idempotence contract) | n/a |

Invariants that span consumers: the working labelmap's grid geometry
equals the source series' frame geometry frame for frame, for every
consumer (display composite, export writer, round-trip ingest). The undo
journal's ordering is page-wide across marks and segmentation steps.
Redo is cleared by any new edit in either store.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Working labelmap grids | The edit route, inside the viewer state beside F-251's ingest caches | Series id plus a creation generation, not an address | The provider returns a coverage and the route stores the grids and pushes the inverse delta. The next `/preview` reply is the visible commit | A provider refusal stores nothing. A dropped connection after commit leaves the edit committed and undoable, because the delta is already pushed |
| Inverse-delta undo and redo stacks | The edit route | Same session identity as the grids | Delta push is atomic with the grid write | A refused edit pushes no delta. Repeating `undo` at an empty stack refuses by name and changes nothing |
| Encoded SEG bytes | The new writer, called by the export action | A new buffer per export, no cache | The route returns the complete byte buffer | A writer refusal returns an error reply and no partial file. A repeated export with unchanged input returns equal bytes, and equality is not relied on for idempotence |
| Downloaded file on the user's disk | The page's download control | The browser's download identity | The browser's own save | Outside the viewer's ownership. Re-export is safe to repeat |
| Held store frames | Existing `/file` route and `insert_posted` (`serve.rs:2587`, `held.rs:1582` per F-203) | Held file ids | Unchanged by this story | The edit route revalidates held ids before commit, as F-203 revalidates before `VolumeCache::insert` (`.claude/plans/F-203-design.md:267-270`) |

Side effects before the commit point: none outside process memory. The
route sets no browser or device state. The page's cursor is drawn after
the mapping reply or locally from mapped geometry, and a refused edit
never replaces the last drawn overlay. Failure injection tests stage a
valid edit, refuse the commit (held id revalidation failing), and then
retry, without losing the current visible overlay.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Each editing action paints through its provider on the displayed frame of the synthetic series: brush, eraser, flood fill, paint fill, rectangle threshold, circle threshold, polygon contour edit, between-slice interpolate, segment select and label all produce visible overlay changes through the real routes | Named browser workflow in the canonical viewer, per-action assertion on the composited bytes and the edit reply counts | A text or statistics panel, a disconnected control, a JavaScript re-implementation of any provider, or a library call no route reaches counted as usable | integrated browser plus route tests |
| AC2 | A brush press at a known canvas point on a panned and zoomed cell of the synthetic series lands on the hand-computed source index through the view mapping and both frame geometries, patient space both steps | Fixture W1, hand-computed, citing PS3.3 C.7.6.2 and `docs/lld/viewport.md:23-36` | Mapping canvas to source index by a ratio of pixel sizes, or through only one of the two geometries | implementation fixture and route test |
| AC3 | On the synthetic series' non-square pixels (`0.7\0.5`, `synthetic.rs:6`), a brush of one index radius covers the hand-computed per-axis extents (a wider row extent than column extent in millimetres), and the drawn cursor is the projected ellipse, not a screen circle | Fixture W2, hand-computed from the index circle's projection | Converting the radius through one spacing for both axes, or drawing a screen-space circle that lies about the stamped region | implementation fixture and integrated browser |
| AC4 | The display frame number and the source frame index disagree when the display order differs from the source order, and the brush stamps the working labelmap of the source frame the pointer's patient z selects, not the frame at the display position's number | Fixture W3, hand-computed, citing PS3.3 C.7.6.2 | Using the display frame number as the source slice index, the defect class's "drawing frame n's pixels labelled as frame m" (`CURRENT_SPRINT.md:61`) | implementation fixture and route test |
| AC5 | The sphere brush's slice reach on a series with IPP step 1.0 mm and Slice Thickness 2.0 mm follows the consecutive projected IPP z differences, never SpacingBetweenSlices | Fixture W4, hand-computed, citing PS3.3 C.7.6.2 and `CURRENT_SPRINT.md:61` | Taking slice spacing from a SpacingBetweenSlices tag, misplacing every slice when frames overlap or gap | implementation fixture and route test |
| AC6 | Threshold paints where the source value is inside the span in modality-corrected units on the synthetic CT (the rescaled HU value, not the stored value) | Fixture W5, hand-computed from `synthetic.rs:75`'s stored samples and the file's rescale pair | Passing stored values where the readout shows corrected units, or inventing a second modality transform | implementation fixture and route test |
| AC7 | Export writes a SEG whose frames each carry the source's own IPP (fixture source with unequal IPP steps), the source's Frame of Reference UID, row-then-column Pixel Spacing and per-frame Referenced Segment Numbers, and F-251's ingest reads it back to the same voxels on the source grid, frame for frame | Fixture R1, the story's round trip, hand-computed, citing PS3.3 C.8.20, C.7.6.16 and C.7.6.2 | Synthesising per-frame positions from a spacing tag, swapping the Pixel Spacing pair, or a round trip through a shared private format instead of the real consumer | implementation fixture and route test |
| AC8 | The exported BINARY pixel data packs MSB-first per PS3.5 Section 8.2: fixture W6's known segment pattern reads back through F-251's ingest with identical segment numbers | Fixture W6, hand-computed | LSB-first packing in the new writer, or a reader and writer that agree with each other and not with the standard | implementation fixture and route test |
| AC9 | Segment colours survive the round trip through Recommended Display CIELab Value (0062,000D): the white triplet `[65535, 32768, 32768]` decodes to sRGB bytes 255, 255, 255 and re-encodes to the same triplet | Fixture W7, hand-computed through `cie_lab_to_linear_srgb` (`icc.rs:482`) and `encode_srgb` (`icc.rs:461`) | Writing sRGB bytes into the CIELab element, or a round trip that only works on one hand-picked colour | implementation fixture |
| AC10 | A segment with no colour is named and skipped on export, never invented, following F-251's ingest rule (`.claude/plans/F-251-design.md:226-227`) | Fixture W7 refusal row | Inventing a default colour or failing the whole export silently | implementation route test |
| AC11 | Undo after any committed edit restores the working labelmap to the prior step's exact bytes and the next `/preview` redraws them. Redo restores forward. Any new edit clears redo | Browser undo case riding F-284's delivered controls, plus the route twin on the inverse deltas | An undo that recomputes instead of restoring, a delta taken from the wrong grid, or redo surviving a new edit | integrated browser, after F-284 lands |
| AC12 | Provider refusals (seed outside the grid, fewer than three polygon points, inverted threshold span, empty stack undo) leave the grid unchanged, push no history entry and are named in the reply | Negative route cases over the real providers' documented refusals (`fill.rs:29`, `contour_edit.rs:54-56`, `threshold.rs:73`) | A refusal that partially commits or that is swallowed into a generic error | implementation route test |
| AC13 | Over-budget creation refuses by name and keeps the last usable view. `/forget` of the source series in either form drops the working labelmap and any pending reply. A valid retry after each refusal works before and after settlement | Lifecycle route and browser case with a small configured budget | A refusal replacing the last usable view, a stale actor answering for a forgotten series, or a partial commit | integrated browser and route test |
| AC14 | Existing S46 to S49 workflows stay reachable: every permanent suite passes on the final stacked source, and a `/preview` request without the segmentation field returns today's reply bit for bit | Existing permanent suites and the no-field route assertion | A new route entry or control breaking another source or viewport kind | integration |
| AC15 | Tiers: the showcase editing and interchange answer is identical on tier A, B and C, because every edit, composite and export runs server-side in Rust in the native viewer process on every tier, and the reply names the real capability reasons for the unavailable cells (remote route, MPR cells, surface editing) | Tier observation through the existing tier mechanism and forced-refusal controls. The More row names the reasons | A tier-dependent different answer, a counterfeit CPU fallback, or an unavailability reported without its reason | external where a second physical tier is required, otherwise integrated |
| AC16 | The More matrix F-264 row (`more.html:172`) and use.html name the usable editing and interchange workflow, its limits and the evidence, and the row no longer says "No complete viewer editing workflow" | More matrix check in the standing workflow test pattern | Library-only or route-only status passed off as viewer availability | integration |

## Approach

The smallest implementation in terms of the transcribed source:

1. F-251's module and routes exist first. This story adds the working
   labelmap state and the `POST /seg-edit` route beside them, in
   `examples/folder-viewer/src/segmentation.rs`, reusing F-203's
   single-flight and held-id revalidation pattern
   (`.claude/plans/F-203-design.md:259-270`).
2. The pointer-to-index mapping is one named function in
   `segmentation.rs`, composing `docs/lld/viewport.md`'s canvas mapping
   with the two frame geometries. It is pinned by fixture W1 before any
   tool is wired.
3. The undo stacks are two `Vec` of run-length deltas inside the session
   state. No new trait and no new generic parameter, because one concrete
   session type has one user.
4. The SEG writer is one new module in `crates/ocelli-dicom`, function
   shaped like `encode_seg` (`crates/ocelli-seg/src/seg_roundtrip.rs:108`):
   borrowed input, one result buffer, named refusals. The viewer's export
   action assembles the writer's input from the working labelmap and the
   source geometry F-203's `frame_plane` already derives.
5. Rejected alternatives: editing in JavaScript against a wasm export
   (no segmentation surface exists in `ocelli-wasm`, `crates/ocelli-wasm/src/lib.rs`
   greps clean for seg, brush and labelmap names, run 2026-11-24, and it
   would duplicate patient-space mapping in the shell). Client-side
   snapshot undo (memory per step is a full grid copy, against the
   provider's own delta-sized coverage returns). A separate demo page
   (refused by the allocation note).

## Dependencies, write ownership and resources

Declared dependencies (`docs/sprints/BACKLOG.md:452`): F-251, F-263, F-284,
F-080, F-095, F-096. Source-level dependencies measured in the tree:

- F-251 owns `examples/folder-viewer/src/segmentation.rs`, the `/preview`
  segmentation field and the ingest. This story writes into the same
  module. Safe order: F-251 first, no concurrent writers to that file.
- F-284 owns the page's undo and redo controls and the marks store. This
  story's undo dispatch touches the same controls. Safe order: F-284
  first, which the allocation states ("F-284 orders before F-264 visible
  undo acceptance", `docs/sprints/BACKLOG.md:452`,
  `docs/sprints/AS_BUILT.md:6374`).
- F-203 owns the route table's new-route pattern and the viewer state's
  single-flight shape. F-264 adds entries, it does not rewrite entries.
- The providers in `crates/ocelli-seg` are done (BACKLOG rows F-080
  through F-086 marked done, `docs/sprints/BACKLOG.md:264-270`) and are
  read-only dependencies here.
- The new writer module in `crates/ocelli-dicom` is a new file with one
  writer. No other story writes it.
- Browser and GPU observations use one allocated resource slot. Nothing in
  this story allocates in a render loop. The render loop is untouched:
  edits arrive as request replies through the existing paint path.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check ocelli-dicom` for
the writer module, the route tests under `examples/folder-viewer/tests/`
(the existing pattern is `preview.rs`, which drives a real viewer and real
Part 10 bytes, `examples/folder-viewer/tests/preview.rs:2815`), and the
browser case for the page half. Final required profile: the feature
profile on the final staged integration tree, recorded with exact source,
binary, selected tests, direct exits and observations. Evidence
invalidation: any change to F-251's ingest refusals, to the writer's
module set, or to the mapping function invalidates the fixtures built on
them. Performance: this story adds no new hot path. The edit echo rides
the existing preview reply path, and no benchmark subject covers
segmentation (`tools/bench/subjects.json` greps clean for seg, run
2026-11-24), so no new or changed benchmark row is claimed. If
implementation shows the edit echo needs one, it is added as a subject
first and measured, never claimed. A missing idle-host observation stays
open evidence and is never recorded as a pass, per the operator's standing
ruling. The sprint profile runs once at sprint close under the current
workflow.

## Boundary and tier

- wasm-bindgen: not touched. No new export in `ocelli-wasm`.
- Pixels across the boundary: no. The native process owns the grids, the
  composite and the encoded bytes.
- Render-loop allocation: none. Edits are request replies outside any
  render loop, and the composite reuses F-251's pre-sized buffers.
- unsafe: none. The writer module is safe Rust.
- Tier A (WebGPU): full. The showcase answer is produced server-side in
  Rust and is tier-independent, the same answer F-251 gives for display
  (`.claude/plans/F-251-design.md:435`).
- Tier B (WebGL2): full, for the same reason. The browser's tier changes
  nothing about where edits run.
- Tier C (CPU): full, for the same reason. The native viewer process is
  not the tier-C wasm raster path. The named unavailable cells (remote
  route, MPR cells, surface editing) refuse identically on every tier,
  before any sample is read.

All three rows are the same answer because the feature does not run in the
browser's GPU path at all. `docs/lld/feature-availability.md:37-38` shows
the F-063 to F-067 library overlay paths as the tier-gated family. This
story does not change those paths, so their existing declarations stand.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture W1 | Canvas point to source index through patient space lands on the hand-computed index, citing PS3.3 C.7.6.2 and `docs/lld/viewport.md:23-36` | Route test in `examples/folder-viewer/tests/` |
| fixture W2 | One index radius on non-square pixels covers per-axis extents 0.7/0.5 apart in millimetres, citing PS3.3 C.7.6.2 | Route test and the browser cursor observation |
| fixture W3 | The pointer's patient z selects the source frame when display order differs from source order, citing PS3.3 C.7.6.2 | Route test |
| fixture W4 | Sphere reach follows consecutive IPP z steps of 1.0 mm against Slice Thickness 2.0 mm, citing PS3.3 C.7.6.2 and `CURRENT_SPRINT.md:61` | Route test |
| fixture W5 | Threshold spans match modality-corrected values from `synthetic.rs:75`'s stored samples | Route test |
| fixture R1 | Export then F-251 ingest reads back identical voxels, per-frame IPPs and Frame of Reference UID on the source grid, citing PS3.3 C.8.20 and C.7.6.16 | Route test, the story's round trip |
| fixture W6 | Writer BINARY packing is MSB-first, citing PS3.5 Section 8.2 | Route test against `parse_part10` |
| fixture W7 | CIELab colour round trip, white triplet to bytes 255, 255, 255 and back, citing `icc.rs:482` and `icc.rs:461` | Unit test in `crates/ocelli-dicom` or `ocelli-pixel`'s consumer |
| negative set | Provider refusals leave the grid byte-identical and push no delta | Route tests |
| lifecycle set | Budget refusal, `/forget`, stale reply discard, retry before and after settlement | Route twin plus browser case |
| integration | No-field `/preview` byte equality, permanent suites | `examples/folder-viewer/tests/` and the standing workflow pattern |

The fixtures reuse the synthetic series builder
(`examples/folder-viewer/src/synthetic.rs:17`, `slice(index)` builds real
Part 10 bytes) and follow F-251's fixture pattern
(`.claude/plans/F-251-design.md:422-431`).

## Parity surface covered

Rows this story can establish, from `docs/hld/B-parity-surface.md`:

- Tool classes, the 12 segmentation classes (line 25): this story exposes
  the showcase counterparts of BrushTool, the three ScissorsTool variants,
  PaintFillTool, the three ROI threshold tools, LabelmapEditWithContour,
  SegmentLabelTool and SegmentSelectTool. SegmentBidirectionalTool is
  delivered as a measurement mark by F-263 (`more.html:155` names
  bidirectional as a saved kind), not as an editing control here.
- Segmentation representations, 3 (line 29): labelmap editing. Contour and
  surface stay read-only (F-251) and the refusal reason is named.
- Adapters, 4 (line 31): the SEG half. Writing SEG is new. RTSTRUCT
  import is F-099 and F-251. Writing RTSTRUCT, SR TID 1500 and parametric
  map remain unavailable and are not claimed. The
  `@cornerstonejs/adapters` package is not installed
  (`tools/oracle/node_modules/@cornerstonejs/` listing, read 2026-11-24),
  so no adapters behaviour is cited against the floor.

## Deviations

None. No tolerance changes, no gate changes, no new deviation from
`docs/hld/DEVIATIONS.md`. The brush radius unit in index pixels follows
the provider's documented contract (`brush.rs:20`) and is not a departure
from a written rule.

## LLD impact

- `docs/lld/feature-availability.md`: a new one-declaration row for
  editing and interchange, following the section at `:48-53`, naming
  Available on every tier with the named unavailable cells.
- `docs/lld/viewport.md`: no change. The view mapping is consumed, not
  extended.
- `docs/lld/volumes.md` and the other provider LLDs: no change. No
  provider contract is extended.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html:172`: the F-264 row moves from
  "Not yet" to the actual state with limits and evidence, in the standing
  workflow test pattern.
- `examples/folder-viewer/src/use.html`: a section on editing a
  segmentation, undoing it, and exporting and re-importing a SEG, naming
  the unavailable cells.
- `README.md`: no change beyond what the viewer's feature list already
  defers to use.html, verified at implementation time.

## Open questions

1. **Writer placement.** The SEG Part 10 writer in `crates/ocelli-dicom`
   (this plan's choice, beside `parse.rs`, mirroring the WFM1 writer
   precedent `crates/ocelli-dicom/src/waveform.rs:163`) versus a
   viewer-local module in `examples/folder-viewer/src/`. Affects AC7
   through AC10 and the fixture locations. Decision owner: lead, at
   design approval. Consequence of deferral: the fixtures' home is
   undecided and `ocelli-dicom`'s public surface grows or does not.
2. **Undo interleaving.** Whether one combined page-side journal orders
   mark steps (F-284's store) and segmentation steps (this story's
   session) in a single undo order, or whether the two stores undo
   independently with the control dispatching to whichever store is
   active. Affects AC11. Options: combined journal (one user-visible
   order, more coupling to F-284's store) or per-store stacks with
   tool-conditional dispatch (simpler, but undoing a mark after painting
   needs two presses or a policy). Decision owner: lead with F-284's
   implementer. Consequence of deferral: the undo control's behaviour on
   mixed edits is undefined and AC11 cannot be written concretely.
3. **Export delivery.** Whether the export route returns bytes for a
   browser download (this plan's choice) or posts the file back into the
   held store as a new held file, or both. Affects AC13's lifecycle rows
   and the use.html text. No download route exists today (grep over
   `serve.rs:599-662`, run 2026-11-24). Decision owner: lead. Consequence
   of deferral: the page control's semantics stay open.
4. **Route shape.** One `POST /seg-edit` route with an action field
   versus separate export and edit routes. This plan drafts one edit
   route and an export action on it or beside it. Affects the route
   table's growth and the refusal vocabulary. Decision owner: lead, at
   implementation design. Consequence of deferral: small, the fixtures
   do not depend on it.
5. **Threshold value units.** This plan passes modality-corrected values
   so the span matches the readout. If F-251's ingest or the held frame
   values are stored units, the route applies the modality transform once
   and names it. Affects W5. Decision owner: lead. Consequence of
   deferral: the threshold span's unit is ambiguous and W5 cannot pin
   it.
