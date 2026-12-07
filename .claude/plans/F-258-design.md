# F-258, Rendered exports, document workflows and planned GSPS read/apply in the showcase

**Status**: approved
**Epic ref**: E38.53
**Sprint**: S50
**Estimate**: 5w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate. The implementation
design below records the scope and acceptance conditions.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

`docs/hld/B-parity-surface.md`, AppendixB, relevant capability families:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
> | Segmentation representations | 3 | Labelmap, contour, surface |
> | Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |

D-11 pins actual parity to cornerstone3D 5.8.2 rather than the nonexistent
version in the imported appendix. D-07 and F-X005 permit honest CPU volume
unavailability. User-facing delivery is in the single showcase viewer.

`docs/hld/13-core-types.md`, section16, exact coordinate contract:

```rust
// ocelli-core/src/space.rs
use core::marker::PhantomData;
/// CSS pixels inside a viewport element. Origin top-left, y increases down.
pub enum Canvas {}
/// DICOM patient coordinate system (LPS), millimetres.
pub enum World {}
/// Voxel indices within a volume. Origin at voxel (0,0,0).
pub enum Index {}
#[derive(Debug, PartialEq)]
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
// NOTE: derive(Clone, Copy) would add an S: Clone bound that the marker
// types do not satisfy. Implement by hand.
impl<S> Clone for Pt<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for Pt<S> {}
impl<S> Pt<S> {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, _s: PhantomData }
    }
}
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
    pub fn then<C>(&self, next: &Transform<B, C>) -> Transform<A, C> { /* ... */ }
}
```

`docs/hld/15-lut-chain.md`, section18.2, exact existing VOI formulas,
and section18.3, its four required reference rows. Consumers reuse the one
LutChain and never recompute these in JavaScript.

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

| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |

## Normative document behavior

- PS3.3 A.8.1 lists the single-frame Secondary Capture IOD modules. C.8.6.1
  supplies WSD workstation capture. C.8.6.2 and C.12.4 permit a Source Image
  Sequence. PS3.3 §10.3 uses one-based Referenced Frame Number. Capture
  dimensions and samples describe the captured raster. It derives from the
  source and carries no fabricated patient-space geometry.
  [DICOM PS3.3 A.8](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.8.html)
- PS3.3 A.33.1 lists the GSPS modules. C.11.11 binds referenced study, series,
  SOP class, SOP instance and applicable one-based frames. C.10.4 identifies
  displayed corners as one-based column and row. C.10.5 PIXEL graphics use
  zero-based pixel-edge coordinates, so the center of the first pixel is
  (0.5, 0.5). C.10.4 uses the presentation's declared aspect rather than
  the source pixel spacing to display the specified area.
  [DICOM GSPS IOD](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_a.33.html)
  [Relationship](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.11.html)
  [Displayed area](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.4.html)
  [Graphic annotation](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.5.html)
