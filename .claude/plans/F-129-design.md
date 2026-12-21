# F-129, full-resolution MPR and oblique resampling on compute

**Status**: approved
**Epic ref**: E31.5
**Sprint**: S60
**Estimate**: 10w

## Normative source, transcribed

[26-differentiating-capabilities.md](../../docs/hld/26-differentiating-capabilities.md), 31. The compute subsystem
.

```text
WebGPU's rendering advantage over WebGL2 is modest, and NiiVue's maintainers are right to say so. The compute advantage is not modest, and as of September 2026 essentially nobody in medical imaging is taking it.

// ocelli-compute/src/lib.rs
pub trait Kernel {
    fn tier(&self) -> Tier; // A = WebGPU only, B = has fallback
    fn workgroup(&self, caps: &Caps) -> [u32; 3];
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
}

- **Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.

- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.

- **Workgroup sizes come from \`Caps\`**, never hardcoded. A hardcoded 256 is a portability bug waiting for a device that reports less.

- **Buffer pools by size class**, no per-dispatch allocation — the same discipline as §20.

- **Results stay resident on the GPU** wherever the consumer is the renderer. A segmentation mask should never round-trip through JavaScript to be drawn.

Initial kernel set: region growing and interactive segmentation, denoise and gradient filtering, per-frame histogram and ROI statistics, full-resolution MPR and oblique resampling, and registration refinement.
```

[16-volume-representation.md](../../docs/hld/16-volume-representation.md), 19. Volume representation
.

```text
pub struct Volume {
    pub dims: [u32; 3],
    pub spacing: [f64; 3], // mm
    pub origin: Pt<World>, // IPP of the first slice
    pub direction: glam::DMat3, // derived from ImageOrientationPatient
    pub voxel: VoxelKind, // U8 | I16 | U16 | F32
    pub data: VoxelStore, // one contiguous allocation, x fastest
    pub levels: Vec<Level>, // multiscale; level 0 is full resolution
    pub present: bitvec::BitVec, // per-slice, for progressive assembly
}

- **Layout.** One contiguous allocation, x fastest then y then z. Slice n starts at n \* dims\[0\] \* dims\[1\] \* bytes_per_voxel. Do not introduce a per-slice Vec; the whole point is a single upload region.

- **Progressive assembly.** Clear the 3D texture at creation and upload slices as they land. present drives the loading indicator and tells the oracle which frames are comparable yet.

- **Bricks and a level axis, from the start.** The volume carries a multiscale level axis and 128³ brick decomposition even when a series fits comfortably. Phase 1 uploads every brick; §30 makes residency selective. Retrofitting a level axis into a volume model that never had one is the rewrite cornerstone3D cannot afford.
```

HLD §17 retains its wire records. Neither the packed command buffer nor the
48-byte event stride changes. The display result stays on the renderer device.

## What the specification does not cover

Use the F-203 plane geometry, spacing, interpolation, source eligibility
and background rules. PS3.3 C.7.6.2.1.1 locates the centre of pixel
`(c, r)` at `origin + c * column_mm * row + r * row_mm * column`.
The stored samples stay upstream of the existing modality and VOI chain.
The fixed named plane and oblique geometry are separate from the screen
camera. Fit, pan, zoom and DPR cannot alter the source plane resolution.

## Problem and reproducer

The release viewer already has MPR and oblique controls. On the S60 base,
`VolumeWorker::prepare_plane_draw` calls `resolve_plane`, and the worker
reslices on CPU even when `RenderGraph::show_ortho` draws on WebGPU.
The standing `mpr.mjs` controls can show the correct image and still
miss that the sample grid was computed and uploaded from the CPU.

## Scope, API and compatibility

The approved scope is GPU resampling of the existing standalone named and
oblique planes through the Folder showcase, including admitted local
and DICOMweb sources. Keep the existing Compare controls, per-plane
angles, row and column spacing, origin, window behavior and refusal
vocabulary. Leave the established algorithms for slabs, fusion, temporal
candidate transactions, label overlays, ray casting and crosshair-driven
rotation in their respective workflows. Preserve their behavior when a
reader enters or leaves the ordinary reslice path.

