# F-128, GPU histograms and region statistics

**Status**: approved
**Epic ref**: E31.4
**Sprint**: S59
**Estimate**: 8w

## Normative source, transcribed

HLD §31, [The compute subsystem](../../docs/hld/26-differentiating-capabilities.md).

```text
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

## Problem and reproducer

The release Folder viewer already draws a histogram in View and shows
selected region statistics in Annotations. The standing histogram command
and native measurement tests exercise a CPU walk and reduction. Even on the
equipped Mac the product has no GPU statistics provider.

## What the specification does not cover

Keep F-204, F-248 and F-075 values and policy. Remove stored padding before
modality mapping. Apply the selected Modality LUT or rescale, following
PS3.3 C.11.1. Preserve 256 bins with flat samples in the first bin and the
maximum in the last bin for a nonflat frame. Keep region membership, units,
calibration and population standard deviation. VOI, inversion and filters
only affect presentation. PS3.3 C.7.5.1.1.2 supplies the padding rule.

## Scope, API and compatibility

Scope is the existing supported Folder monochrome paths. The
`POST /histogram` and `POST /measure` JSON schema and units stay compatible.
Add a private provider choice and a response witness of the actual provider.
Use a bounded operation in `ocelli-compute` over validated modality samples.
Return compact aggregate frequencies. Preserve existing unsupported
combinations and colour measurements.

## Consumer and provider map

| Consumer | Provider | Observable output |
|----------|----------|-------------------|
| View | histogram_route and histogram_json | Existing whole-frame or region bars and range, with separate window overlay |
| Annotations | measure route and region_statistics | Existing mean, extrema, count, SD and geometry |
| Report and library callers | Existing measurement API | Existing units, calibration and saved values |
| Colour measurement | Existing colour path | Channel statistics and named scalar histogram refusal |

## State transitions and invariants

| Trigger | Outcome | Refusal |
|---------|---------|---------|
| New frame or region revision | Resolve the matching request | Late readback cannot update another frame or region, including A to B to A |
| Supported bounded samples | Dispatch using the renderer-owned context | Fall back on the same validated samples if GPU execution cannot produce an equivalent result |
| Filter, window or inversion | Modality values are unchanged | Window band can move independently |
| Empty or invalid input | Existing appropriate refusal | Successful retry may commit when current |

## Ownership, commit and recovery

Keep source samples and the region walk in Rust. Borrow the renderer-owned
context. Hold each reusable scratch bank through dispatch and map completion
and clear its frequencies before the next use. Do not publish when the
viewer frame, region revision or current owner has changed. No per-frame
render-loop allocations. A failed readback releases its bank and preserves
the existing refusal or CPU fallback contract.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test and wrong implementation rejected | Stage |
|----|-------------------------------|----------------------------------------|-------|
| AC1 | Stored 0, 1, 2, 3, with 0 padding and slope 2, intercept -8. Modality -6, -4, -2. Bins 0, 128, 255. Mean -4 and SD sqrt(8/3) | Physical GPU and native fixtures catch padded samples, wrong bin edge or sample SD | Implementation |
| AC2 | Constant, empty, fractional, unsupported and repeated disjoint inputs | CPU and GPU route checks reject stale bins and silent approximation | Implementation |
| AC3 | Release View and Annotations publish those source statistics through the selected provider | Standing histogram and marks tests observe visible result and successful GPU provenance | Integrated |
| AC4 | Change frame or region with a held reply, exercise A-B-A, refuse and retry, and change window and filter | Browser checks reject stale and display-derived numbers | Integrated |
| AC5 | Compute is unavailable or input is outside the proven GPU domain | Same CPU result and established named refusal through F-131 | Integrated |

## Approach

Share the native region walk and existing value facts. For a bounded integral
modality range, encode exact offsets and accumulate counts in a cleared pooled
GPU buffer with atomics. Use checked bounds and the existing bin and numeric
publication policy when folding the returned frequencies. Use the existing
CPU calculation for fractional or otherwise ineligible data. Check numeric
and displayed results independently, including precision near rounding
boundaries. No new published tolerance.

On macOS the private Folder viewer uses ocelli-render's existing Metal
feature. The shipped ocelli-native archive graph remains subject to D-33.
The native statistics service opens on demand and owns its renderer context
and reusable requests separately from the browser presentation.

## Dependencies, write ownership and resources

F-125 is complete. Shared work with F-131 in compute, native measurement
routes, browser integration, README, capability matrix and sprint ledgers.
Use one GPU and browser evidence run at a time. F-131 follows F-128.

## Verification and evidence reuse

Run ocelli-compute and ocelli-folder-viewer checks and targeted tests. Use the
matched release viewer and pinned Chrome on the equipped Mac and observe real
Metal execution. Run the feature profile and corpus on the completed tree,
then the equipped sprint profile and candidate comparison. No throughput claim.

## Boundary and tier

- wasm-bindgen: untouched for the Folder scope.
- Pixels across the boundary: no.
- Render-loop allocation: none added.
- unsafe: none.
- Tier A: GPU on qualified data, with CPU on other supported data.
- Tier B: CPU reduction with the same source and response rules.
- Tier C: same CPU path.

## Tests

| Category | Observation |
|----------|-------------|
| Fixture | AC1 and AC2 in compute and Folder viewer tests, PS3.3 C.11.1 and C.7.5.1.1.2 |
| Browser | AC3 through AC5 in the release histogram and marks workflows |

## Parity surface covered

Appendix B STACK and annotation tools, limited to observed workflow behavior.

## Deviations

D-33 continues to govern the shipped ocelli-native archive.

## LLD and user-facing documentation impact

Update feature-availability, geometry and ownership details, README, Use and
More for the measured provider and source scope.

## Open questions

Resolved in the S59 design round. The operator approved accelerating the
existing local Folder workflows. DICOMweb display filters remain in the
F-131 fallback inventory.
