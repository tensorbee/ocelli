# F-256, Volume transfer functions, shading and clipping in the showcase

**Status**: approved
**Epic ref**: E38.51
**Sprint**: S50
**Estimate**: 3w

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

> **Dirty tracking.** A viewport re-renders only when camera, VOI, slice, segmentation or data changed. Everything else is a no-op frame.

`docs/hld/14-the-boundary-in-code.md`, §17.1 and §17.3, for the shared
boundary F-255 uses:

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

The showcase chooses a small set of controls over the existing typed
opacity, shade and clip providers. The HLD does not set control labels,
scope, defaults or colormap. Reuse `OpacityPreset::Flat` and `Ramp`, the
existing `PresetId::Stops` table and the continuous grayscale baseline,
and give each staged control one committed value per 3D cell. Control state
is independent of source voxel values and MPR windows.

## Problem and reproducer

At S50 base `07c01219`, `RenderGraph::set_opacity`, `set_shade` and
`set_clip_planes` accept controls on a bound ray. The showcase has no
route to these APIs. After F-255, open an admitted GPU volume in the 3D
cell. Prior to this story, the actual camera renders a grayscale composite,
but opacity, shade and clipping cannot be changed through the page. The
current ray shader has no colour transfer binding. The existing
`ColourLut::preset(PresetId, PhotometricInterpretation)` provides the
bytes for the colour preset and the existing WGSL `table_index` addresses
them after VOI.

## Scope, API and compatibility

- Add a **3D appearance** control group in the current 3D cell, keyed by
  `data-volume-appearance`. Separate labelled selectors choose opacity
  (Flat or Ramp) and colour (Grayscale or RGB Stops). Numeric ambient and
  diffuse inputs are each finite in `[0,1]`. Default is Flat, Grayscale,
  ambient 1, diffuse 0 and empty clipping, matching F-255's initial draw.
- A volume cell can hold up to six independently removable clip planes.
  Each plane has a point in patient LPS mm and a finite nonzero patient
  normal. Present the point and normal fields and an at-volume-centre
  reset supplied by the worker's admitted volume facts. Changing the
  kept half-space negates the normal. Pass planes to
  `RenderGraph::set_clip_planes` through the existing
  `ClipPlane { origin_mm, normal }` contract. The GPU keeps centres exactly
  on a plane and clips away centres on its negative side.
- Add a dedicated internal `rayAppearance` message. It uses the bound
  cell's generation and source residency, with one tagged change
  `opacity`, `colour`, `shade`, `clip` or `reset`. Use exact
  own-key validation in `volume-worker.js`. The JS layer transfers
  finite scalar control input to the wasm export and consumes the
  applied facts. The pipeline changes only the existing appearance
  uniforms plus one preallocated colour preset uniform.
- The volume worker constructs `OpacityTable::preset`,
  `ShadeWeights::from_weights` and a bounded `ClipPlane` slice, and
  applies them via the landed graph API. Reuse `ColourLut::preset` for
  Stops. Prepare one 1 KiB uniform of 256 packed RGBA8 entries aligned to
  64 vectors of four u32 words and a grayscale/Stops mode flag. Index
  it through the same display-stage `table_index` used by opacity.
  Grayscale takes the existing continuous value directly, so the
  default camera output does not acquire colour quantization. This
  viewer change neither alters the existing palette/ICC routes nor
  introduces a second transfer function for the same preset.
- A reset, generation change, recovery or failed presentation uses the
  complete appearance set. Validate all of a change before the first
  write. A reset commits all defaults together only after a matching
  successful draw. Distinguish expected admission failures from an
  invalidated surface. If a failed draw has staged GPU values, reapply
  the last committed uniform set before any later frame may present.
  Preserve F-255's document, camera and volume ownership rules.
- Opacity and appearance changes only apply to the 3D ray. Returning to
  MPR or stack keeps its existing controls and separate window state.
  A new residency starts with defaults. Existing 3D cells unaffected
  by the command retain their own states.

## Independent numerical witnesses

