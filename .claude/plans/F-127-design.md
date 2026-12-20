# F-127, End-to-end viewer filtering with denoise, smooth, sharpen and gradient

**Status**: approved
**Epic ref**: E31.3
**Sprint**: S58
**Estimate**: 10w

## Normative source, transcribed

26-differentiating-capabilities.md section 31

```text
// ocelli-compute/src/lib.rs
pub trait Kernel {
    fn tier(&self) -> Tier; // A = WebGPU only, B = has fallback
    fn workgroup(&self, caps: &Caps) -> [u32; 3];
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
}
```

```text
- **Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.

- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.

- **Workgroup sizes come from \`Caps\`**, never hardcoded. A hardcoded 256 is a portability bug waiting for a device that reports less.

- **Buffer pools by size class**, no per-dispatch allocation — the same discipline as §20.

- **Results stay resident on the GPU** wherever the consumer is the renderer. A segmentation mask should never round-trip through JavaScript to be drawn.

Initial kernel set: region growing and interactive segmentation, denoise and gradient filtering, per-frame histogram and ROI statistics, full-resolution MPR and oblique resampling, and registration refinement.
```

03-architecture-and-crates.md section 4

```text
| ocelli-compute | WGSL compute kernels - segmentation, filtering, statistics, resampling. Shares the renderer's device. | yes | yes |
```

05-rendering.md section 7

```text
- **Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.

- **Volume rendering runs on both tiers**, because a 3D-texture ray-cast in a fragment shader is tier-B legal. Anything wanting compute — GPU segmentation, histogram passes, compute-based resampling — is tier A only and must degrade, not fail.
```

23-performance-rules.md section 26

```text
- No allocation in the render loop.

- One queue.submit() per frame.

- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

15-lut-chain.md sections 18.2 and 18.3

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

```text
| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |
```

14-the-boundary-in-code.md sections 17.1 and 17.3, unchanged

```text
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
```

```text
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

13-core-types.md, sections 16 and 16.1

```text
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

```text
// ocelli-core/src/value.rs
#[derive(Clone, Copy, Debug)] pub struct Stored(pub f32); // raw from pixel data
#[derive(Clone, Copy, Debug)] pub struct Modality(pub f32); // after rescale; HU for CT
#[derive(Clone, Copy, Debug)] pub struct Display(pub f32); // after VOI, in [ymin, ymax]
```

21-worker-protocol.md section 24

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
// Always transfer, never copy:
// worker.postMessage(msg, [msg.buffer]);
```

## What the specification does not cover

D-13 corrects the quoted LINEAR_EXACT lower boundary to zero. Reuse the
existing chain. Section 31 names filters but leaves the signal domain,
neighbourhood, strength, rounding, viewer modes and lifetime to this plan.

## Problem and reproducer

At 049befd9 open a synthetic local CT stack with npm run dev. Image
has no filter control and View has no adjustment. A smooth request on
a centre impulse of 160 surrounded by zero should draw 40 at its centre.
The current preview draws 160. F-125 provides dispatch and scratch only.

## Scope, API and compatibility

Local and remote DICOMweb monochrome stacks, Nearest single-image view. Filter the source grid
after the existing window, presentation and user invert, before zoom.
Keep stored samples, measurements, segmentation inputs and DICOM exports
unchanged. Off by default. Display one filter at a time. Keep the choice
per viewport through slice, window and sidebar changes. Clear on series
replacement. Indicate filtering on the image. Off redraws the current
view from original data. No stacks of filters, volume convolution or
external parity claim.

Use 3 by 3 samples. Substitute the centre for out-of-image, padding or
covered neighbours. Preserve excluded centres exactly. Read immutable
source words, low byte grey, bit 8 excluded. Denoise takes the median.
Smooth uses outer product [1,2,1] twice divided by 16. Sharpen uses
twice centre minus rounded Smooth, saturated to a byte. Gradient uses
Sobel absolute horizontal plus absolute vertical response divided by 4
and saturated. Round nonnegative quotients half up. Blend that byte
with original by strength 25, 50, 75 or 100 percent, default 100,
again half up. Off bypasses the entire operation.

Expose FilterKind and Filter with checked strength, filter_cpu(size:
[u32, 2], input: &[u32], output: &mut [u32], filter: Filter) returning
Result<(), FilterError> and FilterKernel::new(&GpuContext) with
encode(&mut ComputeCtx, size, input, filter) returning a borrowed
pooled buffer or typed error. Input and output each have width times
height words. Output values are display bytes in u32. Native /preview
accepts optional X-Ocelli-Filter with a lowercase name and strength
separated by a colon. Reject unknown, duplicate or malformed values.
Absence retains the original path. Echo the applied setting for validation.

