# F-130, Registration refinement kernels

**Status**: approved
**Epic ref**: E31.6
**Sprint**: S61
**Estimate**: 10w

## Normative source, transcribed

[HLD §31](../../docs/hld/26-differentiating-capabilities.md#31-the-compute-subsystem).

```text
// ocelli-compute/src/lib.rs
pub trait Kernel {
    fn tier(&self) -> Tier; // A = WebGPU only, B = has fallback
    fn workgroup(&self, caps: &Caps) -> [u32; 3];
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
}
```

The following lines are quoted from §31.

```text
- **Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.
- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.
- **Workgroup sizes come from `Caps`**, never hardcoded. A hardcoded 256 is a portability bug waiting for a device that reports less.
- **Buffer pools by size class**, no per-dispatch allocation — the same discipline as §20.
- **Results stay resident on the GPU** wherever the consumer is the renderer. A segmentation mask should never round-trip through JavaScript to be drawn.

Initial kernel set: region growing and interactive segmentation, denoise and gradient filtering, per-frame histogram and ROI statistics, full-resolution MPR and oblique resampling, and registration refinement.
```

[HLD decision D9](../../docs/hld/11-decision-log.md).

```text
| D9 | Integrate itk-wasm / elastix | Write registration in Rust | Avoids 20–35 engineer-months of unvalidated code |
```

[HLD §16](../../docs/hld/13-core-types.md#16-core-types-coordinate-spaces).

```text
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
```

```text
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
    pub fn then<C>(&self, next: &Transform<B, C>) -> Transform<A, C> { /* ... */ }
}
```

## What the specification does not cover

Section 31 names refinement. The transform class, image similarity measure,
local search, support region, and consumer integration are project design
decisions. [DICOM PS3.3 C.7.6.2.1.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.2.html#sect_C.7.6.2.1.1)
defines the patient-space sample centers. It gives the first voxel center as
Image Position (Patient), with each column and row increment along its own
orientation direction and spacing. [DICOM PS3.3 C.20.2.1.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.20.2.html#sect_C.20.2.1.1)
defines the source-to-registered affine convention for Spatial Registration
objects. This design's sampling map goes from the fixed frame to the moving
frame. The map must be inverted when exporting a moving-source to fixed-target
registration. Export is a separate operation.

## Problem and reproducer

`ocelli-compute` has display filtering, region growing, frequency analysis,
and reslicing. A Rust caller with an approximate fixed-to-moving registration
cannot score nearby translations on the shared device. The viewer's current
Fusion workflow samples a shared Frame of Reference directly. It provides no
registration estimate for this kernel to refine.

The synthetic fixture starts with fixed and moving index-to-patient maps,
distinct origins, anisotropic steps and a nonidentity seed. The expected
correction is a literal signed millimetre displacement. Its moving-grid
coordinates include fractional values, so the expected score also distinguishes
trilinear interpolation from nearest-neighbour sampling.

Use fixed dimensions `[4, 3, 3]` and moving dimensions `[8, 9, 10]`.
The fixed voxel center at `(i,j,k)` is `(20-3j, -10+2i, 30+4k)` mm.
The seed sends `(x,y,z)` to `(y+20, -x+36, z+2)` mm. The moving origin
is `(4,4,8)` mm and its axis steps are `(2,4,8)` mm. Thus the seed samples
moving index `(3+i, 3+3j/4, 3+k/2)`. The moving field is
`M(u,v,w) = 7u + 11v + 13w + uv + 2vw + 3wu`, which trilinear interpolation
reproduces on the grid. Populate the fixed samples at matching index
`(3.5+i, 2.5+3j/4, 3.5+k/2)`. With steps `(1,2,4)` mm over
`[0,3) × [0,3) × [0,3)`, the 27 samples give seed score `438165/64`,
runner-up score `765/64`, and a unique zero at `(1,-2,4)` mm. At the
first point the fixed value is `160.5` and the seed samples `147`.

## Scope, API and compatibility

The proposed first delivery is a Rust compute API for a local translation
step about a supplied affine for scalar volumes in comparable modality units.
It retains the input affine linear part. A caller supplies each volume's
geometry, the fixed sampling box, and a positive patient-space step per axis.
The 27 candidates include the seed and one step either way on each axis.
The offset is added in moving patient space, in LPS millimetres, after the seed
map. Callers own the approximation, unit compatibility, region and step.

The Rust API shape is `RegistrationRefinement::new(&GpuContext)`,
`RegistrationRefinement::prepare(&GpuContext, RegistrationRequest<'_>)`
(async), and
`PreparedRegistration::encode(&mut ComputeCtx<'_>)`, with typed errors.
`RegistrationRequest` borrows each `RegistrationSource`, created on a named
renderer device before the caller fills its x-fastest `f32` storage. Each
source owns its dimensions and affine from voxel indices to patient space.
The explicit affine type `glam::DAffine3` bounds this API to affine maps. The request also holds a named fixed-to-moving
patient map, a half-open fixed index box and the three positive step lengths.
Prepared input and output bindings belong to that request. A result buffer
contains 27 scores for the common fixed sample count, with positive infinity
marking invalid candidates. An
explicit Rust result-selection API returns a signed correction or a named
refusal. The caller may compose the correction or discard it. There is no
new public JavaScript API, DICOM object import or export, cross-modality
metric, global search, or refinement of rotation, scale or deformation in
this option.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Rust registration caller | `ocelli-compute` preparation and encoded dispatch | Caller supplies comparable intensity units, fixed bounds and a seed. Geometry owns voxel centers and patient axes. | Explicit local correction or refusal |
| Equipped integration fixture | Same Rust entry points and renderer-owned device | Reads only the compact score record after submission | Individual scores and a literal expected correction |
| Existing viewer Compare and Fusion | Existing private volume worker and fusion renderer | Fusion uses its common-frame admission and current patient maps | Current controls and rendered plane |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Prepare | Live Tier A, compatible resources and finite geometry | A request with independent bindings and output | Invalid geometry, empty or oversized box, short buffer, or unsupported tier refuses before dispatch |
| Encode prepared request | Matching live `ComputeCtx` | One pass in the caller's encoder | A lost or different device refuses before commands reach the encoder |
| Select completed scores | Valid common support and unique improvement | Signed offset added after the seed map | Ties with the seed yield zero correction. A tied nonzero minimum with a worse seed returns ambiguous. Missing seed support returns unavailable. |
| Encode two prepared requests | Caller records both before submitting | Each request keeps its own parameters and scores | No shared mutable uniform or result slot can replace a pending request |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Input buffers | Rust caller | Original buffer resources and renderer device | Caller submits the encoder with the intended immutable inputs | A prepared request binds the original source storage. The caller keeps its contents stable and its buffer live through GPU execution. |
| Parameters and scores | Request preparation, outside frame encoding | Prepared request and original device | Commands execute in submission order. Only completed scores may be selected. | Encoding the same prepared request repeats the same computation. Distinct requests hold distinct buffers. |
| Incoming affine | Rust caller | Seed captured in the request | Caller explicitly applies a returned correction | Refusal leaves the seed and viewer state intact. |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|------------------------------|------------------------|
| AC1 | Seed and anisotropic, asymmetric volumes yield a unique nonzero correction in LPS mm | `registration_refines_in_moving_patient_space` reads results from physical Tier A with fixed numeric geometry, samples and expected offsets | Fixed/moving swap, backwards offset, spacing or direction error, incorrect affine composition, nearest-neighbour sampling | Feature GPU gate |
| AC2 | Candidates use the same fixed voxel centers. A candidate missing any pair is ineligible. Equal minima preserve the seed where it is among them. | Physical fixtures check full support, a point just outside the last center, constant intensity, and NaN and oversized samples. A separate result-selection test covers ties between improving offsets. | Edge clamping, smaller-overlap preference, arbitrary correction of a flat objective | Feature GPU gate and CPU tests |
| AC3 | Tier B, Tier C and Tier A with compute disabled refuse before allocation | `registration_route_refuses_without_compute` exercises existing renderer `Caps` and the route used before device setup | Attempting WebGL2 compute or silently changing the metric on an unsupported tier | Feature CPU tests |
| AC4 | Malformed layout or device mismatch refuses. A valid retry and two prepared requests in one submission return their own scores. | `registration_requests_keep_distinct_parameters` checks invalid source dimensions, region and step, a source and encoder from a different device, and retry on a physical adapter | Unchecked indexing, overwriting pending request parameters or publishing stale results | Feature GPU gate |
| AC5 | Same Rust API compiles in the shared wasm target | Compute crate wasm check with the WebGPU features selected by its manifest | A kernel API compiled only for native builds | Feature target check |

## Approach

Use the existing `ComputeCtx`, `Kernel` and `dispatch_route`. Build the pipeline
once on the renderer device. Prepare immutable request uniforms, storage
bindings and score storage before dispatch. Derive the workgroup width from
actual `Caps` and device limits. Dispatch one invocation per candidate, with an
explicit 4,096-voxel limit on the fixed sampling box. A candidate sums squared
residuals against trilinearly interpolated moving samples. Every candidate must
have the same full support. Check the source bits before float arithmetic and
refuse magnitudes above `2^55`, which bounds the `f32` squared sum for up to
4,096 samples under WGSL section 15.7.2. With the
same sample count, total squared residual and mean squared residual give the
same ranking. Use bounds checks before storage access and checked dimension
products on the host. Compute each candidate origin and its support over the
whole affine box in host `f64` before narrowing the admitted coordinates.
The shader clamps rounding at the boundary only for admitted candidates.
Use the renderer's device identity backed by its per-generation loss slot.
Device and buffer handles can carry equal native IDs across separate wgpu
instances, so source allocation captures the identity before publishing
its buffer. No renderer pixel readback
or JavaScript transfer is introduced. Native verification copies only the
score record for inspection.

## Dependencies, write ownership and resources

F-127 is complete. F-125 supplies checked scoped dispatch, and the existing
compute GPU target is already executed by the `gpu` gate. One serial wave in
`sprint/s61`. The kernel, shader, compute crate exports, dependency manifest
if needed, GPU and CPU tests, sprint ledgers, and affected LLD sections have
one writer. The physical GPU, browser, and oracle run serially.

## Verification and evidence reuse

Use `bin/ocelli.sh check ocelli-compute`, `bin/ocelli.sh test ocelli-compute`,
`bin/ocelli.sh cargo check -p ocelli-compute --target wasm32-unknown-unknown`,
and the existing ignored physical tests in `ocelli-compute/tests/gpu.rs`.
Use the equipped Apple Silicon Mac, its renderer-selected physical adapter,
local approved corpus and previously approved Chrome stable `159.0.8154.113`
for the sprint profile. An adapter identity and observed score readback are
required for the feature GPU proof. The final comparison remains the
repository's full pinned cornerstone3D 5.8.2 comparison. The synthetic
registration fixture provides independent kernel evidence, with no reference
registration case in that comparison. Final metadata or remediation changes
the staged tree and requires applicable verification and review again.

## Boundary and tier

- wasm-bindgen stays outside this API.
- Pixels remain on the device during evaluation.
- Request bindings and buffers are prepared outside frame encoding.
- The kernel needs no unsafe code.
- Tier A runs on the renderer's shared compute device.
- Tier B reports unavailable through `ComputeError::Unavailable`.
- Tier C reports unavailable through `ComputeError::Unavailable`.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | Hand-derived patient and voxel points, interpolation, score and correction under PS3.3 C.7.6.2.1.1 geometry | `crates/ocelli-compute/tests/gpu.rs` |
| Unit | Unsupported tiers, bounded request validation and result choice | `crates/ocelli-compute/src/registration.rs` |
| GPU integration | Real device execution, retained inputs, independent outputs and recovery | `crates/ocelli-compute/tests/gpu.rs` |

## Parity surface covered

Appendix B has no registration refinement row. The proposal makes no new
viewer parity claim.

## Deviations

Existing D-07, D-08, D-10 and D-27 apply. No new deviation is proposed.

## LLD impact

Update `docs/lld/gpu-ownership.md`, `docs/lld/feature-availability.md`, and
the LLD index for the kernel entry point, limits and tier behavior.

## User-facing documentation impact

The kernel-only option belongs in the Rust capability description. The existing
viewer guide and matrix describe Fusion as using shared patient geometry with
no registration action. That remains accurate under this option. A Compare
workflow would add end-to-end viewer acceptance, capability and instructions.

## Open questions

The operator approved the Rust kernel scope in the S61 design question on
2026-12-22. The delivery is bounded translation refinement of comparable
scalar volumes from a caller-supplied affine. No material design question
remains open.
