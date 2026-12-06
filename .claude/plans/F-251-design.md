# F-251, Labelmap, contour and surface segmentation displays in the showcase

**Status**: approved
**Epic ref**: E38.46
**Sprint**: S50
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
  the first pixel occupies bit 0. Frames form one continuous bit stream
  with even-length padding applied to the complete value field.
  [DICOM PS3.5 §8.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.html)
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

`docs/hld/19-render-graph.md`, §22:

> **Pipelines compile at init**, keyed by (pass kind, blend mode, tier). Never compile a shader mid-frame.
>
> **One queue.submit() per frame** across all viewports, from the render worker's requestAnimationFrame.

`docs/hld/14-the-boundary-in-code.md`, §17.1 and §17.3:

```text
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
```

```rust
// ocelli-wasm/src/ring.rs -- single producer (Rust), single consumer (JS)
#[repr(C)]
pub struct RingHeader {
    pub head: u32, // producer writes
    pub tail: u32, // consumer writes
    pub cap: u32, // power of two
    pub dropped: u32, // overflow count; nonzero means JS is not draining
}
#[repr(C)]
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

## What the specification does not cover

The operator authorized acquired stack overlays, geometry-correct MPR
overlays and a real user-facing 3D DICOM surface view in S50. The viewer
selects an overlay object and keeps the source and rendering lifetimes
explicit. A compatible Volume 3D cell can enter **Surface** mode and use
F-255's camera and surface. This is an actual depth-tested mesh view.
Compositing mesh depth with a semitransparent volume ray is a separate
behavior and outside the approved surface view. F-264 owns editing.

Surface Segmentation Storage is SOP Class UID
`1.2.840.10008.5.1.4.1.1.66.5`. PS3.3 A.57 requires Surface Segmentation
and Surface Mesh modules. C.8.23.1 maps a Segment Sequence item's
Referenced Surface Numbers to the Surface Sequence items they name.
C.27.1 keeps one point-set and one primitives item per surface with the
surface's own CIELab and opacity recommendation. C.27.2 orders the
coordinates x, y, z in the stated Frame of Reference and starts point
indices at one. C.27.4 defines current 32-bit index lists and separate
primitive types. The first delivered solid surface path admits TRIANGLE
lists, triangle strips and triangle fans. Other primitive types, retired
16-bit index encoding and unavailable target formats report a named
refusal.
[PS3.3 A.57](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.57.html)
[PS3.3 C.8.23](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.23.html)
[PS3.3 C.27](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.27.html)
[PS3.3 C.27.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.27.2.html)
[PS3.3 C.27.4](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.27.4.html)
[PS3.6 Annex A](https://dicom.nema.org/medical/dicom/current/output/chtml/part06/chapter_A.html)

## Problem and reproducer

At S50 base `07c01219`, upload a synthetic local CT series with native
BINARY SEG, RTSTRUCT or Surface Segmentation Storage files. The ordinary
file route inspects and holds Part 10 data. No overlay picker, MPR
interaction or actual 3D mesh view is present. The landed label presenter
accepts an already registered `LabelGrid`. The contour and surface
presenters project only onto a world XY plane. Neither reads a DICOM
segmentation object. `RenderGraph::show_surface` is a planar RGBA upload
and draw, so it cannot fulfill 3D display. F-203's real MPR surfaces are
worker-owned. F-255 supplies a real camera there.

## Scope, API and compatibility

### Input ownership and classification

Classify the admitted SOP classes by UID in the native inspect path
(`InspectParts::new`) and the viewer's source picker. Keep these objects
inspectable and distinct from image stacks. Native and worker image
admission refuse their direct use as scalar anatomy. Keep Label Map
Segmentation Storage (`1.2.840.10008.5.1.4.1.1.66.7`) classified and
refuse its `LABELMAP` type by name in this slice. FRACTIONAL segmentation
has a separate refusal. Native uncompressed BINARY SEG, RTSTRUCT and
Surface Segmentation use one shared Rust Part 10 ingestion module in
`ocelli-dicom` producing typed evidence. `ocelli-seg` adapts the
evidence to its existing draw inputs and owns display projection. Reuse
`parse_part10`, `FrameGeometry::derive` and the existing DICOM
metadata authority. The shared ingest preserves exact original CIELab
words for F-264 export. The viewing layer converts through
`cie_lab_to_linear_srgb` and `encode_srgb` once. Do not synthesize
missing recommended colour. A valid RTSTRUCT RGB attribute is supported
through its DICOM-specified colour path and keeps existing sRGB semantics.

The local file source supplies encoded object bytes to the native held
acquired route or the same worker's bulk stage when an MPR or 3D cell uses
them. An admitted DICOMweb object is staged through the existing bounded
Part 10/multipart path when that source exposes the selected SOP object.
The page transfers the encoded object once per worker overlay residency.
No new unbounded fetch path is introduced. Key the worker and native
ingest by held identity and owner generation. Charge nested element
shape, original bytes, normalized grids, geometry, mesh buffers and
working storage with checked arithmetic. Use a named 64 MiB overlay
residency cap alongside the current volume budget, and price the
temporary replacement alongside the live overlay. Use one lease per
consumer. A refused replacement or incompatible generation leaves the
prior lease in place. Invalidate and release on forget, source change,
mode exit and recovery.

### Acquired stack and MPR overlays

- SEG frames identify the segment through per-frame functional groups
  and source through Derivation Image Sequence. Match SOP Instance UID
  and the one-based Referenced Frame Number when supplied. Confirm Frame
  of Reference and patient plane independently using projected distance
  on the source normal rather than patient z. Reuse the existing DICOM
  geometry tolerance for face-on checks. Native BINARY pixels are a single
  continuous bit sequence, first pixel in bit zero, with padding on the
  full Value Field. Reject incoherent shape/count or extra non-pad bytes
  before allocation. Start with native BINARY, rejecting encodings the
  bounded mask reader does not implement. A sparse omitted segment
  plane yields no overlay. Explicit conflicts between source reference
  and geometry refuse the candidate. Where overlapping foreground labels
  would exceed the one-label output model, refuse the affected overlay
  instead of selecting a winner.
- For a registered SEG frame, use the inverse of its own patient affine
  to sample the nearest pixel centre. On each axis the physical cell
  extent is `[-0.5, dim-0.5)` in index units. Use
  `floor(index + 0.5)` after the finite and in-extent check. For MPR use
  `ObliquePlane::pixel_world` of the committed F-203 grid, locate the
  nearest base source plane in the source volume's actual projected-IPP
  order, then use that plane's aligned label mask. Apply 4-connected
  outline after sampling the requested display grid. A mask is
  categorical. A coordinate outside the registered volume or absent
  display sample yields no overlay. User-visible controls expose fill
  and outline on acquired stacks and on acquired, axial, sagittal,
  coronal and oblique MPR. No label sampling spans slab reductions
  and the fractional MPR variant retains a named unavailability until
  its own registration policy is composed.
- RTSTRUCT reads ROI identity and the ROI's referenced Frame of Reference,
  plus Contour Geometric Type and patient-space points. Match the current
  frame before any drawing. For coincident geometry project the
  representation into the held plane's row/column/normal basis and reuse
  the existing stroke renderer. For transverse CLOSED_PLANAR cuts reuse
  `intersect_contour` in the plane basis with zero as the signed-plane
  coordinate. Adapt the renderer to accept its checked plane-local
  coordinates without claiming they are new world points. Draw genuine
  point intersections and admitted single connected contours. Distinct
  rings stay distinct. Named refusal for disjoint or outside-ring
  chords that the landed contour provider refuses, self-invalid rings
  and unsupported contour types. Open planar contours can draw when
  coincident. Multiple frames remain separate and no synthetic bridges
  or interpolation between source contours appear.
- Surface triangle intersections on MPR are surface outlines. Use signed
  patient distance to the held plane, then for crossed edge endpoints
  use `t=d0/(d0-d1)` and `p0+t*(p1-p0)`. Emit nonzero-length line
  segments. Emit single in-plane mesh edges once. For fully coplanar faces
  collect the boundary and omit shared internal triangulation edges.
  Keep the existing geometric tolerance and named refusal on invalid
  coordinates. A tangent point alone paints no line. Multiple triangles
  sharing an edge must not accumulate alpha. Reuse the contour stroke
  raster on a union of mask coverage for one surface. Project, clip
  and raster in the actual rendered row/column directions.
- Native acquired stack uses its existing `/preview` compositing stage
  in `examples/folder-viewer/src/segmentation.rs`, after the presentation
  mask. Keep the query absent case byte-identical. The shared worker
  MPR route generates one RGBA overlay mask from the same core
  projection. Bind the overlay to the matching MPR row. A/B perform
  straight-alpha over the already windowed base in the same encoder and
  one submit. C composites into the worker's owned raster after windowing
  using the existing byte conversion. The base and overlay publish
  together for one generation and plane stamp. Reuse the same camera,
  extent, fit and geometry for both. Keep the no-overlay fast path.
  This is the MPR cell's own overlay compositing path. The unrelated
  legacy library `SegOverlay` GPU API remains intact.

### Surface view

- Surface Segmentation parsing checks Number of Surfaces, Surface
  Number uniqueness, segment references and per-item point count, exact
  OF coordinate lanes, primitive item shape, 32-bit OL list length and
  index range. Apply transfer-syntax byte order at the typed element.
  Reject point index zero and convert the one-based point numbers exactly
  once to the existing zero-based `SurfaceMesh` model. Refuse unresolved
  or ambiguous segment mappings, incomplete objects, empty drawable
  geometry or nonfinite coordinates. Expand strip triangles with
  alternating winding and fans about their first vertex, without
  changing point identities. Consume only declared geometry. No labelmap
  mesher or conversion from RTSTRUCT to 3D is introduced.
- The viewer explicitly chooses a finite solid-surface representation
  from matched-frame objects. Carry the recommended display CIELab and
  parse recommended opacity and type for accurate disclosure. The
  first 3D renderer displays an opaque selected surface on its own
  background and identifies the opaque mode. DICOM presentation values
  are recommendations. Depth-test triangles in the F-255 physical
  camera, with the same orbit, pan, zoom and reset controls, support the
  admitted face orientation without using patient z as the camera's
  depth, and preserve other cells. Cut the input mesh on MPR using exactly
  the triangle ranges selected for 3D. A 3D surface bound or reconfigured
  for A/B uses existing volume-worker cell and device ownership.
  Register the mesh pipeline at initialization and pre-stage vertex,
  index and depth targets before graph tick. Tier C reports the 3D
  surface unavailable and keeps native and MPR representation access.
  Name the unavailable recommendation when wireframe or point-cloud
  display is requested.

## Consumer and provider map

| Entry point | Provider | Policy and visible output |
|-------------|----------|---------------------------|
| Viewer import and object picker | Native inspection plus shared DICOM segmentation reader | Select an admitted object without adding it to scalar stack; reason for refused type |
| Acquired preview | Shared overlay record, source-frame affine and existing native preview | Label fill/outline, admitted contour or surface cut, composited after presentation mask |
| Acquired, named and oblique MPR | Worker `volume.rs`, committed F-203 plane, `ocelli-seg` mask/patient-space providers | Nearest categorical label or actual coincident/transverse intersections on the correct drawn plane |
| Volume 3D surface | Worker-owned F-255 camera and depth-tested mesh pass | Real DICOM mesh and visibility change with camera, direct surface pixels, no assumption of simultaneous ray blending |
| F-264 working labelmap import/export | The shared BINARY reader and original colour words | Preserve frame references, labels and colours for interchange |

## State transitions, ownership and recovery

| Event | Committed output | Refusal and preserved state |
|-------|------------------|-----------------------------|
| Valid source and overlay selected | Overlay generation and source frame commit with matching render | Incompatible frame, budget, malformed object or target refusal leaves old view usable |
| Frame, representation, mode or viewport changes in flight | Only the matching base/overlay pair and held geometry may draw or return facts | Stale message names release exactly once, including if a file id is reposted |
| Repeat identical settled draw and then issue a wrong-frame request | Valid duplicate stays idle. Different source or mode validates before idle | A refusal does not replace the accepted cache key |
| Source forgotten or device lost after parse | Release prior import, staged mask and GPU buffer owner. Recover compatible current state through existing volume worker | Refuse stale lease or unsupported tier without a partially visible object |
| Switch 3D mesh to plain ray or MPR | The selected mode owns the next committed draw and facts | Failed candidate cannot hide the last accepted cell |

Inside each operation, stage parser evidence, checked charge, geometry,
buffers, colour and target changes before visible commit. For GPU, success
is the draw report and shared-row blit or admitted surface present. For
CPU and native, success is publication of the matching composited frame.
During recovery keep distinct object id, source residency id, plane stamp
and surface generation. No live overlay buffer crosses wasm boundaries.

## Numbered acceptance inventory

| ID | Trigger and expected result | Permanent observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-----------------------|-------------------------------|-------|
| AC1 | Real native BINARY SEG selects in the overlay picker and draws in a local acquired stack. Direct stack open refuses while ordinary CT opens | Native inspect/preview route plus browser `segmentation.mjs` case `acquiredOverlay` | Treating segment values as anatomy or counting selector state as draw | Integrated |
| AC2 | Offset SEG grid on unequal pixel spacing aligns with acquired and oblique MPR by shared patient coordinates. Fill and outline obey displayed grid | Hand-computed L1/L2 and browser `segmentationMpr` on actual canvas | Index copy, spacing swap, interpolation of label number or late-mask draw | Implementation and integrated |
| AC3 | A referenced SOP frame conflicts with its own SEG geometry, including an oblique same-z wrong-plane case, or has incompatible Frame of Reference | Real DICOM frame negative plus enhanced source with same SOP uid and distinct frame numbers | Defaulting frame identity or checking world z only | Integrated |
| AC4 | Filled 3-by-3 square outlines its four-connected boundary and preserves centre | Rust and browser fixture | Filled replacement or eight-connected interpretation | Implementation and integrated |
| AC5 | Coincident CLOSED_PLANAR RTSTRUCT ring outlines without filling. A valid transverse intersection draws only its chord at the correct sample coordinates | Hand fixture C and browser `contourIntersection` | Flattened world z, contour copying or bridging between planes | Integrated |
| AC6 | Miss, unsupported type or disjoint concave cut produces the documented named outcome and preserves base | Rust contour provider and built worker refusal tests | Joining across foreground/background gap or hiding base | Implementation and integrated |
| AC7 | Real Surface Segmentation Part 10 fixture with noncoplanar triangles draws in 3D, the front of overlapping coloured faces changes when orbited, and mesh fits/pans/zooms with F-255 | `segmentation.mjs` `surface3d` actual RGBA and live graph GPU case | Coplanar-only path, flattened canvas silhouette or no depth check | Integrated browser and GPU |
| AC8 | Surface cuts project to the expected oblique segment. A fully coplanar face lacks its internal diagonal and an out-of-plane face paints no line | Hand-computed S fixture with actual renderer | Rendering the mesh's projection as a slice, drawing coplanar internal tessellation or repeated alpha on shared edge | Implementation and integrated |
| AC9 | CIELab neutral `[65535,32896,32896]` produces white. Compositing base byte 100 and red at alpha 128 yields (178,50,50) after mask | Rust LUT fixture and native/real MPR browser/GPU controls with mask shown and hidden | Wrong CIELab neutral, alpha multiplied twice or mask over segmentation | Integrated |
| AC10 | Continuous BINARY stream crosses a frame boundary mid-byte. Explicit native `[0x15,0x00]` decodes `[2,0,2]` and `[0,2,0]` with one final value pad. Include malformed and wrong segmentation types | `ocelli-dicom` ingest fixture and independent pydicom validation | MSB-first, per-frame byte padding and unsupported admission | Implementation |
| AC11 | Read surface point indices [1,2,3], resolve declared Surface Number and segment refs, then refuse zero, out-of-range, nonfinite or unsupported primitives | Independent synthetic Surface Segmentation builder and browser negative | Off-by-one vertex, trusting sequence order or accepting a forged reference | Implementation and integration |
| AC12 | Settle draw, refuse replacement, resize, valid retry, switch source with reply held, then release either object or series | `segmentation.mjs` `overlayLifecycle` and focused ownership mutations | Bad overlay replacing valid pixels, stale reply or ingest leak | Integrated |
| AC13 | No-field preview remains byte-identical, and stack, MPR, slab, ray, remote and annotation routes still pass | Existing suites and explicit no-field tests | Common draw regression or overlay after unsupported slab | Integration |
| AC14 | A/B show admitted MPR overlays and 3D mesh. C shows MPR and acquired overlays and refuses 3D mesh. Test each claimed browser route with observed device or forced CPU | Real GPU and CPU browser rows | Claiming unavailable or skipped GPU as a successful rendering tier | Integrated and equipped host |
| AC15 | More, use and README identify the actual modes, object limits, source routes and named restrictions | Standing feature inventory and browser walk-through | Fixture-only rendering passed off as user-facing import | Integration |

For L1 use display IPP (0,0,0), IOP identity, spacing row 0.8/column
1.6 and SEG IPP (0.8,0.4,0) with row 1.6/column 0.8. SEG has three
columns and two rows with label 1 at column 1 on both rows. Every display
pixel in column 1 is inside that SEG mask, including display row 0 whose
SEG row coordinate is -0.25. Display columns 0, 2 and 3 stay base. For
C use a rectangle from (0,0,0) to (3.2,1.6,0) in the same patient
geometry. Plane x=1.6 crosses from (1.6,0,0) to (1.6,1.6,0), with no
other span. A plane parallel at z=10 misses. For S use triangle vertices
(0,0,0), (4,0,0), (0,4,4) cut by z=2. The exact segment runs between
(0,2,2) and (2,2,2). Use non-square spacing and an oblique transform in
a second composition witness so a renderer using storage axis order
cannot produce the right line. PS3.3 C.7.6.2.1.1 defines physical
coordinates and PS3.3 C.27.2 defines mesh vertices within their Frame of
Reference. Test inside/outside and front/back surface colours
independently of its rendering implementation.

## Dependencies, write ownership and resources

F-202, F-203, F-245, F-255, F-064, F-065 and F-066 are prerequisites.
F-255 supplies the actual 3D camera, worker surface and recovery.
F-264 follows this import and acquired overlay model for interchange. The
exclusive write set is the new `ocelli-dicom` ingest, planar projection
and mask adaptation in `ocelli-seg`, the `ocelli-render` graph and mesh
shader, `ocelli-wasm/src/volume.rs`, `volume-worker.js`,
`examples/folder-viewer/src/{page.html,preview.rs,serve.rs,segmentation.rs}`,
their tests and documentation. Use one browser GPU resource slot.
There is no parallel writer to any shared page, renderer or ledger.

## Verification and evidence reuse

Run focused `ocelli-dicom` generated fixture tests, `ocelli-seg`
composition tests, `ocelli-render` real-adapter selections and the
`ocelli-wasm` volume-worker suite. Run the release viewer artifact chain
in `bin/ocelli.sh gate viewer-browser` with
`examples/folder-viewer/tests/browser/segmentation.mjs`. Include real
local object selection and bounded synthetic DICOMweb staging where
enabled. Read back actual output, not just facts. Confirm the device
tier independently and keep unobserved physical targets open. Run
controlled RED/GREEN for bit order, spacing, wrong frame and depth.
Feature verification keys the staged tree including metadata and docs.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only.
- The existing bulk contract transfers encoded DICOM input. Staged mesh,
  mask, image and composited pixels stay in the owning Rust/worker view.
- Render-loop allocation: none. Allocate bounded contour/mesh scratch,
  GPU buffers and plane resources outside graph tick and at admission.
- unsafe: none.
- Tier A: native acquired overlay or worker MPR overlay, plus admitted
  depth-tested 3D mesh.
- Tier B: same overlay result and depth-tested 3D on admitted downlevel
  targets, with explicit format or capacity refusals.
- Tier C: native acquired and worker CPU MPR overlays, named 3D surface
  unavailable before mesh draw.

## Tests, parity and documentation

Appendix B's labelmap, contour and surface representations are the
targeted capability rows. The acquired, MPR and 3D observations establish
only the exercised modes. Update `docs/lld/feature-availability.md`,
`viewport.md`, `render-graph.md`, `cache.md`, More, use and README.
The user-facing description names BINARY-only ingest, admitted
triangle-based surface primitives, the available source routes and
MPR contour/mesh intersections. It describes the actual 3D surface
workflow and bounds claims for meshes and unsupported reductions.

## Volume-only optimization qualification

The operator approved qualification on 2026-12-06 after the
release volume module exceeded its standing ceiling. The 4,583,005
byte limit and the recorded baseline remain in force. The existing
release Rust profile, Cargo lock, wasm-bindgen pin, binary feature
flags and target path remaps remain in force. Render, decode, video,
MPEG-2 and other package builds keep their current commands.

The candidate uses the same wasm-pack 0.15.0 and Binaryen 125 as the
measured Mac build. Run the opt-in volume qualification into the
ignored `crates/ocelli-wasm/target/volume-oz-candidate` directory.
Build release web glue with wasm-pack and `--no-opt`, then apply one
Binaryen `-Oz` pass with the existing WebAssembly feature flags. Keep
the glue and declaration files paired with those module bytes. The
regular volume build still uses its current optimizer while this
candidate is under review. Record the optimizer version and executable
digest on each measured host. An optimizer or packaging failure must
leave the previously complete candidate and ordinary volume pack
available.

On Mac the unoptimized release input reproduced the regular module
byte for byte after the normal `-O` pass. Its single `-Oz` sibling
measured 4,571,209 bytes, 11,796 below the current ceiling. Preserve the
ordinary release, unoptimized input and candidate digests. Check the
actual binary imports and exports with the paired glue, run the size
predicate without new exceptions and compare the exact served release
candidates on the same host and browser. No broad build change or
threshold adjustment is part of this decision.

The matching browser evidence covers local and remote acquired and
reformatted MPR, slab and ray, the F-251 solid surface and CPU refusal,
retained peer publication and real device recovery. Independently
observe A and B devices and the C fallback. Use the registered
`viewer.mpr_first_plane`, `viewer.mpr_plane_step`,
`viewer.slab_step` and `viewer.cursor_mpr_preset` subjects on their
prescribed samples and hardware tiers. Preserve raw per-tier results
and the current suite's thresholds. A device or sample the subject
refuses stays visible. An independent reviewer must clear the build
path, the before and after evidence, and the pinned optimizer before
the default may change.

## Deviations

None proposed. D-07 supplies the Tier C refusal for the 3D mesh while
keeping the separately admitted planar overlays.

## Open questions

None. The operator authorized real DICOM 3D surfaces and geometry-correct
MPR overlays in the S50 design round. Equipment and adapter evidence
remain acceptance observations.

## Shared Part 10 reader qualification

The operator approved this qualification on 2026-12-06 for BINARY SEG,
RTSTRUCT and Surface Segmentation. Keep the existing 64 MiB overlay
lease and replacement rules. Preserve the established format and
character-set dispositions. Keep the conventional Part 10 entry
points and the current pinned decoders.

Add a private borrowed envelope and index in `ocelli-dicom`. Share
the Part 10 prefix, transfer-syntax selection and structural rules
with the conventional reader. The envelope supplies the media SOP
class and instance before any owning object is collected. The native
data-set views retain byte ranges with resolved VR and sequence
item order. A counting pass precedes one fallible reservation for
the index. The fill pass uses the same rules. Unknown content
retains its existing structural disposition. The index keeps
direct item walks available through the whole normalization phase.

Charge the original input capacity once through its existing owner.
Count the index capacity, temporary traversal work and every
normalized owner's live storage. Readers return the checked
remainder to an existing registration or render owner and release
the index when it stops using borrowed ranges. Existing displays,
linked source records and pending replacements stay in the same
lease calculation. Keep measured GPU upload and queue retirement
accounting visible alongside the reader accounting.

First route Surface through the same geometry normalizer from both
the acquired and volume worker paths. Read the native numeric lanes
directly into existing vertex and triangle output types. Keep the
previous provider entry for its other callers. Next share RTSTRUCT's
contour and prescribed text conversions and BINARY SEG's packed
pixels, frame groups and segment labels. Reuse the existing
`FrameGeometry` math and character-set policy. The posted native
source geometry fallback consumes the same overlay lease and needs
an explicit ownership record if it takes an owning path.

Compare complete normalized results on existing valid synthetic
fixtures. Surface exercises Implicit VR Little Endian, Explicit VR
Little Endian and Explicit VR Big Endian, triangle lists, strips,
fans and large indices. SEG and RTSTRUCT retain their established
geometry, packed frames, text and reference checks. Record exact
and one-byte-short accounting on native and actual WASM. Confirm
prior-overlay and peer preservation and the standing viewer tests.
No package dependency, size ceiling or benchmark tolerance changes.

### Shared validation for ordinary Part 10 files

The operator approved qualifying the broader structural validation change
on 2026-12-06. Test whether ordinary Part 10 files can use the overlay
reader's structural walk and reduce the release volume WASM size. Keep the
ordinary reader's File Meta collection, transfer syntax selection,
decompression, decoded byte limit and typed object collection. The
validation-only walk keeps tag-order evidence and the current error
contract. It skips descriptor allocation and index-only capacity limits.

Compare the complete parsed results and metadata for valid ordinary
stacks in all supported native byte orders and VR encodings. Use the
standing positive cases for nested sequences, encapsulated frames,
deflation and the exact decoded size limit. Replay the approved corpus
and the overlay fixtures. Measure the paired release builds with the
same pinned tools and optimizer. Adoption requires the standing size cap,
ordinary and overlay compatibility checks, browser checks and independent
review.

### Shared browser decoder qualification

The operator approved probing a module split on 2026-12-06 after the
combined sprint release exceeded the volume WASM ceiling. Measure whether
the volume worker can reuse the existing browser decoder for compressed
frames. Keep native frames on the current volume path. Preserve transfer
syntax admission, frame order, decoded sample containers, volume metadata,
source identity and the existing memory limits.

Initialize the shared decoder only for a compressed workload. Account for
both linear memories and the live encoded and decoded buffers. Keep the
original refusal, retained presentation and retry behavior. The measured
size must include each actual shipped module against its own unchanged cap.
Replay the approved compressed corpus and physical viewer checks. Compare
native and compressed performance on the prescribed host, with separate
first-use and steady-state observations. Obtain independent review of the
exact composed build before adopting the split.

The size probe retains the ordinary volume build and original shader
sources. The volume worker loads the existing decode package on its
first compressed construction. While loading, the worker holds the
original request and its staged source. A later user request may
retry an initialization failure. The worker reports an unsupported
syntax only after the shared registry answers. Encapsulated frames
retain the original index and pass the exact encoded spans in order.
The shared decoder drops its encoded input after decoding and releases
its output after the volume worker copies it. The scope does not add a
smaller limit to the existing accepted frame range.

The volume-only optimizer was a separate size experiment. The split
uses the ordinary pinned optimizer and release commands. No
qualification-only build command ships with the split.

A fetched DICOMweb Segmentation, RT Structure Set or Surface
Segmentation object can outline a compatible local orthographic MPR
plane. The selected multipart body passes through the existing bounded
native verifier. The volume worker repeats framing and requested
identity checks against the selected Part 10 byte range before the
overlay lease can replace the prior revision. Local MPR construction
preserves source registration evidence when the service is configured
or its initial configuration check is pending. Remote source anatomy,
fetched 3D mesh presentation and acquired-stack remote overlay
selection stay outside this conditional route.
