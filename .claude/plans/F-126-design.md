# F-126, Region growing and interactive segmentation kernels

**Status**: approved
**Epic ref**: E31.2
**Sprint**: S57
**Estimate**: 12w

## Normative source, transcribed

26-differentiating-capabilities.md, section 31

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

03-architecture-and-crates.md, section 4

```text
| ocelli-compute | WGSL compute kernels - segmentation, filtering, statistics, resampling. Shares the renderer's device. | yes | yes |
```

05-rendering.md, section 7

```text
- **Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.

- **Volume rendering runs on both tiers**, because a 3D-texture ray-cast in a fragment shader is tier-B legal. Anything wanting compute — GPU segmentation, histogram passes, compute-based resampling — is tier A only and must degrade, not fail.
```

```text
- **One submit per frame.** The render graph tracks dirty viewports and issues a single submission across all of them, driven by requestAnimationFrame inside the render worker.
```

23-performance-rules.md, section 26

```text
- No allocation in the render loop.

- One queue.submit() per frame.

- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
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

14-the-boundary-in-code.md, sections 17.1 and 17.3, unchanged

```text
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
```

```text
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

15-lut-chain.md, sections 18.1 to 18.3, unchanged

```text
pub fn modality(sv: Stored, slope: f32, intercept: f32) -> Modality {
    Modality(sv.0 * slope + intercept)
}
```

```text
*If a Modality LUT Sequence is present it wins over slope and intercept. PET SUV is a separate path and needs the radiopharmaceutical sequence — do not fold it in here.*
```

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

## What the specification does not cover

Section 31 names the kernel family. It leaves the neighbourhood, threshold
units, label conflicts and interaction open. The editor uses
one click and an inclusive fixed range in the acquired frame's modality
units. It preserves F-264's local editor and its combined undo journal.
D-13 corrects the quoted lower-bound fixture to 0.000. Growth consumes
stage 1 only and changes no transform.

## Problem and reproducer

On acb3236b, open the local acquired stack in the folder viewer, choose
Segmentation and try to mark only the connected 40 HU island under the
pointer. Flood fill sees a continuous background label across the gap.
Threshold also paints the disconnected island inside the ROI. There is no
seeded intensity action in page.html or seg_edit.rs and no region kernel
in ocelli-compute. Exercise the missing action first through the existing
POST /seg-edit test harness and the tool selector.

## Scope, API and compatibility

Rust contract in ocelli-compute, with x varying fastest and a
depth of one for a single slice.

```rust
pub struct Region { pub size: [u32; 3], pub seed: [u32; 3] }
pub fn grow_cpu(region: Region, eligible: &[u32], mask: &mut [u32],
                queue: &mut [u32]) -> Result<(), GrowError>
pub fn classify(values: &[f64], valid: &[bool], labels: &[u16],
                segment: u16, range: [f64; 2], out: &mut [u32]) -> Result<(), GrowError>
impl RegionGrow {
    pub fn new(gpu: &GpuContext) -> Result<Self, GrowError>
    pub fn encode<'a>(&self, ctx: &mut ComputeCtx<'a>, region: Region,
                      eligible: &[u32]) -> Result<&'a wgpu::Buffer, GrowError>
}
```

Use one u32 per voxel for eligibility and a binary 0/1 output. Reject
mismatched lengths, zero or overflowing extents, invalid seed coordinates,
invalid ranges and non-finite unmasked samples. A seed outside the admitted
set refuses by name. A seed on the active segment may extend it. All
face-connected eligible voxels count as covered. Only changed labels enter
the edit delta. The approved policy treats another segment as a barrier.

Add a Grow region choice in the Segmentation tab. Reuse segment and
threshold controls (initially 0 to 100), and a scope choice defaulting to
the displayed slice. Send one action per completed gesture on the existing
native edit route with kind region-grow, point, start, end, segment and
scope (slice or stack). Retain the existing envelope and reply. Use the
same Fit restrictions, source registration and history as acquired edits.
No change to WASM exports, model prompts, remote or MPR editing, SEG
encoding, display arithmetic, or existing tool semantics.

## Consumer and provider map

