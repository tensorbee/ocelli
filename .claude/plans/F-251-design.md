# F-251, Labelmap, contour and surface segmentation displays in the showcase

**Status**: draft
**Epic ref**: E38.46
**Sprint**: S49
**Estimate**: 5w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md:20`, section 7, the tier rule every tier-gated
feature declares under:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders,
storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's
downlevel profile: fragment shaders only, no compute, no storage buffers, a
conservative 3D-texture floor of 256. Every feature declares the tier it
needs; the tier resolves once at startup.
```

`docs/hld/DEVIATIONS.md:24`, row D-07, which adds the third tier this plan's
tier rows answer:

> | D-07 | §7, "Two capability tiers, one codebase", both of them GPU | A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer |

`docs/hld/B-parity-surface.md:25,26,29,31`, the capability families this
story touches, quoted verbatim:

> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
> | Segmentation representations | 3 | Labelmap, contour, surface |
> | Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |

`docs/hld/23-performance-rules.md`, section 26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

The DICOM rules this story's numbers cite:

- `crates/ocelli-seg/src/labelmap.rs:3-6`, the crate's own transcription:
  "DICOM PS3.3 C.8.20.2 says a segmentation pixel is a segment number and
  that 0 is background. The colour table is addressed from segment 1."
- `crates/ocelli-seg/src/seg_roundtrip.rs:1-6`: "PS3.3 C.8.20.2 says a
  segmentation pixel is a segment number and that 0 is background. Frame
  order is the caller order. The referenced SOP instance UID stays on the
  frame that carried it. This is not a Part 10 file."
- `crates/ocelli-dicom/src/frame_geometry.rs:226-232`, the geometry
  resolution order the ingest reuses: "Image Position Patient, Image
  Orientation Patient and Pixel Spacing are resolved per-frame first, then
  shared, then at the top level, which is DICOM PS3.3 C.7.6.16.1.1's order."
- Pixel geometry comes from PS3.3 C.7.6.2 (Image Position Patient, Image
  Orientation Patient, PixelSpacing row-then-column), which
  `FrameGeometry::derive` and `ImagePlane::index_to_world`
  (`crates/ocelli-pixel/src/image_plane.rs:204`) already implement and which
  this story reuses rather than re-derives.
- Bit-packed BINARY segmentation pixel data is ordered by PS3.5 Section 8.2:
  the first pixel is the most significant bit of the first byte.
- Segment display colour comes from Recommended Display CIELab Value
  (0062,000D) in PS3.3 C.8.20's segment attributes, decoded through the
  landed CIELab u16 decode whose own citation is PS3.3 C.10.7.1.1
  (`crates/ocelli-pixel/src/icc.rs:471`).

`docs/lld/feature-availability.md:37`, the landed capability contract this
story makes usable, quoted verbatim:

> | Composite `SegOverlay` | F-063, F-064, F-065 and F-066 in `ocelli-seg` and `ocelli-render` | Tier A and tier B upload `present_labelmap`, `present_contour` or `present_surface` bytes and a copy shader draws them. The viewport stores one representation. A new overlay starts as labelmap. A mismatch uploads nothing. Tier C is those presenters and the enum. `show_labelmap`, `show_contour`, `show_surface` and `RenderGraph::new` return unavailable before a GPU image. The contour stroke does not fill and it keeps the LUT alpha. The surface covers pixel centres and keeps the LUT alpha |

`docs/lld/render-graph.md:43-45` and `:69`, the library overlay contract:

> **The composite overlay copies presenter bytes.** `show_labelmap` uploads
> the RGBA8 from `present_labelmap` in `ocelli-seg`. Index 0 is background
> and stays transparent.
> **The overlay remembers one representation.** A new composite overlay

`docs/lld/render-graph.md:99`, the known library gap this plan's showcase
compositing does not share:

> The overlay shader still replaces pixels inside its grid rather than alpha-blending over the base, a known gap against cornerstone3D 5.8.2. F-286 records the alpha-compositing follow-up, unscheduled with a provisional estimate of one week. No production caller currently registers two viewports into one texture, so the current viewer cannot expose this gap.

cornerstone3D 5.8.2, the parity reference (D-11), names the same three
representations: `SegmentationRepresentations` is
`Labelmap = "Labelmap"`, `Contour = "Contour"`, `Surface = "Surface"`
(`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/enums/SegmentationRepresentations.js:3-5`).
Its labelmap display resolves the labelmap's own image references rather
than assuming the viewport's grid
(`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/stateManagement/segmentation/labelmapModel/labelmapImageIdMapping.d.ts:2-5`
declares `getReferencedImageIdForImageIndex` and
`getLabelmapImageIdsForReferencedImageId`), and its per-representation
display registry is keyed by representation type
(`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/stateManagement/segmentation/SegmentationRepresentationDisplayRegistry.js:1-8`).

## What the specification does not cover

The HLD names the three segmentation representations and the SEG and RTSTRUCT
adapters as capability families (`docs/hld/B-parity-surface.md:29,31`), and
section 7 plus D-07 fix the tier contract. The HLD does not specify any of
the following, which this draft decides. Each is a plan decision, not a
transcribed rule:

- How a segmentation object enters the showcase viewer. The HLD lists the
  adapter families but says nothing about which files the showcase accepts,
  where they are held, or which route produces the display.
- The showcase display path itself. The library's GPU overlay
  (`show_labelmap`, `show_contour`, `show_surface`,
  `crates/ocelli-render/src/graph.rs:4363,4425,4479`) needs a
  `GpuContext`, and the showcase page creates no `RenderGraph` and
  `ocelli-wasm` exports no segmentation surface (the crate sources are
  `canvas.rs`, `cpu_resize.rs`, `lib.rs`, `panic.rs`, `remote.rs`,
  `remote_waveform.rs`, `session.rs`, `tier_label.rs`, `video.rs` and a
  `video/` directory under `crates/ocelli-wasm/src/`, and grep finds no seg,
  labelmap or overlay export). The HLD is silent on a CPU presenter consumer.
- The composite order between the DICOM presentation mask post-pass and a
  segmentation overlay, and the compositing arithmetic on the CPU path.
- Which DICOM SEG Segmentation Types are ingested, and how bit-packed
  BINARY frames are unpacked.
- How RTSTRUCT contours are matched to displayed frames, and what happens on
  a frame whose plane a contour does not share.