## Consumer and provider map

| Consumer | Provider | Policy | Observation |
|---|---|---|---|
| Image and View | page.html, pumpMain and fetchGrey | Active viewport, committed setting and pending choice | Selected control, strength and painted canvas |
| Body and held previews | serve.rs, preview.rs, value.rs | Existing chain and stored padding range, protect final mask hits | Same reply bytes and source dimensions |
| Kernel callers | ocelli-compute, F-125 ComputeCtx and pool | Caps and checked dimensions, CPU fallback | Device buffer or exact byte words |
| Prefetch, window trials, reset and cache | cacheKey and requestGrey | Same effective setting as draw | No cross-setting reuse |
| Thumbnails, measurements and editor | Existing unfiltered providers | No filter command | Original signal |
| Remote stack | decode-worker.js, render-worker.js, setCpuFilter and CpuRaster | Source texels, before placement, per-owner setting | OffscreenCanvas publication |
| Linear, tiles, segmentation composites, colour, video, waveform, volume and incompatible view modes | Page eligibility and server validation | Named unavailability | No silent substitution |

## State transitions and invariants

| From | Action | Result | Refusal |
|---|---|---|---|
| Off or filtered | Choose or adjust | Trial, commit only with current successful paint | Keep prior pixels and choice, show reason |
| Pending | Later setting, Off, scroll or replacement | Supersede old request, check current source and generation | Late success or failure has no effect |
| Settled | Repeat, change window, resize or switch tabs | Revalidate, reuse only same key, keep filter across tabs | Retry after refused change |
| Filtered | Off | Original at current frame and window | Never label a filtered frame Off |

## Ownership, commit and recovery

The cell owns load generation, current image, frame, window choice,
inversion, mask, interpolation, target, segmentation revision and filter
intent. Validate eligibility before cache lookup. Include effective filter
and strength in preview identity. Validate the reply before adoption.
Keep committed controls on request failure. Pending intent needs its
own identity even on A to B to A. Invalidate when the source retires.
Native workspace owns bounded scratch at source dimensions. Reject
overflow and unsupported combinations before publishing any output.
Validate before writing. GPU pipeline belongs to one live renderer,
with separate logical source and result bindings in one leased frame.
Release after caller submission, discard on failure, rebuild after loss.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong implementation rejected | Stage and owner |
|---|---|---|---|---|
| AC1 | Constant 80, one pixel, isolated 160 and ramp 0,40,80 across repeated rows | Hand fixtures in tests/filter.rs, centre impulse gives 0,40,255,0 in listed order, ramp centre gradient 80 | Box blur, wrong scale, in-place filtering | Rust author |
| AC2 | Non-square borders, excluded centre and neighbours, half ties and partial strength | Literal grids, bad sizes and words preserve output, valid retry | Wrap, padding halo, truncation | Rust author |
| AC3 | All four kernels on physical Metal, distinct inputs on reused bank, invalid dimensions and insufficient pool | tests/gpu.rs reads logical words after caller submission, B and C route tests | CPU substitute, stale tail or wrong dispatch | Equipped Mac author |
| AC4 | HTTP synthetic CT, held and posted, padded sample and window change, absent and invalid headers | Exact grey bytes, typed refusal then retry | Wrong signal domain or poisoned held frame | Native author |
| AC5 | Release viewer, Image and View, pointer and keyboard for all four, change strength, tabs and Off | window.mjs reads actual RGBA against literal synthetic expectations | Cosmetic control, old cache or compounded filter | Mac Chrome author |
| AC6 | Delay preview across newer selection, slice and Off, fail trial then retry, change cell | Browser asserts visible current pixels and selected setting after release | Late paint or leaked choice | Mac Chrome author |
| AC7 | Unsupported route and repeated choice, workflow matrix and receipt | Named refusal, unchanged prior frame, validated window/default case | Unsupported tier claim or false completion | Integration and independent reviewer |
| AC8 | DICOMweb monochrome, cold frame, filtered frame change and resident return, adjustment and Off | remote-display.mjs on release modules, physical canvas RGBA and current frame, plus real export validation | Only filtering local views, stale resident bytes or changed measurement input | Mac Chrome author |

## Approach

Start with independent CPU fixtures and a failing native HTTP control.
Use fixed neighbourhood storage in Rust and WGSL. Use F-125 dispatch
and pooled buffers like RegionGrow, without an extra device or submit.
Reuse monochrome_chain and the native preview mask and padding providers.
Keep computation out of JavaScript. Reuse the preview pump and its
stale-response checks. Extend the window browser suite and case receipts.

