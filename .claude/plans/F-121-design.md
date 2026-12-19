# F-121, Adaptive per-LOD sample count with opacity correction

**Status**: approved
**Epic ref**: E30.3
**Sprint**: S54
**Estimate**: 8w

## Normative source, transcribed

HLD [§30 and §30.1](../../docs/hld/26-differentiating-capabilities.md):

> **Level selection** compares projected voxel size against screen pixel size.

> Sample count varies per level, so **opacity must be corrected** or apparent brightness changes when the level does. Against a fixed reference step:

```rust
// alpha' = 1 - (1 - alpha) ^ (ds / ds_ref)
fn correct_opacity(alpha: f32, ds: f32, ds_ref: f32) -> f32 {
    1.0 - (1.0 - alpha).powf(ds / ds_ref)
}
```

HLD [§20](../../docs/hld/17-cache-and-allocation.md):

> **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

DICOM PS3.3 C.7.6.2.1.1 defines the pixel-centre mapping from Image Position (Patient), Image Orientation (Patient) and Pixel Spacing. The HLD owns composite opacity and the F-120 decision owns the interpretation of the device pixel comparison.

## What the specification does not cover

F-120 settled the cutoff at the coarsest eligible level whose projected voxel is at most one device pixel, with level zero as the fallback, and the reference step at the smallest level-zero spacing in millimetres. Reuse the existing projected-size comparator and registered level geometry. When a selected level does not yet exist for a progressive volume, selection considers the levels actually available. The camera, clip planes and displayed coordinates stay in the original physical space. Each segment in the volume walk uses its actual physical length, including a segment shortened by clipping.

## Problem and reproducer

On base `2f9a4f17`, inspect `crates/ocelli-wasm/src/volume/ray.rs` at `visible_keys` and `stage_ready_bricks`. Open an eligible multilevel series in the product folder viewer, enter 3D and zoom out across the F-120 one-device-pixel boundary. The frustum changes, but the compositor still binds level-zero bricks and its sample traversal still uses level-zero dimensions. The production case will record the selected level, contributing segments and displayed result before and after the crossing. Connecting the selector alone would cause a second failure. With a uniform opacity of 0.5 per 1 mm, a 4 mm ray split into four 1 mm segments accumulates 15/16. Splitting it into two 2 mm segments with a moving 2 mm opacity reference would accumulate 3/4.

## Scope, API and compatibility

Feed the chosen level's brick keys, dimensions, spacing and voxel-zero patient origin into the existing volume-ray source. Extend the Rust `VolumeRaySource` with `opacity_reference_step_mm: f32` and the corresponding internal GPU uniform lane. Validate a positive finite value before a source can be bound or an existing row reused. Native and other single-level source producers set the same minimum-spacing value they use today. No new public TypeScript control, command ID, ring layout or exported pixel data. MPR, stack, fixed-axis volume projection and slab APIs continue through their existing paths. F-122 owns byte admission, prefetch and eviction. Time, perspective and tilted-volume extensions stay with their own stories.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Folder viewer 3D entry, pan, zoom, orbit and resize | F-120 selectors and existing ray frame transaction in `ocelli-wasm/src/volume/ray.rs` | Device dimensions drive the existing comparator on every applicable change | Final frame and settled level/brick identity |
| Volume camera walk, including gradient and clipping | `VolumeRaySource` and `shaders/raycast.wgsl` | Level metadata owns spacing and centre mapping. Level zero owns the reference step | Physical extents preserved and existing transfer/gradient pipeline fed at the elected level |
| Native and downlevel render paths | Existing `RenderGraph` ray registration | Single-level construction supplies current physical minimum spacing | Same level-zero sample and opacity behavior |
| MPR, fixed-axis composite and slab | Existing level-zero providers | Existing mode-specific spacing and blend behavior | Existing regression results |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| Existing 3D row or first entry | Device-pixel footprint crosses the cutoff | Select complete available level and stage its rays, neighbours and sampling metadata together | An unavailable complete source or limit refusal preserves previous row and visible frame |
| Registered progressive volume | Missing coarser level or pending contributing brick | Select among registered levels, preserving declared progressive semantics | Never bind a key with another level's dimensions or use a missing brick as a dense sample |
| Settled level | Identical request or device loss | Reuse valid held binding on repeat. Replay the accepted source identity or recompute from accepted camera on a new device | Device loss retires old bindings. Stale work cannot replace recovery |
| Existing camera | Zoom, resize or clip changes | Same patient coordinate system and physical support when the visible level changes | Invalid geometry and opacity reference refuse before accepted frame state changes |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| Ordered contributing keys and F-296 gradient-neighbour footprint | Ray worker in reusable source scratch | Volume residency, level, camera, clip and underlying brick generation | Existing ray transaction publishes a successful output | Restore held binding on refusal. Clear scratch and reuse storage after settle |
| Camera-source binding and opacity uniform | Render graph trial before queue submission | Row, volume identity, level, source format, grid, geometry, paging generation and rendering mode | Accepted draw and presentation for that row | Keep old row/texture ownership through staging and restore after injected refusal. Identical valid requests avoid additional uploads |
| Resized or recreated surface | Existing browser surface and recovery path | Device and surface generation plus accepted camera state | Current generation's blit/output applies | Stale results do not apply. Recovery builds compatible bindings for the new device |