Use the existing volume-worker `plane(handle, viewport, mode, index,
horizontal, vertical)` dispatch. Keep image samples on the renderer
device. Bind a renderer-owned level-0 brick view and a bounded destination
plane to a compute pass. Use its sample and presence outputs in the next
stack render pass without a CPU readback. Retain the committed source and
plane identity and report the actual provider with the successful draw's
metadata, as one additive observation without changing the event layout.
Preserve the absent-sample count in `PlaneFacts`. If the GPU route needs a
readback, read its compact result metadata only. Fence it with the same
residency, viewport and draw identity that guards publication. The image
outputs stay on-device.

## Consumer and provider map

| Consumer | Concrete provider | Caller policy | Observable output |
|----------|-------------------|---------------|-------------------|
| Compare named planes and per-cell oblique angles | Volume worker, existing volume geometry and Tier A reslice | Same level-0 grid and geometric frame. Preserve source ownership and current window | Full source grid dimensions, orientation, provider and canvas pixels |
| Tier B and C MPR | Existing named and oblique CPU reslice | Same mask/refusal and clipping policy | Existing render result and selected provider |
| Cursor and resize | Current committed geometry and plane stamp | Geometry stays in patient space. Resize only changes the presentation extent | Same source plane, updated camera |
| Slab, SEG, fusion and temporal transactions | Their existing preparation and draw paths | Validate before switching paths. Materialize CPU samples only when a concrete consumer requires them | Existing ownership, overlays and last usable image |

## State transitions and invariants

| Trigger | Successful transition | Refusal and preserved state |
|---------|-----------------------|-----------------------------|
| Local or remote source is staged | Bind ready level-0 bricks with residency and timepoint identity | Missing or over-budget resources use the existing fallback or named refusal |
| Named or oblique request | Compute the specified grid, bind its outputs, then present and publish the stamp | Reject incompatible geometry or extent before replacing the held draw |
| Window change or resize on the same plane | Draw the held plane with changed presentation | Do not substitute source resolution or reuse a different source's samples |
| New request during a pending draw | Only the matching source and plane generation may commit | Old compute completion and abandoned fallback responses stay inert |
| Leave for a composite workflow, then return | Revalidate source, grid, mode and provider | Keep the prior usable image across refusals and rebuild on valid retry |

## Ownership, commit and recovery

Use one renderer context and queue, acquire bounded input and output
resources before preparing a draw, and retire them with the matching
submission. No CPU allocation in the render tick and no uncapped dense
second volume. Use the existing level-0 brick storage and residency
budget with enough resident source neighbours for trilinear sampling.
A missing nonzero-weight corner is absent and a zero-weight neighbour
does not affect validity. Reserve or reuse destination buffers for the
admitted grid. The last presented plane keeps its own resource identity
until a successful draw. Releasing or recovering the renderer invalidates
its allocations. A valid redraw re-establishes them from the held source.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Stage |
|----|-------------------------------|---------------------|-------------------------------|-------|
| AC1 | Source dimensions 4 by 3 by 2 with spacing 0.5, 2, 4 mm and value 12i + 28j + 64k. Plane column steps by (0.5, 0, 0.25) voxels and row by (0, 1, 0). First row is 0, 22, 44, 66 and each following row adds 28 | CPU and physical WGSL comparison with literal vectors, PS3.3 C.7.6.2.1.1 | Axis swap, half-voxel origin, nearest substitution and wrong interpolation | Implementation and independent review |
| AC2 | Adjacent bricks, signed samples, absent nonzero-weight slice, exact corner that excludes it, outside and oversize input | Bounded pool and renderer fixtures capture values, mask, refusal and unchanged last draw | Clamp-as-black, brick seam, poisoned allocation and lost plane | Implementation |
| AC3 | Release Compare named and nonzero oblique draw show the correct source grid and provider on Tier A | Synthetic browser case reads canvas at known positions with the output canvas smaller than the source. Report only actual admitted sources | CPU data labelled GPU and screen-resolution resampling | Integrated |
| AC4 | Change angle, window and size, then race an old reply with a new request and return from a refused or composite draw | Real release worker and browser observations with independent geometry and visible pixels | Stale plane, stale residency, recompute based on canvas size or broken handback | Integrated |
| AC5 | Tier B and C use the same established plane rules and the same controls | Equipped browser and native tests observe fallback and representative display, without a compute pipeline | Unsupported-tier work submission and changed fallback output | Integrated |
| AC6 | Publish full plane dimensions, identity and provider without changing the event stride or transferring pixels to JavaScript | Release-worker boundary check using the normal page caller | Synthetic direct-call evidence and copied request identity | Integrated |