Place shared CPU neighbourhood arithmetic in ocelli-render, re-export
through ocelli-compute to avoid a dependency cycle. CpuRaster reads
the nearest source neighbourhood through its existing shade provider
with fixed stack storage. Bypass the unfiltered expansion shortcut.
Both viewers use the same operations. Keep display mask hits intact.

Send an optional filter code on the existing generation and intent
checked frame commands envelope. Use setCpuFilter(code: number) in
ocelli-wasm, zero Off, otherwise kind 1 through 4 in the high byte
and strength in the low byte. Reject invalid values and incompatible
interpolation before mutation. Invalidate on change, replay on new and
resident frames. Only acknowledge current owner and published frame.
Clear on source retirement. Remote samples already contain modality
values. Use a decode-side eligibility fact from the staged padding
reader. Name filtering unavailable for declared or unreadable remote
padding to avoid guessing stored membership after a lossy transform.
No change to the packed command layout, event stride or sample wire.

## Dependencies, write ownership and resources

F-125 done. Serial wave owns ocelli-compute, its shader and tests,
ocelli-render CPU raster, ocelli-wasm decode, session and canvas,
folder-viewer workers, preview, server, page and tests, browser workflow inventory,
guides, LLD and sprint ledgers. Serialize GPU, browser and oracle runs.

## Verification and evidence reuse

Use bin/ocelli.sh check, test and clippy for ocelli-compute and
ocelli-folder-viewer. Run cargo check -p ocelli-compute --target wasm32-unknown-unknown,
cargo test -p ocelli-compute --test gpu -- --ignored --test-threads=1,
npm run lint, npm run typecheck and npm test. Mutate the smooth weight,
require the impulse assertion to fail and restore. Build cargo build
--release -p ocelli-folder-viewer and run
node examples/folder-viewer/tests/browser/window.mjs and
node examples/folder-viewer/tests/browser/remote-display.mjs.
Check, test and lint ocelli-render and ocelli-wasm too. Run
wasm-pack build crates/ocelli-wasm --dev --target web --out-dir target/boundary-wasm,
npx vitest run --config vitest.boundary.config.ts and node packages/core/cpu-canvas.mjs.
Check generated declarations and setter refusal, repeat and retry with
the actual module. Rebuild release modules for the browser routes. Use the local
Apple M4 Max Mac, physical Metal and approved Chrome 159.0.8154.108.
Check actual pixels on generated data. Stage before risk gates including
wasm, oracle, pins, unsafe, bindgen, backlog, deviations and prose.
Recheck the final metadata tree with feature floor and corpus, then
bin/ocelli.sh gate --sprint after completion with OCELLI_F262_EQUIPPED=1
and OCELLI_F262_CHROME_VERSION=159.0.8154.108. Require all current
comparison views against cornerstone3D 5.8.2. Invalidate on tree change.
No tolerance changes, timing claims or Windows observation.

## Boundary and tier

- wasm-bindgen only in ocelli-wasm. No unsafe, pixel transfer over the wasm boundary or render-loop allocation.
- Tier A uses a WGSL kernel on the renderer device, resident result.
- Tier B uses CPU fallback without WebGL compute.
- Tier C uses the same CPU kernel, including local Rust preview and remote Wasm.
- The local HTTP preview keeps its existing display format. The browser observation covers those CPU paths only.

## Tests

| Category | Scope | Location |
|---|---|---|
| Fixture | PS3.3 C.11.2.1.2 display input and C.7.5.1.1.2 padding, local filter policy | compute tests and native preview |
| Unit | Validation and routing | compute and viewer |
| GPU | Pooled device execution | ocelli-compute/tests/gpu.rs |
| Browser | Visible controls and stale results | folder-viewer/tests/browser/window.mjs and remote-display.mjs |

## Parity surface covered

Appendix B has no filter row. Exercise the existing STACK viewport
and window controls. No added tool count or reference filter parity.

## Deviations

Existing D-04, D-07, D-10, D-11, D-13, D-27, D-33, D-34 and D-40 apply. None added.

## LLD impact

Update gpu-ownership.md, public-api.md, feature-availability.md, viewport.md and the index.

## User-facing documentation impact

Update README.md, use.html and more.html with controls, pixel domain,
supported modes and fallback. Bind the capability row to workflows.json.

## Open questions

In the S58 design round on 2026-12-20 the operator chose display-only
filtering and the proposed algorithms and strength control (AC1 to AC5).
The operator also selected remote DICOMweb stack viewing alongside
local stacks (AC4 to AC8). Linear and tiled viewing were a separate
option. No open decisions.