Validate source geometry, sample encoding, format, sampling flags and brick layout before any cache or idle early return. Preserve the existing queued trial rollback behavior on both sides of settle.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|---|---|---|---|---|
| AC1 | Product zoom or resize crosses the established device-pixel cutoff, including equality. It uses the coarse grid where eligible and returns to level zero on zoom in | Add a persistent browser selector to the existing volume-ray camera suite and a Rust focused selector that checks both sides and the fallback | Continuing to bind level zero, using CSS pixels, or computing selection without changing the source | Implementation and integrated GPU observer |
| AC2 | Same placed uniform 4 mm ray at level 0 and level 1 yields 15/16 accumulated opacity with alpha 0.5. A clip leaving 3 mm yields 7/8. Include zero and full opacity controls | Native product WGSL readback pinned to two distinct level geometries at a fixed camera, with independently computed expected output using existing readback precision | Per-level reference drift, uncorrected alpha, ignoring the clipped segment, or proving only Rust code | Implementation GPU observer |
| AC3 | Odd, anisotropic and obliquely placed series preserve physical support and correctly sample the gradient halo through brick seams | Hand-computed centre and footprint fixture plus existing F-296 GPU seam cases run with the elected level | Treating coarse index zero as the original centre, rounding edge positions by factor two, reusing level-zero neighbour keys | Implementation GPU observer |
| AC4 | Valid draw, incompatible trial, then valid retry preserves displayed frame and source through rollback and settlement. Recovery returns to the accepted rendering | Existing browser row/appearance contracts plus level-change and fake-device-loss cases for the production worker | Keeping new camera or zeroed binding after failure, duplicate upload on valid repeat, stale output replacing current frame | Implementation and integrated browser observer |
| AC5 | Supported tier A and B routes show adaptive source selection and composite output. Tier C returns established unavailable result for the 3D ray | Equipped browser comparison on the same fixture with observed tiers. Named refusal through current tier-C route | Silently choosing CPU MPR instead of a refused GPU ray or counting the fallback as tier B | Equipped integrated observer |

## Approach

Advance `visible_keys` and `stage_ready_bricks` from level zero to the selected level. Reuse `level`, `brick_grid_at`, `cut_level_brick` and `level_voxel_to_level0` in `ocelli-volume/src/levels.rs`. Map coarse centre c to `(c + 0.5) * dims_0 / dims_k - 0.5` and then to patient coordinates, using the per-axis level spacing from the same registry. Derive the traversal support from registered centre and spacing so outer faces coincide with the original volume. Reuse the existing clipping and direction transforms.

The existing voxel walk already exposes each segment's length. Replace the camera volume path's sampled-level denominator with the explicit validated level-zero reference and feed the HLD correction through the composite facility. Use the existing level spacing for gradient differentials. Keep camera sample ordering, supported render modes and boundary event behavior. Size reusable buffers from the existing validated brick grid and adapter binding bound before hot requests. The pending F-122 plan owns a frame-level byte pool and the policy for any device or atlas capacity refusal.

