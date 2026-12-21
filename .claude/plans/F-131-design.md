# F-131, Tier B compute fallbacks

**Status**: approved
**Epic ref**: E31.7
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

The compute crate has dispatch_route and the viewer has CPU paths. Enabling
a Tier B session does not establish that each supported kernel has a concrete
fallback through its user-facing consumer.

## What the specification does not cover

Use the inventory available in S59. Region grow, four filters, histogram
and ROI summary ship now. The later resampling and registration F-IDs
supply their own fallback when implemented.

## Scope, API and compatibility

Reuse dispatch_route(Caps, Tier, has_fallback) and the existing CPU
providers. Inventory concrete operations and qualify each before allocating
GPU resources. Keep the same controls, input coverage and refusal text.

## Consumer and provider map

| Consumer | Existing fallback | Observable output |
|----------|-------------------|-------------------|
| Local seeded segmentation | grow_cpu and native segmentation transaction | Same connected region, committed mask and undo |
| Local and DICOMweb display filtering | Native or existing CPU worker filter | Same displayed pixels and strength, stable source values |
| View histogram and Annotations ROI | Existing CPU measure path | Same source statistics and refusal policies |

## State transitions and ownership

At tier resolution choose the declared provider before constructing a
compute pipeline. Reuse each feature's existing request ownership and
visible commit boundary. A refused operation leaves preview, active mark
and undo state intact. Dispatch after retry only for the current source
and configuration. Retire old tickets on owner changes.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test and wrong implementation rejected | Stage |
|----|-------------------------------|----------------------------------------|-------|
| AC1 | Tier B and C choose CPU for each shipped operation | Route inventory checks and provider witnesses reject accidental GPU admission | Implementation |
| AC2 | All four local and remote filters, strength and Off have F-127 output | Real release controls and independent post-window samples, PS3.3 C.11 | Integrated |
| AC3 | Seeded grow on a local slice or aligned stack, undo once | F-126 browser fixture, connectivity and plane rules from PS3.3 C.7.6.2.1.1 | Integrated |
| AC4 | Histogram and ROI match F-128 literal fixtures through fallback | Real routes and visible values including padding and retry | Integrated |
| AC5 | Actual WebGL2 where the renderer supports Tier B, alongside the CPU compute witness | Release viewer provider and adapter check on equipped Mac rejects a label-only test | Equipped |

## Approach

Reuse the existing compute-tier decision and introduce only the operation
inventory and wiring needed to prove the actual caller. Exercise visible
Tier B controls and actual fallbacks, including source changes and refusal.
No new arithmetic formula.

## Dependencies, write ownership and resources

F-126 is complete. Build after F-128 so the inventory includes both new
operations. Use serial waves for shared viewer, compute, browser, capability
matrix, README and sprint ledger files. The equipped GPU is exclusive.

## Verification and evidence reuse

Check compute and native viewer, run real release workflow and feature
profile with corpus, then consolidate on the exact completed sprint tree
with all equipped gates and candidate comparison.

## Boundary and tier

- wasm-bindgen: existing bridge remains in ocelli-wasm.
- Pixels across the boundary: no.
- Render-loop allocation: none added.
- unsafe: none.
- Tier A: use supported GPU callers with declared fallback.
- Tier B: CPU compute while eligible rendering uses WebGL2.
- Tier C: same CPU compute and existing CPU presentation.

## Tests

| Category | Observation |
|----------|-------------|
| Fixture | Existing hand-calculated arithmetic for filters, grow and statistics |
| Browser | Provider, visible result, refusal and retry through actual controls |

## Parity surface covered

Appendix B STACK, annotation and segmentation tools. Establish the shipped
workflows in the map, alongside existing comparison coverage.

## Deviations

No new deviation. D-07 supplies Tier C.

## LLD and user-facing documentation impact

Update tier resolution, feature availability, README and usage guidance.

## Open questions

Resolved in the S59 design round. The operator approved accelerating the
existing local Folder workflows. DICOMweb display filters remain in the
F-131 fallback inventory.