- Any surface input. `SurfaceMesh` (`crates/ocelli-seg/src/surface.rs:16-23`)
  is hand-built in tests only (`crates/ocelli-seg/tests/surface.rs:39`),
  no mesher and no DICOM surface parser exist in the tree, and
  `present_surface` requires every vertex to sit on the display plane's z
  (`crates/ocelli-seg/src/surface.rs:79-81`, through
  `project`'s bits-equal z rule at `crates/ocelli-seg/src/contour.rs:632-635`).
- Control placement in the page and the per-cell representation vocabulary.
- Whether segmentation display extends to F-203's MPR cells.

Where the HLD is silent this plan says so plainly rather than filling the gap
with cornerstone behaviour. cornerstone3D 5.8.2 renders segmentations through
vtk.js actors in its own WebGL scene, which is not a rule this codebase can
transcribe, and no cornerstone pixel comparison is claimed anywhere in this
plan.

## Problem and reproducer

Today no segmentation display exists in the showcase viewer. The More matrix
says so in its own words, `examples/folder-viewer/src/more.html:171`:

> Labelmap, contour and surface segmentation display | Supported | Rendering built | Not yet. No segmentation display workflow | S49: F-251

The library side is landed and done: F-063 to F-066 and F-067 are `done`
(`docs/sprints/BACKLOG.md:226-230`), the presenters exist
(`present_labelmap`, `crates/ocelli-seg/src/labelmap.rs:99`,
`present_contour`, `crates/ocelli-seg/src/contour.rs:82`,
`present_surface`, `crates/ocelli-seg/src/surface.rs:51`), the
representation registry is the `Representation` enum
(`crates/ocelli-seg/src/lib.rs:63-71`), and the GPU upload paths refuse tier
C before reading (`crates/ocelli-render/src/graph.rs:4371-4373` for
labelmap, with the contour and surface twins beside it).

The consumer side is absent:

- `examples/folder-viewer/Cargo.toml:15-27` depends on ocelli-cache, codec,
  core, dicom, geom, pixel, render and viewport. It does not depend on
  `ocelli-seg`.
- No file in `examples/folder-viewer/src/` names segmentation: grep for
  `segment`, `labelmap`, `contour` and `surface` over
  `page.html`, `serve.rs` and `preview.rs` returns zero matches.
- No SEG or RTSTRUCT ingest exists. `crates/ocelli-dicom/src/` has no SEG
  parsing: grep for `Segmentation` and `RTSTRUCT` over its sources finds
  only `SEGMENTED_PALETTE_DATA` (`crates/ocelli-dicom/src/frame_open.rs:65`),
  which is palette colour lookup data, not a segmentation object.
  `decode_seg` and `encode_seg`
  (`crates/ocelli-seg/src/seg_roundtrip.rs:119,108`) are a logical frame round
  trip over already-decoded values, and their own doc says "This is not a
  Part 10 file". `import_rtstruct_contour`
  (`crates/ocelli-seg/src/contour.rs:710`) takes already-extracted patient
  points. No route in `examples/folder-viewer/src/serve.rs` names
  segmentation. The logical round trip functions are `decode_seg`
  (`crates/ocelli-seg/src/seg_roundtrip.rs:119`) and `encode_seg`
  (`crates/ocelli-seg/src/seg_roundtrip.rs:108`).
- The viewer's held store accepts posted files through
  `file_route` (`serve.rs:2558`), whose `inspect_post`
  (`preview.rs:3703-3724`) parses Part 10 and answers an inspection reply. A
  posted DICOM SEG reaches the held store as bytes today, but nothing can
  display it as a segmentation.

Reproducer: at the current source tree, post a folder holding a DICOM SEG
object and its source CT series, open the CT series, and look for any control
or workflow that draws the segmentation. There is none. The library
capability is unreachable from the one user-facing viewer, which is exactly
the gap the allocation note names: "Existing library segmentation rendering
must become usable in the same viewer."
(`docs/sprints/allocation.json`, F-251 notes).

The quietly wrong case this sprint's defect class names
(`docs/sprints/CURRENT_SPRINT.md:59`, F-251 sentence): "the quietly wrong
case is drawing a labelmap built on a different grid straight onto the
display volume, painting the structure a slice or a row off." A real SEG
frame carries its own Rows, Columns, PixelSpacing and Image Position
Patient, which may differ from the displayed source frame's. Copying its
segment numbers into the display grid in index order paints the structure
shifted by the grid difference, which is invisible on a fixture where the
two grids agree and wrong on every real study.

## Scope, API and compatibility

In scope, the local route end to end, following the route F-203 chose for
MPR (`.claude/plans/F-203-design.md`, Scope): the native process produces the
display, the page paints final bytes, and no pixel arithmetic leaves Rust.

- **SEG ingest.** A new viewer module
  `examples/folder-viewer/src/segmentation.rs`, declared in
  `examples/folder-viewer/src/lib.rs` beside the other feature modules
  (`mod series_window;` is at `lib.rs:25`). It reads a held file's bytes
  through `parse_part10` (`crates/ocelli-dicom/src/parse.rs:309`) and owns:
  - Frame segment numbers. Segmentation Type BINARY is unpacked by a new
    named function `unpack_binary_frames` in that module, MSB-first per
    PS3.5 Section 8.2. Segmentation Types FRACTIONAL and UNSIGNED are
    refused by name in this story, each with a test.
  - Per-frame geometry through `FrameGeometry::derive`
    (`crates/ocelli-dicom/src/frame_geometry.rs:243`) on the SEG's own
    functional-group projection, so a SEG frame carries its own IPP, IOP,
    PixelSpacing and Frame of Reference UID, resolved per-frame first, then
    shared, then top level (PS3.3 C.7.6.16.1.1).
  - The segment table: Segment Number and Recommended Display CIELab Value
    (0062,000D) through `cie_lab_to_linear_srgb`
    (`crates/ocelli-pixel/src/icc.rs:482`) and `encode_srgb`
    (`crates/ocelli-pixel/src/icc.rs:461`) into `LabelColourLut::from_segment_one`
    (`crates/ocelli-seg/src/labelmap.rs:37`). A segment with no colour is
    named and skipped, never invented.
  - Each frame's referenced source SOP instance UIDs, in the spirit of
    `SegFrame.referenced_sop_instance_uid`
    (`crates/ocelli-seg/src/seg_roundtrip.rs:12`).
  - A geometry cross-check per frame: the SEG frame's own IPP z and the
    referenced source frame's IPP z must agree, or the frame is named and
    not drawn (AC3). A missing Frame of Reference UID match with the
    displayed series is a named refusal.
  - One ingest result per held SEG id, stored in the viewer state beside the
    held store's own caches, single-flight per id, revalidated against both
    `/forget` forms (`serve.rs:2840`, the id list form and the page token
    form) exactly as F-203 revalidates its volume cache.
- **Patient-space alignment, the story's core rule.** A new named function
  `align_labelmap` in `segmentation.rs` builds the display-grid
  `LabelGrid` (`crates/ocelli-seg/src/labelmap.rs:56-62`) for the displayed
  frame: each display pixel centre `(c, r)` is sent through the display
  frame's `FrameGeometry::index_to_world`
  (`crates/ocelli-dicom/src/frame_geometry.rs:333`), then through the
  inverse of the SEG frame's own `index_to_world`, and the SEG frame's
  segment number is sampled at the floored index when it lies inside the
  SEG grid, background 0 otherwise. A label is categorical, so the sample is
  nearest, never interpolated. The display grid may differ from the SEG grid
  in rows, columns, spacing and position. The alignment goes through patient
  space with the SEG frame's own geometry and never in index order.
- **Display route.** The `/preview` request (`serve.rs:599`,
  `preview_route` at `serve.rs:1132`) gains an optional segmentation field
  naming the held SEG or RTSTRUCT file id, the representation
  (`labelmap` fill, `labelmap` outline, `contour`, `surface`) and nothing
  else. The preview post-pass composites the overlay into the reply's own
  bytes in Rust, after the presentation mask post-pass
  (`apply_mask_post_pass`, `preview.rs:1818`), because PS3.3 C.9 masks are
  image presentation and the segmentation overlay is annotation above the
  image. `hide_presentation_mask` hides the mask only, never the overlay.
  The compositing is a new named function `composite_overlay` in
  `segmentation.rs`: `out = colour * a + base * (1 - a)` per channel in
  f32, with the final byte through the named byte rule `display_index`
  (`crates/ocelli-render/src/colour.rs:554`, exact tie to the even byte
  since F-239). The reply names what was drawn: matched and unmatched SEG
  frame counts, skipped contour items, and every named refusal. A refusal
  leaves the reply's image bytes unchanged.
- **Contour ingest and display.** An RTSTRUCT file is read from the held
  store: ROI Contour Sequence contour items are parsed into patient points
  and imported per item through `import_rtstruct_contour`
  (`crates/ocelli-seg/src/contour.rs:710`) with the item's shared z as
  `slice_z` and the displayed series' slice spacing, whose z-slab rule the
  importer already enforces. Display uses `present_contour`
  (`crates/ocelli-seg/src/contour.rs:82`) with the display frame's
  `PlaneFrame` (`crates/ocelli-seg/src/contour.rs:33-41`). The provider's
  plane contract is transcribed, not extended: `project`
  (`contour.rs:626-636`) ignores direction cosines and requires the point z
  to equal the frame origin z bit for bit, so contour display is available
  on an acquired axial frame whose row cosine is exactly `(1,0,0)` and
  column cosine exactly `(0,1,0)`, and is refused by name on any rotated or
  non-axial frame. An item whose z does not parse to the displayed frame's
  exact z is named in the reply as skipped, never snapped.
- **Surface display path.** `present_surface`
  (`crates/ocelli-seg/src/surface.rs:51`) is wired for meshes whose every
  vertex sits on the displayed frame's z, which is the provider's own
  contract (`surface.rs:79-81` projects every vertex through the same
  bits-equal z rule). No surface input exists in the tree:
  `SurfaceMesh` is hand-built in tests only
  (`crates/ocelli-seg/tests/surface.rs:39`), no mesher and no DICOM surface
  object parser exist. This story proves the surface display path with a
  planar mesh fixture served through the real route and names the capability
  reason everywhere a 3D mesh would be refused. Whether a user-facing
  surface input lands in this story is Open question 1.
- **Page controls.** One per-cell representation control in `page.html`
  (off, labelmap, labelmap outline, contour, surface), riding the existing
  one batched request per animation frame discipline
  (`page.html:1133-1136`, the batch the F-203 plan cites for plane
  requests) and painting through the existing `paintGrey` path
  (`page.html:7302`), which already handles the reply's channel count
  (`fillGreyImage`, `page.html:7238`). A cell without the control keeps
  today's behaviour bit for bit.
- **Files and registry.** `examples/folder-viewer/Cargo.toml` gains
  `ocelli-seg` (it is absent today, `Cargo.toml:15-27`). `ocelli-volume`
  arrives with F-203's change to the same file. The More matrix F-251 row
  (`more.html:171`) moves from not-yet to the actual state.

Explicit non-goals:

- Segmentation display in F-203's MPR cells. The contour and surface
  providers refuse any plane whose z is not every point's or vertex's z
  (`contour.rs:632-635`, `surface.rs:79-81`), so a sagittal or coronal plane
  shows nothing, and an axial resliced plane would show a ring only at its
  exact z. Rather than a partial answer that looks broken, MPR-cell
  segmentation is named unavailable in this story and held as Open
  question 2.
- The remote DICOMweb route. The F-202 render worker draws through the wasm
  CPU raster on every tier and never requests an adapter
  (`examples/folder-viewer/src/render-worker.js:7-11`), and `ocelli-wasm`
  exports no segmentation surface. Remote segmentation display is named
  unavailable, the same provider cut F-203 records as its Open question 1,
  consolidated for the operator.
- Segment editing, drawing tools, per-segment visibility toggles, segment
  statistics and writing DICOM. They are F-264's
  (`docs/sprints/BACKLOG.md:452`, which depends on this story).
- Segmentation Types FRACTIONAL and UNSIGNED, and the DICOM Surface
  Segmentation object as an input, unless Open question 1 says otherwise.
- The library GPU overlay paths (`show_labelmap`, `show_contour`,
  `show_surface`) are not modified. F-286's alpha-compositing follow-up
  (`docs/lld/render-graph.md:99`) is untouched.

Compatibility: existing S46 to S49 viewer workflows are unchanged. A
`/preview` request without the segmentation field produces today's reply
exactly. A series whose overlay request refuses keeps its plain image. The
per-frame tools, window presets, links, marks, conformance and F-203's MPR
controls are not modified. A posted SEG or RTSTRUCT that the ingest refuses
stays inspectable as today.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `/preview` with the segmentation field (`serve.rs:599`) | `align_labelmap` plus `present_labelmap` (`labelmap.rs:99`) in the new `segmentation.rs` | Display frame geometry from `FrameGeometry::derive` (`frame_geometry.rs:243`); SEG frame geometry from the SEG's own derive; nearest sample, never interpolated | Reply bytes carry the composited overlay; reply names matched and unmatched frame counts |
| `/preview`, representation `labelmap` outline | `present_labelmap` with `LabelStyle { fill: false, outline: true }` (`labelmap.rs:67-73`) | Outline replaces the fill on the 4-connected boundary at alpha 255 (`labelmap.rs:3-6`) | Outline pixels hold the segment colour, interior holds the base image |
| `/preview`, representation `contour` | `import_rtstruct_contour` (`contour.rs:710`) at ingest, `present_contour` (`contour.rs:82`) at display | PlaneFrame from the display frame's IPP and PixelSpacing; axial identity cosines required; stroke keeps the LUT alpha, does not fill | Ring pixels hold the segment colour on matching frames, skipped items named |
| `/preview`, representation `surface` | `present_surface` (`surface.rs:51`) | Every vertex on the display frame's z (`surface.rs:79-81`); pixel-centre coverage | Covered pixel centres hold the segment colour |
| Segment colours | `cie_lab_to_linear_srgb` (`icc.rs:482`) and `encode_srgb` (`icc.rs:461`) into `LabelColourLut` (`labelmap.rs:31-43`) | CIELab u16 decode is the landed shutter-colour rule | Displayed segment colours, pinned by a fixture |
| Composite into the reply | New `composite_overlay` in `segmentation.rs`, byte rule `display_index` (`colour.rs:554`) | Runs in Rust after `apply_mask_post_pass` (`preview.rs:1818`); never in JavaScript, never in the worker | Final RGB bytes; the page's `fillGreyImage` (`page.html:7238`) paints them unchanged |
| Page per-cell control (`page.html`) | The `/preview` request's segmentation field | One batched request per animation frame (`page.html:1133-1136`) | Representation switches redraw the cell; off restores the plain reply |
| More matrix and use.html | The actual reachable workflow and its named limits | Feature-availability contract (`docs/lld/feature-availability.md:37`) | Viewer state names what is usable and why the rest is not |
| Library GPU overlay (`show_labelmap` and twins, `graph.rs:4363,4425,4479`) | Unchanged, not reachable from the showcase | No showcase caller creates a `RenderGraph`; `ocelli-wasm` exports none of it | Unchanged behaviour and refusals |

Unchanged consumers affected by changed providers: `/preview` gains an
optional request field and an optional post-pass stage. Every other route
reads the same reply shape. The owner of units is the millimetre patient
space of `FrameGeometry`. The owner of rounding is `display_index` for the
composite byte and the floored nearest sample for the label index. The owner
of the representation selection is the per-cell page state. The owner of the
match decision (which SEG frame belongs to which displayed frame) is the
ingest's referenced-SOP-plus-geometry rule, and no other consumer may match
by address or index.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Series displayed, `/preview` without the segmentation field | Ordinary preview request | Today's reply, unchanged | n/a, the field is absent |
| Series displayed, segmentation field names a held SEG or RTSTRUCT id and a representation | Valid overlay request | Ingest runs once per id and is cached in the viewer state; the reply's bytes carry the composited overlay for this frame | Gone id refused 410 by name, image bytes unchanged; unmatched frame named, no overlay drawn |
| Overlay displayed | Frame change, window change, representation change | The next batched preview recomposites for the new frame or representation | A refused representation on this frame (contour on a rotated frame, surface off-plane) is named and the plain image is kept |
| Overlay displayed, SEG id or source series forgotten mid-flight | `/forget` id list or page token form (`serve.rs:2840`) | The cached ingest is dropped; a pending reply naming the gone id is discarded by the page's generation | The cell keeps its last fully drawn plain image, never a half state |
| Overlay displayed, source file changes while pending | F-245's changed-file rule | The stale reply is discarded by generation before paint | No old overlay leaks onto the new source |
| Repeated identical overlay request | Same id, same frame, same representation | Same declared semantics; the cached ingest is reused, the composite is recomputed | No duplicate ingest, no drift between replies |

Invariants that span consumers: the ingest result is keyed by the held file
id, and only the ingest matches SEG frames to source frames, by referenced
SOP instance UID plus the geometry cross-check. A representation refusal is
per frame and per representation, never per session, so switching frame or
representation re-evaluates it. The image bytes are the single painted
surface, so the overlay can never disagree with the readout, the marks or
the calibration: they all read the same reply's geometry, which is the
display frame's own.

For the pending-work route: the preview request already carries the page's
generation, and a reply that arrives after the cell changed source or frame
is discarded before paint (the F-203 plan describes the same discard for
plane replies). This story adds no second asynchronous surface beyond the
ingest cache, whose only cross-thread rule is single-flight per id, in the
viewer state F-203's volume cache already shares.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Held SEG or RTSTRUCT bytes | `insert_posted` (`held.rs:1582`, through `file_route`, `serve.rs:2587`) | The held file id and owning page token | The id is returned to the page | `/forget` in either form releases it; a gone id answers 410 by name |
| Ingest result (frame grids, geometry, segment LUT, referenced SOP sets) | `segmentation.rs` ingest, single-flight per id in the viewer state | The held file id, revalidated against `/forget` and against the id's continued existence before use | First read of the ingest result by a display request | A repeated request reuses it; a dropped id rebuilds or refuses by name |
| Composited reply bytes | The preview post-pass in the same request thread | The reply's own generation and frame | The reply is written to the socket | A refusal before write leaves the connection's prior behaviour unchanged; the page paints only complete replies |
| The cell's painted image | The page's paint path (`paintGrey`, `page.html:7302`) | The cell's generation and source | `putImageData` | A stale or refused reply is never painted; the last good image stays |

Side effects before the commit point: the ingest parses held bytes and
allocates its result inside the viewer state, both server-side and outside
any render loop. The composite allocates one overlay buffer per preview
request, pre-sized to the frame's pixel count, not in a browser render loop
(the page's paint path allocates nothing new, reusing `canvasBuffers`,
`page.html:7318-7326`). No browser or device setter is touched. An identical
repeated request recomputes the composite from the cached ingest and returns
byte-identical bytes. Failure after staging and before publication is a
route-level refusal that keeps the plain image drawn, and the tests inject a
failure between ingest and reply, then retry. A refused representation never
replaces the last usable mode: the cell keeps its previous overlay or its
plain image, and the refusal is named.

For cached output validity: the ingest result is valid while the held id
exists and its bytes are unchanged. The composite is valid per request from
the display frame's geometry and window. Validation before a cached-ingest
return is the id's presence in the held store. A refused request does not
evict the cached ingest of a still-held id, so a valid retry after an
incompatible request (for example contour on a rotated frame, then a frame
where it is legal) works before and after settlement.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | A DICOM SEG posted beside its source series; enabling labelmap fill on a displayed source frame draws the segment colours at the hand-computed display pixels of fixtures L1 and L2 | Route test over real DICOM bytes plus browser case `segmentation.mjs` in the canonical viewer | A text or statistics panel, a separate demo page, or a control disconnected from the providers counted as display | implementation route test, integrated browser |
| AC2 | A SEG frame on a different grid is aligned through patient space with the SEG frame's own geometry, and the display pixels where an index copy disagrees (L2: display `(1,1)` shows segment 1's colour, `(0,2)` and `(1,2)` are painted, an index copy shows segment 2 or background there) hold the patient-space values | Fixture L2, hand-computed, citing PS3.3 C.7.6.2 and C.8.20.2 | The defect class itself: the label grid copied in index order onto the display grid, painting the structure a row or a slice off | implementation fixture |
| AC3 | A SEG frame whose referenced source SOP instance UID names frame f but whose own IPP z names another slice is refused by name, draws nothing, and the plain frame stays | Fixture L3, route test | Matching by referenced SOP UID alone and painting the structure a slice off | implementation route test |
| AC4 | Labelmap outline draws the 4-connected boundary at alpha 255 without fill on the L1 fixture: boundary pixels hold the colour, the interior holds the base image | Fixture L1 outline variant, citing `labelmap.rs:3-6` | Fill drawn under the name of outline, or the edge-projection blend label applied to a fill result | implementation fixture |
| AC5 | A contour ring at the display frame's z draws at its projected pixels (fixture C: ring pixels `(0,0)`, `(2,0)`, `(2,2)`, `(0,2)` hold the colour, centre `(1,1)` stays base) | Fixture C, hand-computed, citing PS3.3 C.8.8.6 Closed Planar and `contour.rs:82-156` | A filled polygon, or an index-space polygon read from the RTSTRUCT's numbers without the patient projection | implementation fixture |
| AC6 | A contour item at z 10.0 on a frame at z 0.0 is named skipped and not drawn; a rotated display frame refuses the contour representation by name | Fixture C refusal rows, route test | `project`'s z rule or cosines dropped silently, drawing a shifted or sheared ring | implementation route test |
| AC7 | A planar surface mesh on the display frame's z paints its covered pixel centres (fixture S: display `(0,0)` holds the colour, `(2,2)` stays base); a mesh with one vertex at z 0.4 refuses `OutOfPlane` by name and draws nothing | Fixture S, hand-computed, citing `surface.rs:51-120` | Vertices rounded or snapped onto the plane, or a 3D mesh drawn as if planar | implementation fixture |
| AC8 | Segment colours come from Recommended Display CIELab Value (0062,000D) through `cie_lab_to_linear_srgb` and `encode_srgb`: the white triplet `[65535, 32768, 32768]` displays as bytes 255, 255, 255 | Fixture K, hand-computed through the landed decode (`icc.rs:471-482`) | A naive `L/65535 * 255` scale without the CIELab decode or the sRGB encode | implementation fixture |
| AC9 | The composite runs after the presentation mask post-pass, in Rust, with the `display_index` byte rule: base windowed byte 100 under overlay `(255, 0, 0)` alpha 128 becomes `(178, 50, 50)`; `hide_presentation_mask` hides the mask only, never the overlay | Fixture P, hand-computed, citing `preview.rs:1818` and `colour.rs:554` | Compositing before the mask, a replace-with-alpha write that holes the image, or the composite done in JavaScript | implementation fixture and route test |
| AC10 | BINARY segmentation pixel data is unpacked MSB-first: fixture B's bit pattern maps to the hand-computed segment numbers per PS3.5 Section 8.2; FRACTIONAL and UNSIGNED refuse by name | Fixture B, route test | LSB-first packing, or an invented acceptance of an unimplemented type | implementation fixture |
| AC11 | Frames with no matching SEG frame draw without overlay and the reply names the matched and unmatched counts; switching frame, representation and source during pending work discards stale replies by generation | Negative and lifecycle browser rows in `segmentation.mjs` and the route twin | An overlay from another frame drawn anyway, or a partial commit on the cell | integrated browser and route test |
| AC12 | Release and retry: `/forget` of the SEG id or the source series in either form drops the ingest and any pending reply, the cell keeps its last fully drawn image, and a valid retry after a refused representation works before and after settlement | Lifecycle browser case `segmentation.mjs` with the route twin | A stale actor, a cached ingest answering for a forgotten id, or a refusal that replaces the last usable mode | integrated browser |
| AC13 | Existing S46 to S49 workflows stay reachable: every permanent suite passes on the final stacked source, and a `/preview` request without the segmentation field returns today's reply | Existing permanent suites and the route test's no-field assertion | The optional field changing the default reply, or a control breaking another source or viewport kind | integration |
| AC14 | Tiers: the showcase answer is identical on tier A, B and C, because the overlay is produced server-side in Rust by the CPU presenters on every tier, and the reply names each representation's real capability reason (contour axial identity frames only, surface planar meshes only, remote route unavailable) | Tier observation through the existing tier mechanism and the forced-refusal controls in `segmentation.mjs`; the More row names the reasons | A tier-dependent different answer, a counterfeit CPU fallback, or an unavailability reported without its reason | external where a second physical tier is required, otherwise integrated |
| AC15 | The More matrix F-251 row (`more.html:171`) and use.html name the usable workflow, its limits and the evidence, and the row no longer says "No segmentation display workflow" | More matrix check in the standing workflow test pattern | Library-only status passed off as viewer availability | integration |