| Consumer | Provider | Policy | Observable output |
|---|---|---|---|
| Segmentation tab | page.html and POST /seg-edit | Capture one point, range and scope against current generation and revision | Counts, refusal or refreshed overlay |
| Native editor | seg_edit.rs IndexMap, coordinate and sorted sources | Round to nearest index as for flood fill. Stack needs aligned uniform planes and identical specified units | Seed in acquired grid |
| Growth and existing ROI tools | serve.rs scalar provider, value.rs, ocelli-pixel | Evaluate padding in stored space and use each frame's own modality transform. Keep ROI on one frame | Validity and f64 values before VOI |
| Native CPU editor and GPU caller | classify | Compare thresholds at f64 precision once, including both limits | Identical eligibility for both kernels |
| Compute caller | F-125 dispatch_route, ComputeFrame, checked dispatch | GPU for capable A, CPU traversal for downlevel and CPU | Exact seed component |
| Preview, undo, redo and SEG export | F-264 candidate, runs_between and commit | Apply active nonzero u16 label only inside component | One revision and undo step per change |

## State transitions and invariants

| Starting state | Event | Result | Refusal and preserved state |
|---|---|---|---|
| Fresh or edited | Valid seed | Stage candidate and commit one delta | Any failure drops candidate and keeps source, labels and history |
| Edited | Repeat with a new token | Covered count, zero changes on unchanged component | No added undo step |
| Last receipt | Exact replay | Return duplicate receipt | Changed body with same token or older revision refuses |
| Pending | Another gesture, source retirement or late reply | Preserve single-flight controls, invalidate obsolete session, check ownership before publishing | No stale preview, history or revision change |
| Committed | Undo then redo | Restore all affected slices together then reapply | Failed grow preserves redo |

## Ownership, commit and recovery

The native editor serializes changes and checks page, series, generation,
revision, token and live files. Keep the current preview until acceptance.
Charge candidate grids, scalar arrays, eligibility, queue, mask and runs
against the editor's working-set budget. Reuse per-plane scalar space for
stack classification. A failure on a later slice cannot commit a prefix.

GPU work borrows the renderer device and an F-125 bank. Bind only logical
bytes and initialize even reused storage. Keep buffers alive through the
caller's submission. A lost device or exhausted bank refuses the request.
Rebuild on replacement and reject stale pipeline use. The GPU result stays
available on the encoder for downstream use. Only the equipped test reads
back to compare. F-264's native CPU consumer keeps its labelmap in Rust.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Stage and owner |
|---|---|---|---|---|
| AC1 | Seed (0,0), stored rows 10 11 30 / 30 10 30 / 10 30 11, slope 2, intercept 0 and range 20 to 22 select indices 0,1,4 | Literal row-major mask, also vary padding and one bound | Unconnected threshold, diagonals, comparing stored samples | Rust fixture, implementer |
| AC2 | Depth one and several, face neighbour across z, corner-only island, long winding path, one voxel and row edges | Literal masks plus larger cross-workgroup controls | Row wrap, plane wrap, fixed iteration cutoff | Rust and equipped GPU |
| AC3 | Active segment bridge and foreign label in a narrow corridor, padded seed, inverted range, malformed lengths, exhausted budget | Exact mask or typed refusal with preserved prior output and valid retry | Overwrite, crossing a barrier, partial writes | Rust and editor integration |
| AC4 | Run distinct seeds through reused storage, consume mask after checked dispatch and caller submit, then exercise invalid capacity and device lifetime | tests/gpu.rs on physical Tier A, check every u32 and fallback selection for B and C separately | Stale bank, wrong dispatch dimensions, CPU-only evidence | Equipped Mac, implementer |
| AC5 | Transformed click on synthetic acquired data with per-frame rescale, aligned and misaligned stacks, incompatible units | Native /seg-edit tests, read back exact labels through the editor and verify refusal on later slice | Wrong plane, wrong units, partial stack edit | Native integration |
| AC6 | Grow, duplicate, no-op, undo, refused grow, redo, subsequent brush, stale token and stale revision | Assert counts, revisions, label contents and undo order | Double commit or late overwrite | Native integration |
| AC7 | Choose tool, click seed, see only expected component, undo and redo, hold request across source replacement and a newer edit | segmentation.mjs --editing on release viewer, inspect actual canvas and history after delayed response | Dead control, stale response, matching counts with wrong pixels | Browser, implementer |
| AC8 | Updated matrix, real case receipt, focused checks and cross-target compilation | Workflow checks and wasm32 check alongside feature and sprint gates | Claiming GPU canvas coverage from CPU edits | Integrator and independent reviewer |

