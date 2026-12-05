# F-255, Actual 3D volume viewport in the showcase

**Status**: approved
**Epic ref**: E38.50
**Sprint**: S50
**Estimate**: 6w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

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

`docs/hld/19-render-graph.md`, §22:

> **Pipelines compile at init**, keyed by (pass kind, blend mode, tier). Never compile a shader mid-frame.
>
> **Dirty tracking.** A viewport re-renders only when camera, VOI, slice, segmentation or data changed. Everything else is a no-op frame.
>
> **One queue.submit() per frame** across all viewports, from the render worker's requestAnimationFrame.

`docs/hld/16-volume-representation.md`, §19:

> **Progressive assembly.** Clear the 3D texture at creation and upload slices as they land. present drives the loading indicator and tells the oracle which frames are comparable yet.

`docs/hld/14-the-boundary-in-code.md`, §17.1 and §17.3, the existing
command and event wire contracts:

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

`docs/hld/15-lut-chain.md`, §18.2 and §18.3, exact formulas and fixture:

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

The published soft-tissue fixture uses centre 40, width 400 and output 0 to 255.

| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |

D-13 corrects `LINEAR_EXACT(-160)` to 0.000. The change reuses the
landed VOI chain and this corrected expected boundary.

## What the specification does not cover

The HLD does not define the volume camera controls or integration distance.
F-059 implemented six axis-aligned directions and explicitly left oblique
rays and perspective out. The proposed first showcase delivery is an
orthographic camera that rotates continuously, pans in the image plane and
zooms. Perspective and non-composite modes are outside this slice. The volume
uses the DICOM patient transform and the landed front-to-back integral.

## Problem and reproducer

At S50 base `07c01219`, open a geometrically uniform synthetic CT series
and select the viewer's MPR mode. The canvas supports planes and slabs.
There is no 3D control, only the standalone Rust ray graph: `VolumePass`
takes `axis` and `from_far`, and `raycast.wgsl::voxel_of` walks a single
axis. `RenderGraph::set_view` refuses the ray pass. That renderer cannot
produce the draft's orbit, pan and zoom. Its existing ray bind also accepts
only unsigned 8- and 16-bit textures. Signed CT is an admitted volume
construction case which requires explicit supported ray handling.

## Scope, API and compatibility

- The canonical `page.html` gets a cell-local **3D volume** mode, using
  F-203's selected series and per-cell volume worker canvas. Primary drag
  orbits, secondary drag pans, wheel zooms and **Reset view** restores a
  volume-fit camera. Inputs are coalesced in the existing animation-frame
  request slot. The same camera applies to a bounded local or remote
  volume admitted by F-203. Volume controls show their named unavailability
  on Tier C and preserve the existing stack or plane.
- Add `{kind:"ray",id,generation,series,viewport,azimuthDeg,elevationDeg,
  panXmm,panYmm,zoom}` to the internal volume-worker allowlist. Azimuth
  wraps and elevation is constrained strictly inside the two poles. Pan is
  in image-plane millimetres, zoom is finite and strictly positive.
  Rust derives the patient camera from the current residency's checked
  `Volume` and target size. The page sends controls and observes applied
  facts, with no patient-space or screen-pixel sampling math.
- Keep the existing `VolumePass`, `VolumeRaySource`, `bind_volume_ray`
  and fixed-axis behaviour for current callers. Add a concrete
  `VolumeRayCamera` and `RenderGraph::set_volume_ray_camera` for the
  bound 3D row. Its camera state includes the patient point and patient
  basis, physical scale and device extent. Use a fixed size uniform, a
  dirty bit and the existing volume ray pipeline family. An exact valid
  repeat after binding writes no uniform, brick or draw. A rejected
  camera update leaves the last applied view.
- Use shared brick loading and the existing window chain. The signed
  variant reads `R16Sint` as i32 and then f32 with the true signed
  container value. Share the fragment logic and specialize the texture/load
  declaration at pipeline initialization. Reuse the existing signed
  folded LUT route and texture-kind declaration, with a signed fixture
  that exposes zero extension. `F32`, colour and mismatched modality or
  geometry retain named refusals. App-level admission must refuse a brick
  set bigger than the actual sampled texture slots before replacing the
  viewport. Pre-admit the complete candidate brick count before staging
  GPU batches. F-203 assembles the source volume before publishing its
  residency, so progressive drawing here reports GPU upload progress
  from that complete source. It does not claim incremental DICOM
  construction. The basic ray's valid unsigned mode and old tests remain.
- Derive resident brick coordinates from the volume's level-0 ready
  set. Each bound brick is complete, so an oblique ray may skip missing
  brick positions before reading the brick without consulting a view-axis
  residency row. Use stable GPU brick keys for this resident volume.
  Admit/update a complete current ready set atomically. Hold the previous
  set or view if allocation, format validation, upload or acquisition
  refuses. During admitted progressive loading, distinguish pending and
  resident counts and skip absent bricks. A bound older volume cannot
  contribute pixels after the source generation changes.