## Approach

The smallest implementation in terms of the transcribed source:

1. Write fixtures L1, L2, L3, C, S, K, P and B first against the existing
   `ocelli-seg`, `ocelli-pixel` and `ocelli-dicom` APIs. If any hand-computed
   row fails, the defect is in the plan or a crate, and the plan stops for
   review before any viewer code. No tolerance changes and no new numeric
   rule is introduced.
2. Implement the ingest and `align_labelmap` in the new
   `examples/folder-viewer/src/segmentation.rs`, adding `ocelli-seg` to
   `examples/folder-viewer/Cargo.toml`, each piece with its fixture.
3. Add the preview post-pass stage and `composite_overlay`, the request
   field parsing in `preview_route` (`serve.rs:1132`), the ingest cache with
   single-flight and `/forget` revalidation in the viewer state, and the
   named refusals, reusing the held-store and generation patterns F-203
   establishes.
4. Add the per-cell representation control and the request wiring in
   `page.html`.
5. Add the browser case `segmentation.mjs` with its negative, lifecycle,
   refusal-reason and remote-refusal sections.
6. Update `more.html`, `use.html`, `docs/lld/feature-availability.md`,
   `docs/lld/viewport.md` and, if the composite budget deserves a line,
   `docs/lld/cache.md`.