## Approach

In page.html capture the scope with segToolParameters at pointer down.
Use endSegGesture and runSegEdit for cancellation and ordering. Keep the
segEditJob lock while the edit is pending. Delay the network reply after
the native commit, replace the source, edit the new source, then release
the old reply. Check the new canvas, revision and undo target. Separately
deliver a request with an obsolete revision after a newer edit has landed.
These cases exercise the page and native commit checks independently.

Write synthetic fixtures first. CPU breadth-first traversal marks before
enqueue. For GPU connectivity use a decreasing forest of atomic parent
indices, joining eligible face neighbours and retrying contested root
links. A separate pass marks membership by comparing final roots to the
seed root. Keep background separate from index zero. Use checked device
limits for workgroups and dispatch extent. No fixed number of propagation
steps, per-voxel host interaction or second floating point threshold in
WGSL. Test against independent masks before comparing backends.

## Dependencies, write ownership and resources

F-125 is done. F-264 supplies the existing native editor. One serial wave
owns the compute crate and shader, viewer manifest and lockfile, native
editor, page, tests, browser workflow and receipts, guides, LLD and sprint
ledgers. Keep shader, GPU and browser checks exclusive. F-131 retains its
broader fallback audit.

## Verification and evidence reuse

Run bin/ocelli.sh check, test and clippy for ocelli-compute and ocelli-folder-viewer,
cargo check -p ocelli-compute --target wasm32-unknown-unknown and
cargo test -p ocelli-compute --test gpu -- --ignored --test-threads=1.
Run npm run lint and npm run typecheck, and on staged changes run
`bin/ocelli.sh gate bindgen pins unsafe wasm oracle backlog deviations prose`.
Build with `cargo build --release -p ocelli-folder-viewer` and run
`OCELLI_SEG_VIEWER=target/release/ocelli-folder-viewer node examples/folder-viewer/tests/browser/segmentation.mjs --editing`.
Extend the segmentation/editing invocation and its case verifier with
an independent growth witness. Check the matching workflows.json entry,
scope-policy.json and More leaf. Mutate a threshold
comparison, confirm the fixture fails for the expected mask and restore.
Stage the complete feature including metadata, invalidate and verify floor
plus corpus. After completion run bin/ocelli.sh gate --sprint on this
arm64 Mac with OCELLI_F262_EQUIPPED=1 and approved Chrome
159.0.8154.108, including the current all-view comparison against
cornerstone3D 5.8.2. Repeat evidence on any changed tree. No tolerance,
baseline, performance or external segmentation parity claim.

## Boundary and tier

- No new wasm-bindgen use, unsafe code or render-loop allocation.
- Commands and counts only for growth. No pixels or mask cross into JS.
- Tier A uses WGSL on the shared compute-capable device.
- Tier B uses the CPU kernel. No WebGL compute.
- Tier C uses the same CPU kernel, including the local acquired editor.
- Browser display evidence belongs to the tested canvas tier only.

## Tests

| Category | What it proves | Where |
|---|---|---|
| Fixture | Hand-derived modality and grid masks, PS3.3 C.11.1 and C.7.6.2.1.1. Connectivity is local policy | ocelli-compute/tests and viewer segmentation tests |
| Unit | Limits, routing, validation and preserved outputs | ocelli-compute |
| Equipped | Production kernels and pooled storage on the renderer device | ocelli-compute/tests/gpu.rs |
| Browser | Segmentation control, stale work and presented pixels | folder-viewer/tests/browser/segmentation.mjs |

## Parity surface covered

Appendix B names Tool classes and Segmentation representations. Exercise
the labelmap only. No new incumbent tool count, contour or surface claim.

## Deviations

Existing D-04, D-07, D-08, D-10, D-11, D-13, D-27 and D-33 apply. None added.

## LLD impact

Update gpu-ownership.md, public-api.md, feature-availability.md and the LLD index.

## User-facing documentation impact

Describe the workflow, limits and tier evidence in README.md and the
viewer's use.html and more.html. Bind workflows.json to browser evidence.

## Open questions

None. In the S57 design round on 2026-12-20 the operator chose the
displayed slice by default with four neighbours and an explicit aligned
stack option with six neighbours (AC1, AC2, AC5, AC7). Other labels
block growth and are preserved. Eligible active labels are traversable
(AC3, AC6, AC7).