### Geometry and sampling

PS3.3 C.7.6.2.1.1 locates voxel centres at
`origin + col * sx * rowCos + row * sy * columnCos + slice * sz * normal`.
F-203 computes the slice spacing from projected IPPs. Define a patient
orthographic ray from the camera plane at the centre of each device pixel.
Transform that ray to voxel index space with the volume's shared inverse
patient basis and the three spacings. Intersect against
`[-0.5, dims[axis]-0.5]` on each axis. A parallel axis contributes an
unconstrained interval if the ray is inside its slab, otherwise the ray
misses. Visit every positive-length interval of crossed voxels near to far.
Advance all axes tied at a crossing so an edge- or corner-only intersection
contributes zero. Cap crossing count at the sum of the three dimensions
and validate the selected dimensions before binding. Traversal never samples
an outside or missing voxel. Patient-space clipping uses each sampled
voxel centre, consistent with F-062.

Use the F-059 front-to-back recurrence in the existing shader. For the new
camera route, `a` is the transfer opacity per minimum voxel spacing in mm.
At an intersected chord of length `d` patient mm, use
`alpha = 1 - pow(1-a, d/minSpacing)`, with exact zero and one endpoint
handling. The existing fixed-axis mode retains its per-voxel opacity and
previous output. Shade uses the existing central differences in mm, and
the light points toward the camera in the physical volume basis. F-256
exposes the settings separately. Keep the selected modality and VOI path
once, including the formulas in HLD §18.2.

For a hand fixture, a 2-by-2-by-2 volume with 1 mm spacings and identity
directions has near and far values 0 then 200 in one column stack. Using
flat opacity, no light and LINEAR_EXACT centre 127.5/width 255, the +z
column gives colour `50/255` and alpha `0.75`. The reverse ray gives
`100/255` and `0.75`. A [1,0,1] corner-diagonal through a 2-by-1-by-2
constant-white companion crosses two voxel chords of length `sqrt(2)`
mm and yields `C=A=1-2^(-2sqrt(2))`. Label off-diagonal cells with
a different colour to catch a twice-advanced tie or sampled zero-length
neighbour. In a second fixture use IOP row `(0,1,0)`, column
`(0,0,1)`, PixelSpacing `2\0.5`, 3 mm projected IPP gap and a
nonzero origin. Camera pan by +0.5 mm along the physical row direction
moves one column, and +2 mm along the physical column direction moves one row.
This separates patient-space fitting from index order. Use independent ray
expectations at chosen coordinates and retain the existing shader tolerance.

## Consumer and provider map

| Entry point | Provider | Observable output |
|-------------|----------|-------------------|
| 3D mode and camera gestures in `page.html` | Existing volume worker RPC and generation | Camera controls and actual 3D canvas |
| Volume worker resident model | `oriented Volume`, ready bricks, decoder and modality/VOI facts | Bounded source and ready-set identity |
| Graph tick | Signed or unsigned `VolumeRaycast` fragment, existing Tier A surface and Tier B private volume surface path | Matching current camera pixels plus applied surface generation |
| Existing planes, slab and CPU viewer | Existing row and surface-owner handover | Prior cell remains valid on refused ray and returns through normal mode control |

## State transitions and recovery

| Event | Committed output | Refusal and preserved state |
|-------|------------------|-----------------------------|
| Enter 3D on an admitted GPU volume | Install ray render row and publish a matching completed draw | Report tier or admission reason before changing visible mode |
| Update camera, ready set or surface extent | Current frame replaces the prior view only after successful draw | Failed bind, resize or acquisition preserves the usable row and applied state |
| Switch mode or source while draw is pending | Invalidate generation before committing any late facts and release the prior binding | A reused cell index cannot admit a stale draw |
| Recover device or worker | Restore camera and source request against the replacement device limits | Re-admit the full binding and retain named refusal if limits differ |

Canvas ownership stays with the existing F-203 worker. Register ray and
plane rows outside frame work. Tier B attaches only the active row's
rectangle to the shared private surface, using the same staged ownership
model as slab. Upload immutable data and pre-size uniforms and draw
scratch at bind. A camera move changes only camera uniform state. The
worker consumes a matching ray render report before committing camera data.
Device recovery rebinds the source and reapplies the last accepted camera
before showing it. Trap respawn uses the existing held source and fresh
canvas path.

## Numbered acceptance inventory