Rejected alternatives:

- Drawing the overlay in the page from separate RGBA bytes. This puts
  compositing arithmetic in JavaScript, which the pixel arithmetic rule
  forbids, or needs a second canvas whose transform must be kept in step
  with the view per frame, a second async surface and a second source of
  geometry drift.
- Extending `ocelli-wasm` with a segmentation surface so the F-202 worker
  could composite. A boundary change against the wasm size budget for a
  route the server already owns, rejected for the same reasons F-203
  rejected browser-side volume assembly.
- Reusing the library GPU overlay (`show_labelmap` and twins). It needs a
  `GpuContext` the showcase page never creates, refuses tier C, and the
  showcase would then have two answers, one per tier family, against the
  one-answer rule this story's tier rows declare.
- Serving the overlay as a standalone route whose reply the page blends.
  Same JavaScript-arithmetic refusal as the first alternative.
- A separate demo page. Refused by the operator's one-viewer ruling.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:439`: F-203, F-202,
F-245, F-064, F-065, F-066. Status at planning: F-202 and F-245 are
in-progress in S49 (`BACKLOG.md:429,433`), F-203 is pending in S49
(`BACKLOG.md:430`), F-064, F-065 and F-066 are done
(`BACKLOG.md:227-229`). Same-sprint dependencies must be done before the
consumer starts, as `/start-feature` requires. The F-203 dependency is also
a source dependency: this story's display integrates with the preview
post-pass and viewer-state patterns F-203 lands, and its route test twin
follows the file layout F-203's route tests establish. This story must not
start until F-203's `serve.rs`, `preview.rs` and `held.rs` changes have
landed, or the write-set overlap below becomes a conflict.