- PS3.4 N.2.1 says a presentation state supplies the modality and VOI
  stages instead of the source's values. A missing presentation-state
  modality or VOI stage is identity. The source's MONOCHROME photometric
  polarity does not add another inversion. Apply C.11.6's IDENTITY or
  INVERSE shape once after the supported presentation-state VOI. Pixel
  Padding in the image is handled before modality.
  [DICOM grayscale transforms](https://dicom.nema.org/medical/dicom/current/output/chtml/part04/sect_N.2.html)
  [Softcopy presentation LUT](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.6.html)
  [Softcopy VOI](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.8.html)

The copied HLD fixture contains the original lower bound typo. D-13 fixes
LINEAR_EXACT(-160) to 0.000. None of this work creates a second LUT chain.

## What the specification does not cover

The HLD names SR TID 1500 and the rendering boundary. This story chooses
the entry points for capture, document loading and a scoped GSPS reader.
Existing F-215 marks and key-image semantics, F-196 public API behavior and
F-264 SEG/RTSTRUCT ownership are preserved. F-139 owns GSPS writing.

## Problem and reproducer

From Images, Save marks downloads SR and KOS and folder import reads them
through `mark-documents.mjs`. There is no reachable action to capture the
rendered raster. The F-196 Secondary Capture writer is a synthetic
eight-bit MONOCHROME2 pixel round-trip API with no source or study context.
No GSPS reader/application path exists. The existing image
`PresentationTransform` consumes selected source image attributes and
cannot substitute for reading a separate presentation-state object.

## Scope, API and compatibility

### Documents and rendered export

Add one Documents menu adjacent to the existing marks controls, retaining
existing Save marks and folder-import handling. Under it, expose Load
document, Capture rendered image and Clear presentation state. Treat
supported presentation states as document objects, leaving them out of the
image stack. Do not duplicate F-215's `buildDocuments`, `readDocument` or
`placeDocuments`. This workflow leaves room for the F-264 document
actions without implementing SEG or RTSTRUCT.

Capture rendered image exports the exact image raster owned by the last
settled publication. Admit local stack and acquired/MPR images, remote
worker-owned stack and MPR images, and the F-255 3D viewport from an
admitted local or remote volume. Capture the actual raster extent and
display colors, independent of its source pixel dimensions. The output
includes viewport framing already drawn into the image surface, including
the current camera where the renderer applies it. CSS-only transforms,
DOM controls, SVG tool ink and text are outside the image surface.
Applied local GSPS contributes its rendered crop, aspect and contrast
through the existing pipeline. Separate graphic DOM stays outside the
raster. Keep ECG, video, an unsettled draw, unsupported source state and
no selected settled canvas as named refusals. Capture does not imply
anonymization.

Use the same Core Part 10 encoder on all paths. The native preview stack
already owns its raster in the page. Its capture calls the encoder with
that settled canvas. Where the canvas was transferred, send a capture
request to the owning `render-worker.js` or `volume-worker.js`. The
former records the actual transferred canvas at successful bind. The
latter already keeps `cells.get(viewport).canvas`. Within the owner,
copy the selected publication to a scratch 2D OffscreenCanvas with
`drawImage` at its actual bitmap dimensions, then read only that scratch
canvas and encode the complete DICOM artifact locally. Use the Tier B
volume cell's final 2D publication, never its shared WebGL source atlas.
Tier A must prove that the actual WebGPU-owned canvas can be copied at
the claimed publication. If its retained bitmap cannot be copied after
settlement, service an explicit capture on the matching publication
inside the draw/present turn before the canvas image is retired. Reuse
the normal renderer with its exact committed state and capture the same
output that it presents. Do not reconstruct colors, apply the state to
a CPU substitute, or enable a per-frame copy. Confirm this path in an
actual Tier A browser before claiming Tier A capture.

Dispatch snapshot acquisition against a settled publication stamp
before module loading, then revalidate after each async wait. A remote
stack stamp contains worker spawn, render generation, source/frame,
publication intent and committed draw sequence, including final refine,
VOI, interpolation, resize and camera changes. A volume stamp contains
spawn, viewport generation, residency ID, presented sequence, settled
mode, source provenance and actual extent. Update publication authority
only upon successful canvas draw or blit, including redraws that do
not change frame identity. Request-time bytes remain in the worker
through successful encoding. The worker posts only a complete
`application/dicom` Blob plus the request and publication stamps,
without an exposed raw framebuffer, ImageData or ImageBitmap. Use one
active capture per target, a bounded shared capture scratch allocation,
and cap one screenshot at 8,388,608 canvas pixels before allocation.
A superseded capture cannot publish even if its conversion later
succeeds. The page validates the origin worker and exact stamp, then
creates and promptly revokes the download URL.

Extend `packages/core/src/secondary-capture.ts` with the user-facing
variant below, keeping its current exported request and functions
compatible. Reuse strict option validation and the core Part 10 builder.

```typescript
type RenderedSecondaryCapture = {
  sourceStudy: string;
  sources: ReadonlyArray<{
    series: string;
    sopClass: string;
    instance: string;
    referencedFrame?: number;
  }>;
  series: string;
  instance: string;
  columns: number;
  rows: number;
  format: "MONOCHROME2" | "RGB";
  pixels: Uint8Array;
  identity: SecondaryCaptureStudyIdentity;
};
declare function writeRenderedSecondaryCapture(
  capture: RenderedSecondaryCapture
): Uint8Array | null;
```

`SecondaryCaptureStudyIdentity` is the validated single-source PS3.3
C.7.1.1/C.7.2.1 Patient/Study Type 2 fields serialized in the document.
Use the existing allowlisted local document fields and, on remote routes,
source metadata verified by the staged decode worker. Carry only the
validated reference and study context authorized for the export action.
Bind volume provenance to the exact F-203 staged identities that built the
settled residency. A stack capture references one SOP, with the exact
one-based frame for a multiframe source. An acquired plane that samples
one exact slice references that admitted SOP. A resliced plane, slab or
3D ray view records the same-study source set used by that residency,
without substituting the selected stack image for the derivation.
Refuse mismatched studies, a changed source set or an unavailable
reference instead of inventing an identity. Preserve legitimate source context, emit
required empty Type 2 values for absent fields, and never log, send
telemetry or stage these values. Admit and validate a distinct new series
and SOP UID minted through the existing UID helper. Refuse invalid
source identity without a download. File names use an opaque label and
new UID. Validate attribute lengths, UIDs, source frame and bounded raster
before building the required Part 10 meta and IOD fields. Use interleaved
RGB with PlanarConfiguration 0 when any captured color channel differs.
For grayscale use MONOCHROME2 and one byte per pixel. RGB packing and
grayscale channel extraction reuse the pixels already drawn in the
canvas. Capture the same defined opaque background used in the image view
when its surface stores transparent pixels. Enforce exact count and emit standard even-byte padding. Report
ImageType DERIVED/SECONDARY and SourceImageSequence with the captured
SOP classes/instances and one-based frame when needed. No copied
orientation, calibrations or equipment claims. Offline tests use
only synthetic identity fields.

### GSPS validation and application

Accept Explicit or Implicit VR Little Endian Part 10 GSPS SOP class
`1.2.840.10008.5.1.4.1.1.11.1` for one explicitly selected local
MONOCHROME1/2 SOP/frame. One relationship item, one displayed area and
one applicable Softcopy VOI window are required in this subset. An
unqualified reference is accepted for a single-frame source only.
Use the applicable SOP class and exact study, series, instance and
one-based frame. Require bounded finite numbers, one ordered in-image
SCALE TO FIT region and positive aspect, expressed by ratio or spacing.
Supported graphic layers have ordered plain PIXEL POINT, unfilled
POLYLINE or anchor-only plain text. Any graphic using the DISPLAY or
MATRIX coordinate system, styling, unsupported character set, invalid
layer reference or unsupported active module refuses the document.
Require absent or identity spatial transform. Modality supports one
finite rescale pair or identity. VOI uses one supported window function
and pair. A missing active VOI is a named subset refusal. Softcopy
presentation uses one IDENTITY or INVERSE shape. Numeric LUT sequences,
shutter and overlay activation, subtractive masks, true-size or
magnification, rotation/flip, and multi-image presentation remain
explicitly outside the subset. Apply no partial state.

Proposed concrete provider is a new `ocelli-dicom` module
`grayscale_presentation_state`, with
`read_grayscale_presentation_state(&ParsedDicom) ->
Result<GrayscalePresentationState, PresentationStateError>`. It uses
the existing Part 10 parser and nested accessors, outputs typed selectors,
VOI shape, aspect and graphic primitives, and exposes stable named errors.
The local preview consumer binds this state against the selected
source's validated attributes. Build its chain using the existing
`ocelli-pixel` modality, VOI and presentation providers. Do not call
the image-presentation resolver as though the source rescale, window or
MONOCHROME polarity still applied. Reuse the source padding policy or
refuse source padding by name when it cannot be represented faithfully.
For inclusive corners (x1, y1) and (x2, y2), crop the native image at
zero-based offset (x1-1, y1-1) with extent (x2-x1+1, y2-y1+1).
Existing viewport fit uses the GSPS aspect while the SVG annotation layer
uses the same origin and fit as the actual raster. It translates graphic
edges relative to this declared crop. Annotations affect the display only,
without introducing editable marks or document history changes.

For the canonical viewer's local native preview, add explicit user-action
`POST /presentation-state` with two length-delimited selected Part 10
buffers and requested frame index, using the existing preview processing
and checked request limits. Body starts with three little-endian u32
values, source length, state length and zero-based source frame. Enforce
exact total length and the native viewer admission bounds, including a
4 MiB state cap. Match source metadata independently after reading both
objects. Refusals return stable names without raw values or exception
text. Reuse existing preview bytes and geometry representation in the
reply plus a bounded validated presentation overlay record. No new
wasm readback, raw render-worker buffer, renderer command or hot-path
allocation is introduced. Add a focused native route probe alongside
the actual browser consumer.

## Consumer and provider map

| Consumer and entry point | Concrete provider | Context and observable output |
|--------------------------|-------------------|-------------------------------|
| Documents Save marks and Load document | `mark-documents.mjs`, Core TID 1500 and TID 2010/KOS | Existing study-specific downloads, imports and key-image navigation |
| Capture local stack | Settled local canvas from `drawGrey`, Core Part 10 writer | Exact image raster, checked source reference and completed download |
| Capture remote stack | `render-worker.js` settled publication and bound canvas, same Core Part 10 writer inside the worker | Exact settled raster and actual reference in a complete encoded document, without exposing raw framebuffer data |
| Capture acquired, MPR, slab or 3D | `volume-worker.js` cell canvas, F-203 residency and F-255 presented camera/render state, same Core Part 10 writer inside the worker | Actual raster and admitted derivation source set in a complete encoded document |
| Load/Clear presentation state | Native preview action, `ocelli-dicom` GSPS reader, `ocelli-pixel` chain and existing viewer fit | Atomic scoped local view with correctly cropped and transformed raster and related annotations |
| Existing source and viewport paths | Current image store, worker ownership and mark commands | Ordinary image view, explicit unavailable state when no supported presentation exists |

## State transitions and ownership

| Start and event | Commit | Refusal and recovery |
|-----------------|--------|----------------------|
| Capture with an active settled image or volume | Snapshot the publication in its owning context. Download once only after encoded writer result and latest request, viewport and settled stamp match | Refuse if no settled stamp exists, the capture is superseded or the worker, source, camera, display state, dimensions or residency changed during encoding |
| Load GSPS against current source | Validate the complete relationship and state, raster and annotations off-screen, then publish as one viewport-scoped state | Keep previous view, marks and document selection on unsupported syntax, wrong identity, failed draw or superseded request |
| Repeat same application or change frame/source | Identical valid apply to the same settled frame retains one presentation state. Changing the frame or leaving mode releases the state and resolves base presentation for the new selection | Stale response cannot move another cell or revive closed state |
| Clear applied state | Repaint ordinary image from its own base state and remove temporary graphics after settlement | If base draw fails, do not leave a partially cleared frame |
| Close or repeated capture action while pending | One pending capture and one pending presentation operation per target, source-owned generation checked at publication | Release old task and transient buffers, revoke object URLs and accept a fresh valid retry |

Capture records viewport and load generation, painted frame or residency,
actual canvas dimensions and settled publication revision. Writing a display document is off the render loop. Use exact
array and digest comparison in tests for document output, and actual
canvas pixels and SVG geometry for application. Material display changes
invalidate captured state before any export. A source or view change
cannot change the meaning of an already-resolved payload.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test and wrong implementation rejected | Stage |
|----|--------------------------------|----------------------------------------|-------|
| AC1 | Reach SR/KOS save/load and capture through Images | Extend `marks.mjs` and add `documents.mjs` case `f-258-primary`. Download one real SC from the current stack and independently reopen the SR, KOS and SC. A placeholder or disconnected UI produces no qualifying document | integrated browser |
| AC2 | Rendered capture preserves colour bytes, raster extent and source frame | Synthetic multi-frame local RGB with literal unequal RGB channels plus a monochrome windowed fixture. Use an independent reader to check SC SOP class, source class/instance/frame, distinct new UIDs, VRs, tags, WSD and expected raw bytes. Compare F-215's SR/KOS references to their existing independent fixtures | implementation and integrated browser |
| AC3 | Writer refusal, different active frame or canceled selection downloads nothing | `f-258-refusal-retry` injects a failure after snapshot, resolves a stale operation after switching source, and observes a fresh positive download. One new target keeps its own selected frame | integrated browser |
| AC4 | Apply, retry, switch frame and clear state without losing base render | `f-258-ownership` refuses a delayed previous-state render, verifies settled raster bytes and annotation identity across same-frame duplicate, then restores the original image on clear | integrated browser |
| AC5 | Existing mono, color, ICC, marks, preferences and conformance stay usable | `marks.mjs`, `colour.mjs`, `window.mjs`, `preferences.mjs`, `conformance.mjs` and full viewer-browser gate | integrated |
| AC6 | A, B and C capture supported owned outputs, with named refusals for unavailable source modes | `f-258-source-scope` exercises real local, remote and volume outputs on production tier resolution. Exercise a named Tier C ray refusal and true Tier A/B volume canvas captures. An adapter absence is open evidence | integrated browser and equipped tier evidence |
| AC7 | More and Use describe supported and refused source modes, with capture semantics and exact GSPS subset | Actual production controls linked from More and Use. Share verified claims with F-294 for README | integration |
| AC8 | Export and application stay request-only | Assert no document parse, full capture read or export allocation while scrolling a normal unmodified stack. Compare existing release benchmark subjects only for normal timed paths touched, keeping workload and baselines | integrated and equipped where applicable |
| AC9 | Valid GSPS applies cropped area, aspect, contrast, polarity and PIXEL annotation atomically | `f-258-gsps-applies` native and browser case checks a 4 by 3 source, crop TLHC (2,1) BRHC (3,2), pixel aspect 2:1, and graphic point (1.5,0.5) at the first cropped center. GSPS rescale (2,0) and LINEAR_EXACT c=3 w=6 on stored values 0,1,2,3 map to 0,85,170,255 before INVERSE, so output is 255,170,85,0. Source rescale and MONOCHROME1 deliberately disagree. Wrong reference and unsupported-active-module variants preserve the base image and marks | hand/spec fixture and integrated browser |
| AC10 | Capture a remote image after final windowing or resize and a local or remote MPR plane after a distinct position change | `f-258-worker-snapshot` independently reads DICOM bytes and compares actual worker canvas dimensions and nonconstant raw raster pixels. Observe the owner port and assert only a complete encoded DICOM document crosses. The selected SOP for each exact acquired slice and the derived source set for other planes must match the admitted series | implementation and integrated browser |
| AC11 | Capture a settled 3D view from admitted local and remote volumes after a camera gesture | `f-258-ray-capture` uses asymmetric synthetic data, an actual Tier A/B drawable, ordinary settled state, and reference screenshots of the image surface with the default and changed camera. A replay of the previous camera, a slab substituted for a ray, padding bytes included as pixels, or shared WebGL canvas atlas data fails | integrated browser and equipped tier evidence |
| AC12 | Supersede worker capture during resize, a new draw or source/viewport release, then recover | `f-258-worker-cancel` holds encoding reply, changes settled identity or triggers a worker restart, then observes no old download, no stale URL, one valid retry and unchanged rendering in another cell | integrated browser |

## Dependencies, write ownership and verification

Prerequisites F-245, F-215, F-196 and F-205 are complete. Integrate the
worker-owned capture after F-203 remote volume staging and F-255 volume
ray presentation. The local reader/encoder and remote stack work can be
developed first, but completion includes all supported captures. If
F-256 controls are present, capture observes their settled applied
parameters through the same volume publication. Coordinate the Documents
menu shape with F-264. Product edits touch `page.html`,
`mark-documents.mjs`, `secondary-capture.ts`, the render and volume
worker message owners, the new reader and native preview action, existing
local test helpers and browser registrations. If a Tier A browser needs
the capture-on-publication seam, keep it in the owning canvas publication
path in `ocelli-wasm` and register its actual wasm/browser gate.
Other showcase stories also edit the page and gate, so serialize these
stories and release browser verification. Focused checks are
`bin/ocelli.sh check ocelli-dicom`, `bin/ocelli.sh check ocelli-folder-viewer`,
Core package tests and `documents.mjs` against the release viewer. Run the
feature profile on the final staged integration tree. A change to a writer,
parser, view commit, fixture or documentation claim refreshes the affected
observations.

## Boundary and tier

- wasm-bindgen: any necessary browser canvas seam belongs in `ocelli-wasm`.
- Pixels across the boundary: no raw pixel crossing. Local preview
  captures its own existing raster in the page. Remote and volume
  captures encode inside their own worker, returning one finished document.
- Render-loop allocation: none. Allocations occur only for explicit capture,
  presentation admission and existing drawable setup.
- unsafe: none.
- Tier A (WebGPU): local documents and GSPS, remote stack capture, and
  admitted WebGPU acquired/MPR, slab and 3D volume captures.
- Tier B (WebGL2): same supported workflows using the presented per-cell
  image, including the Tier B volume publication where admitted.
- Tier C (CPU): local documents and GSPS, remote stack capture and
  acquired/MPR captures on the existing CPU paths. Volume kinds refused
  by their renderer keep that specific unavailable state.
- All tiers name unsupported source or unsettled canvas at invocation.

## Tests

| Kind | Evidence | Fixture source |
|---|---|---|
| Rendered SC fixture | AC2 and AC6 check exact pixels, raster extent and source references using the existing native and browser checks. | DICOM PS3.3 A.8.1, C.8.6.1, C.8.6.2, C.12.4 and section 10.3. |
| GSPS fixture | AC4 and AC9 check the accepted crop, annotation, contrast, polarity and exact restoration. | DICOM PS3.3 A.33.1, C.10.4, C.10.5, C.11.2.1.3.2, C.11.6, C.11.8 and C.11.11. |
| Integrated browser | AC1 to AC7 use the numbered native and browser routes above. Appendix B identifies SR TID 1500. The selected SC, KOS and GSPS workflows use their own product evidence. | Existing generated and independently decoded fixtures. |
| Performance | AC8 uses the existing benchmark subjects and ordinary scroll control. | The original synthetic release workloads and comparison bands. |

## LLD impact

Update `docs/lld/dicom-ingest.md` for the scoped GSPS reader and preview,
`docs/lld/feature-availability.md` for capture tiers and named refusals,
`docs/lld/key-object.md` for rendered Secondary Capture, and
`docs/lld/public-api.md` for the Core writer and its options. Keep the
four topics indexed in `docs/lld/README.md`.

## User-facing documentation impact

Update `examples/folder-viewer/src/more.html` and
`examples/folder-viewer/src/use.html` for supported capture workflows,
refusals and the local GSPS subset. Extend the existing document bullet in
`README.md` to include rendered views and direct detailed instructions to
the existing Use and More tabs. The package API is described in the LLD.

## Deviations

No new deviation. Reuse D-07 tier declaration and D-13 lower-bound correction.

## Open questions

The S50 operator approved local, remote and volume rendered capture through
the encoded-artifact contract. The local single-target GSPS scope is
settled above. Product acceptance remains open until the integrated
worker, browser and tier observations run.