## Approach

Separate plane geometry from CPU materialization so the compute route
can prepare a draw without walking every plane pixel on CPU. Convert
the patient-space origin and two spaced axes to continuous voxel
coordinates once. Read each level-0 sample from the resident brick
representation and keep mask validation independent from numerical
zero. Build a checked compute dispatch through the same renderer device
as the render pass. Reuse the stack presentation LUT and camera.
For display acceptance apply existing HLD §25.1 geometry and
monochrome tolerances. Domain classifications and literal controlled
fixtures are exact. An ineligible numeric path falls back to the existing
calculation. No tolerance change is proposed.

## Dependencies, write ownership and resources

F-125 is complete. Existing volume worker and display depend on F-203 and
F-X004. F-131 supplies the tier route pattern. The expected write set is
`ocelli-volume/src/ortho.rs`, a reslice kernel in `ocelli-compute`,
`ocelli-render/src/graph.rs`, volume-worker build wiring and
`ocelli-wasm/src/volume.rs`, the worker and browser MPR acceptance,
the capability matrix and delivery records. Restrict any new Wasm
dependency to the volume worker and check its existing size budget.
One story runs serially in the canonical worktree. The equipped GPU and
browser are exclusive.

## Verification and evidence reuse

Run focused compute, renderer, volume and Wasm worker checks, then release
viewer and device tests on the equipped Mac. Use the approved Chrome pin.
Observe actual provider separately from the host's ability to create an
adapter. Record an arithmetic mutation and its rejected result. Run the
feature profile, corpus and oracle risk checks, then the equipped sprint
profile and candidate comparison on the final tree. No speed claim is
made without the existing release benchmark instrument and a measured
baseline for the same workload.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only.
- Pixels across the boundary: no.
- Render-loop allocation: bounded source and plane preparation, no per-tick allocation.
- unsafe: none.
- Tier A: GPU compute on admitted standalone level-0 planes, CPU fallback where necessary.
- Tier B: existing Rust CPU reslice and existing WebGL2 presentation.
- Tier C: existing Rust CPU reslice and existing CPU raster presentation.

## Tests

| Category | Observation |
|----------|-------------|
| Fixture | PS3.3 C.7.6.2.1.1 patient geometry, interpolation and mask from the AC1 and AC2 arrays |
| Browser | Actual Compare controls, sampled canvas pixels, dimensions, provider and retry on matched release assets |
| Golden | Existing corpus candidate comparison under unchanged tolerances |

## Parity surface covered

Appendix B ORTHOGRAPHIC and PLANAR viewport behavior. Existing parity
judgements remain scoped to the comparison views actually measured.

## Deviations

No new deviation proposed. Existing Tier C answer follows D-07.

## LLD impact

Update volumes, GPU ownership and feature availability, and their index
rows.

## User-facing documentation impact

Update README, Use and More with the accelerated paths, fallback and retained
source and composite limits.

## Operator decision

Cover local Folder and supported DICOMweb series. Both source paths use
the shared browser volume worker for standalone named and oblique MPR.