Source-level dependencies: the preview decode and post-pass machinery in
`examples/folder-viewer/src/preview.rs`, the held store and viewer state in
`examples/folder-viewer/src/held.rs`, the Part 10 parser and geometry
projection in `crates/ocelli-dicom` (`parse.rs:309`,
`frame_geometry.rs:243,333`), the CIELab decode and sRGB encode in
`crates/ocelli-pixel` (`icc.rs:461,482`), and the presenters and
representation enum in `crates/ocelli-seg` (`labelmap.rs:99`,
`contour.rs:82,710`, `surface.rs:51`, `lib.rs:63-71`).

Files that cannot have concurrent writers: the new
`examples/folder-viewer/src/segmentation.rs`, `serve.rs` (route field
parsing and reply), `preview.rs` (the post-pass stage),
`held.rs` (the ingest cache beside the other caches in the viewer state),
`examples/folder-viewer/src/lib.rs` (the module declaration),
`examples/folder-viewer/src/page.html` (the control and request wiring),
`more.html`, `use.html`, `examples/folder-viewer/Cargo.toml`,
`docs/lld/feature-availability.md`, `docs/lld/viewport.md`, the new route
test file and the new browser case. F-202, F-245, F-203 and F-251 all touch
`page.html`, `serve.rs` and `preview.rs` in this sprint, so the
implementation order and the shared-page rule of the sprint plan apply: this
story's consumer work follows F-203's landed route changes. No ledger,
shader or GPU resource is written by this story. The overlay is CPU pixel
arithmetic in Rust and touches no WGSL. No browser or GPU exclusive slot is
needed beyond the ordinary one-slot browser test discipline, because the
showcase path is CPU on every tier.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check
ocelli-folder-viewer`, `bin/ocelli.sh test ocelli-folder-viewer` for the
route twins, and `bin/ocelli.sh clippy -p ocelli-folder-viewer` before
recording. Read every exit code from the command itself.

Final required profile: the feature profile for the folder viewer on the
final staged integration tree, with the exact source revision, selected
tests, direct exit codes and observations recorded. A final plan, metadata,
status or provider change invalidates prior evidence. The existing viewer
observations that this story's path touches (`viewer.open`,
`viewer.first_image`, `viewer.window_step`, `viewer.scroll_rate`,
`viewer.resident_memory`) keep their recorded values only while their paths
are unchanged. The composite adds one overlay buffer per overlay request,
so the resident-memory subject's next measurement is the evidence for that
growth, not this plan's estimate.

Evidence reuse: the presentation-mask post-pass behaviour
(`apply_mask_post_pass`, `preview.rs:1818`) and the byte rule
(`display_index`, `colour.rs:554`) are landed, tested providers, cited and
reused, not re-derived. The tier observation is the same CPU answer on every
tier, so no new GPU measurement is needed for this story's own answer. A
second physical tier is only needed for AC14's identical-answer observation
if the operator wants it observed rather than declared, and a busy machine
does not pass that row. No new benchmark subject is proposed: the composite
is inside the existing preview request, and the existing viewer subjects
measure that request. If the end-of-sprint batch shows a slowdown against
the recorded values, that is the operator's no-slowdown ruling biting, and
the composite must be measured with the existing instrument before any
optimisation, per section 26's rule.

A missing observation does not become a passed row. The remote-route
refusal, the MPR-cell refusal and the surface capability reason are declared
unavailables with named reasons, observed by the forced-refusal controls in
`segmentation.mjs`, and are not partial implementations.

## Boundary and tier

- wasm-bindgen: not touched. The local route needs no new export, and the
  remote route is out of scope.
- Pixels across the boundary: no. The server returns final composited RGB
  bytes, the page paints them with the existing `paintGrey` path.
- Render-loop allocation: none on the page side, which reuses
  `canvasBuffers` (`page.html:7318-7326`). Server-side, the composite
  allocates one overlay buffer per overlay request, pre-sized to the frame's
  pixel count before the presenters run, and the ingest allocates once per
  held id. Neither is a browser render-loop call. Requests ride the existing
  one batched request per animation frame discipline (`page.html:1133-1136`).
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): available, the same CPU presenter answer as the other
  tiers, because the overlay is produced server-side in Rust with no GPU
  and no wasm surface involved. The library GPU overlay path
  (`show_labelmap` and twins) is not reachable from the showcase and is not
  modified. Remote segmentation display refused by name (provider cut,
  F-203's consolidated Open question 1).
- Tier B (WebGL2): available, the same answer, for the same reason. Remote
  refused by name.
- Tier C (CPU): available, the same answer, for the same reason. The CPU
  presenters are the tier C capability the feature-availability contract
  names (`docs/lld/feature-availability.md:37`: "Tier C is those presenters
  and the enum"). The library `show_labelmap` tier C refusal
  (`graph.rs:4371-4373`) is unaffected and stays.

The unavailability rows that are not tier rows, and must not be reported as
tier unavailability: contour display on a rotated or non-axial acquired
frame (the provider's plane contract, `contour.rs:626-636`), contour and
surface display in MPR cells (Open question 2), surface display for meshes
off the display plane (`surface.rs:79-81`), the remote route, and
Segmentation Types FRACTIONAL and UNSIGNED. Each is named with its own
reason in the reply and in the More row, never as "tier unavailable".

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Display frame D for every alignment row: 4 columns, 3 rows, IOP `1\0\0\0\1\0`, IPP `(0,0,0)`, PixelSpacing `0.8\1.6` (adjacent row spacing 0.8, adjacent column spacing 1.6, PS3.3 C.7.6.2), so display pixel `(c, r)`'s centre sits at `(1.6c, 0.8r, 0)`. Geometry is derived through `FrameGeometry::derive` (`frame_geometry.rs:243`), never re-derived here | `examples/folder-viewer/tests/`, new file |
| fixture | L1, offset grid with swapped spacings. SEG frame: 3 columns, 2 rows, IOP identity, IPP `(0.8, 0.4, 0)`, PixelSpacing `1.6\0.8`, segment values `(0,0)=1, (1,0)=1, (2,0)=2, (0,1)=2, (1,1)=1, (2,1)=0`. Patient-space mapping of display `(c,r)` into the SEG grid: `i = (1.6c - 0.8)/0.8`, `j = (0.8r - 0.4)/1.6`. Expected painted display pixels: `(1,1)` and `(1,2)` hold segment 1's colour, every other display pixel holds the base image. An index copy would paint `(0,0)`, `(2,0)` and `(0,1)`, which patient-space leaves base. A builder that assumed the display's spacing would paint `(2,1)` with segment 2, where the correct answer is base. Cites PS3.3 C.7.6.2 and C.8.20.2 | same file |
| fixture | L2, coarse grid, catches index-order sampling. SEG frame: 2 columns, 2 rows, IPP `(0,0,0)`, PixelSpacing `4.0\1.6`, values `(0,0)=1, (1,0)=1, (0,1)=1, (1,1)=2`. Mapping: `i = c`, `j = 0.2r`, so every display pixel samples SEG row 0. Expected: all six display pixels painted segment 1's colour. An index copy paints `(1,1)` with segment 2's colour and leaves `(0,2)`, `(1,2)` base. Cites PS3.3 C.7.6.2 and C.8.20.2 | same file |
| fixture | L3, slice-off guard. SEG frame identical to L1 but with IPP `(0.8, 0.4, 10.0)` while referencing the displayed frame's SOP instance UID. The ingest's geometry cross-check refuses the frame by name, nothing is drawn, and the plain image stays. Cites PS3.3 C.7.6.2.1.1 (the frame's own IPP is its position) and the referenced-SOP rule of `seg_roundtrip.rs:12` | same file |
| fixture | C, contour. Closed Planar ring, segment 1, points `(0,0,0)`, `(3.2,0,0)`, `(3.2,1.6,0)`, `(0,1.6,0)` on frame D. `PlaneFrame { origin (0,0,0), spacing_x_mm 1.6, spacing_y_mm 0.8 }` through `project` (`contour.rs:626-636`) gives plane pixels `(0,0)`, `(2,0)`, `(2,2)`, `(0,2)`. Expected: those four ring pixels hold the segment colour, centre `(1,1)` holds the base image (the stroke does not fill, `docs/lld/feature-availability.md:37`). Refusal rows: a second ring at z 10.0 is named skipped on frame D; a display frame with IOP `0\1\0\1\0\0` refuses the contour representation by name. Cites PS3.3 C.8.8.6 | same file |
| fixture | S, surface. Mesh vertices `(0,0,0)`, `(3.2,0,0)`, `(0,1.6,0)`, triangle `[0,1,2]`, segment 1, on frame D. Projected plane triangle `(0,0)`, `(2,0)`, `(0,2)`; pixel centre `(0.5, 0.5)` is strictly inside, so display `(0,0)` holds the colour, and display `(2,2)`'s centre `(2.5, 2.5)` is outside and stays base. Pixel `(1,1)`'s centre lies exactly on the hypotenuse and is not asserted. A mesh with one vertex at z 0.4 refuses `OutOfPlane` before anything is drawn (`surface.rs:79-81` projects every vertex). Cites PS3.3 C.7.6.2 and `surface.rs:51-120` | same file |
| fixture | K, segment colour. Recommended Display CIELab Value `[65535, 32768, 32768]` decodes through `cie_lab_to_linear_srgb` (`icc.rs:482`, whose own citation is PS3.3 C.10.7.1.1) to linear sRGB `(1, 1, 1)` and `encode_srgb` (`icc.rs:461`) to bytes `255, 255, 255`; `[0, 32768, 32768]` gives bytes `0, 0, 0`. Cites PS3.3 C.8.20's segment attribute (0062,000D) | same file |
| fixture | P, composite arithmetic. Base windowed byte 100 under overlay `(255, 0, 0)` alpha 128: red `(255*128 + 100*127)/255` = 177.80392, byte 178; green and blue `(0*128 + 100*127)/255` = 49.80392, byte 50, so `(178, 50, 50)`, through `display_index` (`colour.rs:554`, exact tie to the even byte, no tie value in this fixture). Colour base `(10, 200, 30)` under the same overlay gives `(178, 100, 15)`: green `(0*128 + 200*127)/255` = 99.60784 and blue `(0*128 + 30*127)/255` = 14.94117. Cites `preview.rs:1818` for the mask-first order | same file |
| fixture | B, BINARY unpack. Segmentation Type BINARY, 8 columns, 2 rows, Referenced Segment Number 2, pixel bytes `0b10110001` (177) and `0b00100000` (32). MSB-first per PS3.5 Section 8.2: row 0 is segments `2,0,2,2,0,0,0,2` and row 1 is `0,0,2,0,0,0,0,0`. LSB-first packing would read row 0 as `2,0,0,0,2,2,0,2` and fails at pixels 2, 3, 4, 5. Cites PS3.5 Section 8.2 and PS3.3 C.8.20.2 | same file |
| route | `/preview` with the segmentation field over posted DICOM bytes: the SEG ingest once per id with one construction counted for two concurrent first requests, the FRACTIONAL and UNSIGNED refusals by name, the gone-id 410, the unmatched-frame naming, the contour skipped-item naming, the rotated-frame refusal, `hide_presentation_mask` hiding the mask only, the no-field reply byte-identical to today's, and the ingest cache invalidated by both `/forget` forms | `examples/folder-viewer/tests/`, new file beside the existing route tests (`preview.rs`, `measure.rs`) |
| browser | AC1, AC11, AC12, AC14 and AC15: the canonical viewer workflow over the fixture values, the lifecycle and refusal-reason rows, and the remote and MPR-cell unavailable observations | `examples/folder-viewer/tests/browser/segmentation.mjs`, new, beside `overlays.mjs` |
| regression | Existing viewer suites: every permanent browser and route suite on the final stacked source | existing permanent suites |

## Parity surface covered

The Appendix B "Segmentation representations" row, `docs/hld/B-parity-surface.md:29`
("Segmentation representations | 3 | Labelmap, contour, surface"): this
story establishes that all three representations display in the showcase
viewer on the local route, aligned through patient space, with hand-computed
fixtures and no external cornerstone pixel comparison. The reference pin is
cornerstone3D 5.8.2, whose `SegmentationRepresentations` enum names the same
three (`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/enums/SegmentationRepresentations.js:3-5`)
and whose labelmap display resolves the labelmap's own image references
rather than the viewport's grid
(`labelmapImageIdMapping.d.ts:2-5`), which is the same rule this plan
transcribes through patient space.

Not established by this story: the "Tool classes" segmentation tools row
(`B-parity-surface.md:25`, the 12 segmentation tools), which is F-264's
editing surface. The "Adapters" row (`:31`) is covered only by the SEG ingest and
RTSTRUCT contour import this story needs for display, so SR TID 1500 and
parametric map stay outside. The labelmap edge-projection blend mode of the
"Blend modes" row (`:26`) is F-067's library GPU blend and has no
showcase control in this story beyond the plain outline style. The
library GPU overlay path itself, which stays unchanged. F-286's
alpha-compositing gap (`docs/lld/render-graph.md:99`) is a library gap and
is not measured here, because the showcase composites in Rust with its own
fixture.

## Deviations

none. The CPU presenter path is the tier C answer D-07 declares through the
landed feature-availability contract (`docs/lld/feature-availability.md:37`),
not a new deviation. The remote-route cut and the MPR-cell cut are scope
decisions held under Open questions, not deviation rows.

## LLD impact

`docs/lld/feature-availability.md` gains the F-251 feature declaration with
its three tier states and the non-tier capability reasons (contour axial
identity frames, surface planar meshes, remote route, MPR cells, Segmentation
Types). `docs/lld/viewport.md` gains the showcase consumer paragraph under
its segmentation section. `docs/lld/render-graph.md` is unchanged, because
the library overlay is not modified. `docs/lld/cache.md` gains one line for
the ingest cache beside the viewer budgets it records, if the implementer's
budget review decides the cache needs a declared budget. `docs/lld/benchmarks.md`
is unchanged, because no new subject is registered.

## User-facing documentation impact

`examples/folder-viewer/src/more.html`: the F-251 row at line 171 moves from
"Not yet. No segmentation display workflow" to the actual state, naming the
usable workflow, the per-representation capability reasons, the remote and
MPR-cell unavailability and the Segmentation Type limits. The nav list
(more.html:228-244) has no segmentation entry today, so one is added with
its mark. `examples/folder-viewer/src/use.html`: the tier C paragraph at
line 957 says the segmentation overlays return unavailable on tier C, which
is true of the library GPU overlays and must be reworded to name both facts,
the library refusal and the showcase CPU presenter path, so the page does
not contradict the More row. `README.md` only if its feature list names
segmentation, which is checked at implementation.

## Open questions

1. **Surface input.** `present_surface` draws only meshes whose every vertex
   sits on the displayed frame's z (`surface.rs:79-81`), no mesher and no
   DICOM surface object parser exist in the tree, and a 3D mesh cannot
   display through the landed provider. Options, owner operator at design
   review, affects AC7, AC14 and the More row:
   - Prove the surface display path with a planar mesh fixture through the
     real route this story, and name the capability reason wherever a real
     3D mesh would refuse. No user-facing surface input yet. (This draft's
     recommendation, smallest and honest.)
   - Add a DICOM Surface Segmentation object ingest to this story. Real
     input, but the landed presenter still refuses a 3D mesh, so the ingest
     would display almost nothing and the capability reason stays.
   - Add a labelmap-to-mesh mesher as a new provider. A large new numerical
     surface outside both this story and the library's declared scope, and
     its output still refuses `present_surface` unless it is planar.
   Consequence of deferral: the surface rows keep the fixture-proven path
   and the named reason, which is the first option's behaviour.
2. **MPR-cell segmentation display.** Cut to unavailable in this story
   because the contour and surface providers refuse planes that are not
   every point's z (`contour.rs:632-635`, `surface.rs:79-81`) and a
   labelmap overlay on a resliced plane would need its own post-pass stage
   in F-203's route. Options: keep the cut, or schedule a labelmap-only MPR
   extension as a follow-up row. Owner operator, consolidated with F-203's
   remote-route question. Affects AC14 and the More row.
3. **A posted DICOM SEG in today's held store.** `inspect_post`
   (`preview.rs:3703`) accepts any parseable Part 10 file, and PS3.3 C.8.20.2
   requires a SEG's Photometric Interpretation to be MONOCHROME2, so a posted
   SEG may be admitted as a plain monochrome series whose grey values are
   segment numbers. The implementation round must check what today's inspect
   and series-open flow does with a SEG, and this story must name the
   behaviour, including refusing to draw segment numbers as a grey image if
   that is reachable. Owner implementer design round, affects AC1 and the
   More row. Consequence of deferral: a SEG could display as a wrong grey
   image beside its correct overlay, which is exactly the sprint's defect
   class.
4. **Segmentation Types beyond BINARY.** FRACTIONAL and UNSIGNED are refused
   by name in this draft. Whether UNSIGNED 8-bit joins the story is an
   implementer design-round decision measured against the 5w estimate.
   Affects AC10 and the More row.
5. **Ingest cache budget.** The ingest result holds frame grids, geometry
   and the segment table per held segmentation id. Whether it needs a
   declared byte budget beside the held LRU's is an implementer design-round
   decision, following the F-203 volume-budget ruling's shape (a named
   constant beside the route, pinned by a test, over-budget refuses by
   name). Affects AC12 and `docs/lld/cache.md`.