Amended during implementation on 2026-12-18. The camera path clips the whole ray once against the six plane half-spaces, then each segment contributes its intersection with the kept interval. A clip plane through a voxel centre therefore keeps half that voxel's chord, which corrects to `1 - sqrt(1/2)` against a 0.5 mm level-zero reference, and the two 0.5 mm halves on either side compose to 7/8. The fixed-axis path keeps its centre test, because its step is one voxel and the reference is one step. The camera is re-expressed in the drawn level's index space by inverting F-119's half-voxel map, so its patient centre, pixel size, view box and ray diameter do not move. The rotated-patient clip regression at the GPU observer was updated from two full 0.5 mm samples to one full and one half chord, with the expected colour and alpha derived independently for both plane signs.

## Dependencies, write ownership and resources

F-120 is the declared dependency. The F-296 gradient-neighbour semantics and F-316 compiled binding limits are existing constraints. Touches `ocelli-volume` selection and geometry, `ocelli-render` graph and shader, `ocelli-wasm` ray worker and product checks. F-121 writes shared ray paths first. F-122 rebases its policy work on the accepted implementation and reruns shared checks. Use one equipped GPU/browser owner at a time.

## Verification and evidence reuse

Run focused `bin/ocelli.sh test ocelli-volume`, `bin/ocelli.sh test ocelli-render` and `bin/ocelli.sh test ocelli-wasm` cases for each semantic assertion. Capture the unsatisfied level-selection and fixed-step expectations against base before applying fixes. Run the release wasm via `node examples/folder-viewer/tests/browser/volume-ray.mjs` on equipped tier A and with `OCELLI_F255_TIER=B` on equipped tier B. Observe CPU refusal through the suite's fallback case. Recheck the prior F-120 Tier-B peer-appearance regression and record any current reproduction and fix separately. A selector whose click never landed does not prove rendering.

Run the workflow's staged feature and equipped sprint gates over the final reviewed tree. Bind each result to source tree, profile, browser, adapter/tier, fixture identity and selector. Repeat changed paths and observations if source, shader, bridge, test asset or device setup changes. Check planned benchmark subjects before optimization. Report sample counts at both levels as evidence for adaptive traversal. Existing performance/corpus policy applies to any timed evidence. No throughput promise is added here.

## Boundary and tier

- wasm-bindgen stays in `ocelli-wasm`. The exported ABI remains stable.
- Pixels stay within existing Rust/GPU and browser surface paths.
- Per-request scratch is pre-sized during volume or ray-row registration. Existing staged upload storage remains governed by its owners before F-122 pooling.
- No new unsafe.
- Tier A (WebGPU) runs the production volume ray and correction.
- Tier B (WebGL2) runs shared semantics when the resolved device admits the selected source. A capability refusal is named and preserves the prior frame.
- Tier C (CPU) reports the established ray unavailable result and keeps supported stack and MPR paths.

## Tests

| Category | What it proves | Where |
|---|---|---|
| Fixture | PS3.3 C.7.6.2.1.1 patient-space centres and HLD §30.1 independent four- and three-mm opacity expectations | `ocelli-volume` geometry and `ocelli-render` WGSL readback |
| Integration | Product launch, cutoff crossing, peer rollback and loss recovery tied to the actual surface | Existing folder viewer volume-ray browser suite |
| Regression | Single-level and progressive volumes, original MPR/slab paths, signed and unsigned rays, gradient seams | Existing focused Rust and GPU suites |

Analytic fixtures specify non-patient values in source. Any study-driven product checks use the approved, manifest-verified anonymised corpus when available, with no DICOM or patient bytes in evidence.

## Parity surface covered

Appendix B `Viewport types` row, `VOLUME_3D` observation, and `Blend modes` row, `Composite` observation. These are Ocelli output checks. They establish no external parity or coverage for other rows or other blend modes.

## Deviations

Existing D-07 and D-14 apply. No new deviation proposed.

## LLD impact

Update render graph, volume-level selection and tier-resolution documentation with the current level handoff, reference step, margin and refusal behavior.

## User-facing documentation impact

Update the folder viewer 3D usage description where it explains automatic level choice. Add capability information to the viewer reference only where visible behavior changes. README summaries already refer to the folder viewer and do not need an additional claim.

## Open questions

No material design decision requested for this story. The one-device-pixel cutoff and level-zero reference are settled F-120 handoffs. Equipped A/B verification remains an acceptance prerequisite.