Use an admitted 2-by-2-by-2 synthetic volume, identity IOP and 1 mm
spacing, one ray with values 0 then 200 from the near end. The HLD §18.2
LINEAR_EXACT window with centre 127.5 and width 255 maps those samples
to 0 and 200. Flat opacity yields `C=50/255`, `A=0.75`. Ramp has
`a0=0`, `a1=200/255`, giving `C=(200/255)^2`, `A=200/255`.
Changing shade to ambient 0.5 and diffuse 0 halves RGB at fixed alpha.
For a separate nonzero gradient case, the stored samples of a white
middle voxel's near and far neighbours are 100 and 0 as the camera sees
along +z. Central difference is -50 per mm in z, and a unit light
pointing toward -z gives one at the diffuse dot product. An otherwise
identical reversed patient ray gives zero contribution from diffuse.
Hold opacity fixed to demonstrate shading never multiplies alpha.

For coloured output give the visible sample display index 128 after
its VOI transform. Stops uses red at index 128 and flat opacity of 0.5
yields premultiplied `(0.5,0,0,0.5)` for a single resident white-box
ray sample. Choose a different stored value that maps to 128 to reject
lookup before VOI. For clip geometry use IOP row `(0,1,0)`, column
`(0,0,1)`, spacing `2\0.5`, patient origin `(10,20,30)` and a plane
with positive patient y normal through `(10,20.5,30)`. Column 0 is
discarded, column 1 remains exactly on the plane and column 2 remains
on the positive side. Certify actual pixels and alpha. The geometry
cites PS3.3 C.7.6.2.1.1 and the clip equation is the landed F-062
boundary. Numeric tolerances are the standing shader/readback policy.

## Consumer and provider map

| Entry point | Provider | Policy and visible result |
|-------------|----------|---------------------------|
| Opacity and colour inputs | `OpacityTable` and `ColourLut` | Post-VOI table index. Grayscale keeps continuous baseline |
| Shade sliders | `ShadeWeights` and the existing central difference shader | Range checked before writing. Changes RGB, preserves transfer alpha |
| Clip edit, add, remove and reset | `ClipPlane`, `set_clip_planes`, patient-space cell geometry | At most six half-spaces. Point in mm. Boundary remains included |
| Recovery and resize | F-255 ray ownership and render graph | Valid accepted appearance restored per cell and source |

## State transitions and recovery

| Start and event | Committed result | Refusal and preserved state |
|-----------------|------------------|-----------------------------|
| 3D row is live, change one control | Existing camera and current bricks present a newly shaded ray | Invalid options preserve prior controls, graph uniforms and pixels |
| Request repeats the same accepted values | Applied state stays at the same generation with no extra upload or submit | Stale generation, unbound route and unsupported tier still validate and refuse |
| Graphics refuses after staging | No DOM commit and old appearance is restored before next encode | Retry keeps the prior usable settings and can complete once |
| View switches or resizes while pending | Only matching applied identity becomes visible | Change for a retired residency is dropped |
| Reset or recovery | Reset atomically restores defaults. Recovery reapplies the last accepted settings when the same source is admitted | A failed recovery never relabels old pixels with new controls |

The volume worker holds committed control state for only the live 3D
generation. The GPU setters reuse buffers prepared at bind. Implement
colour byte packing and clip normalization outside the render loop. The
draw report is the commit point and the DOM displays applied state from
that report. The existing one-submit graph owns presentation.

## Numbered acceptance inventory