| ID | Trigger and expected result | Permanent observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-----------------------|-------------------------------|-------|
| AC1 | Open the real synthetic volume in the canonical viewer. Orbit through an oblique angle, pan, zoom and reset, with observable geometry at each step | `examples/folder-viewer/tests/browser/volume-ray.mjs` case `orbitPanZoom`, actual output canvas and worker camera facts | Six-axis-only projection, disconnected control or plane masquerading as a volume | Integrated browser |
| AC2 | Axis-aligned and oblique rays match both hand fixtures including the alpha channel. Signed -1 and unsigned 65535 produce distinct declared inputs and correct pixels. Positive and reverse rays both draw | `ocelli-render/tests/raycast.rs` real-adapter readback and staged CT browser source | Absolute-index camera, axis swaps, traversal tie, opacity direction, or reading a signed code as unsigned | Native GPU and built worker |
| AC3 | Partial resident set draws available bricks and the pending indicator. An over-capacity submitted set preserves the previous mode and pixels. Forced C reports the exact refusal | Progressive adapter read plus real browser `rayAdmission` and `tierCRefusal` cases | Loading hole treated as a zero-valued opaque voxel, silent subset, or CPU substitute | Integrated browser and GPU |
| AC4 | Settled draw, repeated identical camera, incompatible resize or replacement, retry, source change during a draw and device recovery preserve the correct latest output | Browser `rayLifecycle` and native GPU observer of row identity, uploads and submissions | Old surfaces overwritten, duplicate uploads, or sharing a row between live sources | Integrated |
| AC5 | Legacy volume-ray axis fixture, MPR, slab, local stack and remote display remain available under their gates | Existing `raycast.rs`, `mpr.mjs`, `slab.mjs`, `remote-display.mjs` and current gate | Changing legacy ray or hiding a previous cell workflow | Integration |
| AC6 | Tier A resolves actual WebGPU. Tier B resolves actual WebGL2 and draws the selected fixture at the admitted target extent with the same semantics. Tier C refuses before binding bricks | Browser worker adapter instrumentation, a real downlevel host or forced WebGL2 with independently observed live surface, and the existing forced-C flags | Missing GPU reported as a successful A/B draw | External where needed |
| AC7 | More and use record actual controls, source constraints, tiers and evidence | Standing inventory and browser navigation | Planned coverage presented as delivered | Integration |
| AC8 | Release camera-only frame on a warm synthetic volume changes no brick data and produces at most one submit per animation frame | Graph counter case plus an instrumented release browser workload with renderer completion and median recorded per tier | Timing a request enqueue, hidden reuploads or per-cell submits | Integrated counters and external timing |

## Dependencies, write ownership and resources

F-203, F-059 and F-057 are declared dependencies. F-203's standing volume
worker and remote source are prerequisites for this story's integration.
The exclusive write set is `ocelli-render/src/graph.rs`,
`shaders/raycast.wgsl`, render adapter tests, `ocelli-wasm/src/volume.rs`,
`volume-worker.js`, `page.html`, `more.html`, `use.html`, `README.md`,
the viewer browser gate and LLD. F-256 follows this camera and lifecycle
contract. Schedule real GPU observations serially.

## Verification and evidence reuse

Run `bin/ocelli.sh test ocelli-render --test raycast` and the ignored
live-adapter selectors from that suite through the focused GPU gate.
Run the native `volume-worker` suite, then the production release wasm and
viewer chain in `bin/ocelli.sh gate viewer-browser`. Identify the active
adapter and its tier independently of the reply contract. Record the
actual binary, matching draw, pixel and counter observations. Add a workload
only for the changed camera path: 20 admitted, single-step camera changes
on one synthetic volume per fresh page across five pages. Measure from the
worker post to applied matching draw, after load, with release artifacts.
Report per-tier median and raw results. A numerical latency threshold
requires an approved comparable baseline and is outside this design.
Run the feature profile on the final staged source and completion metadata.

## Boundary and tier

- wasm-bindgen: only `ocelli-wasm`.
- Pixels remain on the owning GPU or worker canvas.
- Render-loop allocation: none. Prepare targets and resource bindings at
  initialization, source admission or resize.
- unsafe: none.
- Tier A: admitted fragment ray using the WebGPU graph and cell surface.
- Tier B: same fragment algorithm through the existing downlevel shared
  surface, with precise target, format and texture-slot refusal.
- Tier C: ray casting unavailable before brick upload. Existing stack and
  MPR continue.

## Tests, parity and lld

Add independent geometry and ray fixtures in `tests/raycast.rs` and the
browser selectors above. Appendix B `VOLUME_3D` is the relevant row.
`PERSPECTIVE`, MIP and other projection blends require separate evidence.
Keep Cornerstone3D assistance to the review's pinned reference and
record only exercised feature observations. Update `docs/lld/volumes.md`,
`docs/lld/render-graph.md`, `docs/lld/viewport.md` and
`docs/lld/feature-availability.md` with the admitted workflow. The browser
control, More, use and README record the actual modes and tier results.

## Deviations

None proposed. Apply D-07 with the named CPU refusal.

## Open questions

None. The continuous orthographic camera with orbit, pan and zoom fulfills
the story's chosen acceptance scope. Physical Tier A and B measurements
remain acceptance observations.