| ID | Trigger and expected result | Permanent observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-----------------------|-------------------------------|-------|
| AC1 | Switch opacity and then colour in a real canonical 3D cell. The independently derived colour/alpha values change only on the intended axes | `volume-ray.mjs` case `appearanceTransfer` and live `raycast.rs` pixel readbacks | Text-only setting, colour lookup before window or opacity quantized by colour | Integrated browser and GPU |
| AC2 | Set shade, change the orientation of a nonconstant voxel gradient, then reset and repeat an equal command | Browser `appearanceShade` and a GPU fixture with separate alpha, write/upload and submit counters | Multiplying alpha by shade, camera light facing the wrong direction, or resending equal uniforms | GPU and integrated browser |
| AC3 | Add and flip the patient-plane clip, preserve its boundary, then refuse a nonfinite, seven-plane or zero-normal request | Browser `appearanceClipRefusal` and rotated anisotropic GPU fixture | Index-space clipping, off-by-one boundary, partial state replacement | Integrated browser and GPU |
| AC4 | Valid draw, appearance refusal, window change, valid appearance retry, then switch sources before its repeat. Check a resize and device recovery with prior appearance | Browser `appearanceLifecycle` and existing volume-worker recovery selectors | Updating controls before rendering, reusing wrong residency, or replaying default on recovery | Integrated |
| AC5 | Existing stack, MPR, colour, window and 3D default results remain stable | Current focused suites and the previous F-255 fixture | Quantized grayscale or misplaced uniform changes | Integration |
| AC6 | WebGPU and WebGL2 production paths run the accepted controls. Tier C names ray unavailability without altering the previous mode | GPU instrumentation matching F-255 and forced Tier C browser | Missing adapter counted as success or CPU fallback | Integrated and equipped host |
| AC7 | More, use and README identify the actual controls and constraints | Standing inventory and browser navigation | Library APIs presented as viewer coverage | Integrated |
| AC8 | One appearance change updates its uniform and at most one graph submit per frame. No brick reupload and no allocation inside tick | Existing graph resource counters, extended through the real ray worker and release timing observer | Control edits forcing resource rebuilds | Integrated and external timing |

## Approach, dependencies and write ownership

F-255 owns the first browser ray, signed/unsigned shader setup and row
lifecycle. F-060, F-061 and F-062 are completed foundations. Keep the same
production ray and share the graph's uniform operations. Write ownership
covers `ocelli-render/src/graph.rs`, `shaders/raycast.wgsl`,
`ocelli-wasm/src/volume.rs`, `volume-worker.js`, `page.html`, the ray
browser and GPU suites, and the user-facing docs. GPU sessions are
exclusive during live-adapter observations.

## Verification and evidence reuse

Run the existing ray, opacity, shade and clip tests. Add the permanent
GPU fixture in `ocelli-render/tests/raycast.rs` and new selectors in
F-255's `examples/folder-viewer/tests/browser/volume-ray.mjs`. Run the
wasm boundary suite and the release viewer chain in
`bin/ocelli.sh gate viewer-browser`. Use the F-255 release timing setup
with matched posts and applied draw replies, warmed one-control
changes per sample, the same fixture and independently observed tier.
Report per-tier elapsed observations without inventing a budget.
Final evidence keys the exact staged tree including completion metadata.

## Boundary and tier

- wasm-bindgen: only `ocelli-wasm`.
- Pixels remain on the worker's rendered surface. Facts report choices
  and applied identity.
- Render-loop allocation: none. Uniforms and fixed-capacity plane state
  are sized when the ray row is created.
- unsafe: none.
- Tier A: supported appearance controls on the WebGPU ray.
- Tier B: the same controls on the admitted fragment and surface.
- Tier C: the 3D controls are unavailable, following F-255 and D-07.

## Tests, parity and LLD

Fixtures cover DICOM geometry, VOI processing, colour and premultiplied
alpha separately from DOM facts. The canonical viewer browser suite
covers actual workflow and pending-source cancellation. Appendix B's
`VOLUME_3D` capability is the entry point. The More row records the
measured control and tier coverage without generalizing to arbitrary
reference transfer functions. Update `docs/lld/render-graph.md`,
`docs/lld/viewport.md`, `docs/lld/feature-availability.md`,
`examples/folder-viewer/src/more.html`, `use.html` and README.

## Deviations

None. Tier C follows D-07 and the F-255 availability contract.

## Open questions

None. F-255 defines continuous orthographic camera and recovery behavior.
The appearance cases retain independent pixel and adapter evidence.
