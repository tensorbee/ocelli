# F-253, MIP, MinIP and average slab controls in the showcase

**Status**: draft
**Epic ref**: E38.48
**Sprint**: S49
**Estimate**: 4w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, the tier contract:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/05-rendering.md`, section 7, line 28, quoted exactly as the file
holds it, including its dashes:

```text
- **Blend modes are shader variants** — composite, MIP, MinIP, average — selected by specialisation constant rather than branching per fragment.
```

`docs/hld/DEVIATIONS.md`, D-07, the tier C rule:

```text
a feature that cannot run on the resolved tier reports unavailable, and never silently produces a different answer.
```

`docs/hld/B-parity-surface.md`, Appendix B, the blend mode row. The appendix
says v5.8.9, which D-11 records does not exist, so the pinned reference is
5.8.2 (`docs/hld/DEVIATIONS.md:28`):

```text
| Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
```

`docs/lld/volumes.md`, "Thick slab", the reduction and absence rules:

```text
Each included index is one `sample_at` call. A pixel with any absent
sample is `PlaneSample::Absent` in every slot of its column. It is not
stored zero and it is not a reduction of the samples that did land.

Composite display is the centre sample. MIP, MinIP and average reduce the
stored samples and then apply the existing VOI once. That window is
`LutChain` in `ocelli-pixel`. This crate does not keep a second copy.
Display of the column is `RenderGraph::show_slab`.
```

`docs/lld/render-graph.md`, "Thick slab", the pipeline and slope rules:

```text
`PassKind::Slab` compiles four fragment pipelines from one module. The
override `slab_blend` is 0 for composite, 1 for MIP, 2 for MinIP and 3 for
average. `VOI_WGSL` is included once. Composite loads the centre sample.
MIP, MinIP and average reduce what the value texture holds, modality values
because the graph pre-applies stage 1 when it stages, and then call
`lut_chain` once. For a positive slope MIP, MinIP and composite select the
same texel they would select on the stored samples, and for a negative slope
MIP and MinIP swap.
```

The two LLD statements reconcile through that last sentence. `volumes.md`
phrases the reduction as over stored samples, which selects the same texel
as the modality reduction while the slope is positive, and `render-graph.md`
states the modality reduction and the negative-slope swap that decides the
slope -1 case. The fixture for AC4 follows `render-graph.md` and the shader
comment (`slab.wgsl:1-9`).

`docs/lld/viewport.md`, "Thick slab", the tier C rule:

```text
Tier C does not draw a slab. The sample grid remains available on the host.
F-X004 does not present a slab.
```

The operator's allocation note for this story, `docs/sprints/allocation.json:5570`:

```text
F-203 slab remainder. No new CPU reducer is required by this story or by D-07.
```

Cornerstone3D 5.8.2, the parity reference. The five blend modes are
`BlendModes.COMPOSITE`, `MAXIMUM_INTENSITY_BLEND`, `MINIMUM_INTENSITY_BLEND`,
`AVERAGE_INTENSITY_BLEND` and `LABELMAP_EDGE_PROJECTION_BLEND`
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/enums/BlendModes.js:5-9`).
On the planar slice path the blend maps to a vtk slab type:
MAXIMUM_INTENSITY to `SlabTypes.MAX`, MINIMUM_INTENSITY to `SlabTypes.MIN`,
AVERAGE_INTENSITY and COMPOSITE both to `SlabTypes.MEAN`, and
LABELMAP_EDGE_PROJECTION to `SlabTypes.MAX`
(`.../Planar/planarVolumeSliceBlendMode.js:4-18`). `resolveSlabThickness`
returns 0 for a non-number or non-positive thickness and otherwise
`Math.max(slabThickness, RENDERING_DEFAULTS.MINIMUM_SLAB_THICKNESS)`
(`planarVolumeSliceBlendMode.js:31-36`), where MINIMUM_SLAB_THICKNESS is
`5e-2` (`.../constants/rendering.js:2`). The CPU planar render path removes
slabThickness from the presentation props and keeps none of it
(`.../Planar/CpuVolumeSliceRenderPath.js:186`), so cornerstone's CPU planar
path presents no slab either.

## What the specification does not cover

The HLD names the blend modes and their tier contract. It does not name the
viewer surface that reaches them, the thickness control's units and limits,
or the refusal text. This plan makes those decisions:

1. Where the showcase's slab reduction runs. The only reduction
   implementation in the tree is the GPU fragment shader
   (`crates/ocelli-render/shaders/slab.wgsl:17-42`). There is no host
   reduction of a `SlabImage` anywhere in `crates` (grep for `SlabImage`
   consumers finds only the render graph's staging and tests), F-054's plan
   states "No host production reducer is added beside the shader"
   (`.claude/plans/F-054-design.md:171`), and the allocation note repeats it.
   The showcase today has no GPU presentation surface: the local route paints
   server bytes (`paintGrey`, `examples/folder-viewer/src/page.html:7302`)
   and the remote route's worker draws through the CPU raster on every tier,
   never calls `resolvedTier` and never requests an adapter on the normal
   route (`examples/folder-viewer/src/render-worker.js:9-11`). How the
   showcase reaches the shader is Open question 1, held for the operator like
   F-203's remote cut.
2. The thickness control's semantics. The HLD is silent. This plan pins it to
   the provider's own rule: millimetres, converted to a sample count through
   the volume spacing projected on the unit patient normal
   (`crates/ocelli-volume/src/slab.rs:2-5`, `volumes.md:240-244`). It is not
   `SpacingBetweenSlices` and not `SliceThickness`, and neither tag is read.
   A minimum thickness floor like cornerstone's 0.05 mm
   (`planarVolumeSliceBlendMode.js:31-36` with
   `constants/rendering.js:2`) is not adopted. `slab_samples` accepts 0 and
   returns the single centre sample (`volumes.md:247`, and the zero branch
   `crates/ocelli-volume/src/slab.rs:289-291`), so the control's floor is 0,
   which is simpler and matches the provider.
3. The composite divergence. Cornerstone's planar path maps COMPOSITE to a
   MEAN slab (`planarVolumeSliceBlendMode.js:11-12`), while ocelli's slab
   composite is the centre sample (`volumes.md:257`, `slab.wgsl:18-20`). The
   plan keeps the ocelli rule and names the divergence under Parity surface
   covered.
   The HLD does not resolve it.
4. Control placement and the browser fixture inventory. The HLD is silent on
   both. This plan puts the controls in the MPR cell F-203 establishes and
   names the browser cases in the acceptance inventory.

## Problem and reproducer

At source tree `4a3c0132b8040f5393b038366b7202404d5a2bd9`, open the folder
viewer, form a volume through the F-203 MPR route's controls, and look for a
slab thickness or blend control. There is none. The library capability exists
and is complete on the GPU tiers: `Volume::slab_plane`
(`crates/ocelli-volume/src/slab.rs:61`) and `Volume::slab_samples`
(`slab.rs:126`) produce the sample grid, and `RenderGraph::show_slab`
(`crates/ocelli-render/src/graph.rs:4177`) presents it with the four compiled
blends (`crates/ocelli-render/src/slab.rs:48-56`). The More matrix records
the gap: "Not yet in the viewer. The library draws slabs on GPU tiers A and B.
CPU reduction is unavailable." with "No thickness or reduction controls"
(`examples/folder-viewer/src/more.html:392`), delivery "S49: F-253"
(`more.html:167`). The user-facing library story is told at `more.html:390-406`
and `examples/folder-viewer/src/use.html:931` points reslice, slab and fusion
questions at that More section.

This is a story because the capability is split across the boundary: the
provider is done (F-054, done, `docs/sprints/BACKLOG.md:441` dependency
column), the showcase surface is absent. The sprint's defect class applies
directly: "F-203's MPR, F-253's slabs and F-254's fusion resample a source
volume, and the quietly wrong case is sampling it in voxel index order while
calling the result patient space" (`docs/sprints/CURRENT_SPRINT.md:61`). A
slab that steps by `SpacingBetweenSlices` or `SliceThickness` instead of the
projected spacing, or that draws an absent column as a stored zero, is exactly
that quietly wrong case, so the acceptance inventory pins each by a
hand-computed fixture.

## Scope, API and compatibility

In scope, the local route, building on F-203's route as designed
(`.claude/plans/F-203-design.md:191-352`):

- The slab request rides the F-203 route family. F-203 adds its route to the
  server's table (`examples/folder-viewer/src/serve.rs:593-668`, where every
  data route is declared) and reuses the preview decode machinery. The slab
  request names the same held file id set, the page token, the viewport cell
  and one of F-203's orientation modes, plus this story's two additions:
  `thickness_mm` and the blend, one of composite, MIP, MinIP or average. The
  series identity, revalidation, the two `/forget` forms and the volume cache
  are F-203's, unchanged.
- Server-side sample production through the existing providers and nothing
  else: `Volume::slab_plane` (`crates/ocelli-volume/src/slab.rs:61`) for the
  plane frame and `Volume::slab_samples` (`slab.rs:126-186`) for the grid.
  No new sampling, stepping or reduction arithmetic is written. The route
  applies F-203's modality-agreement refusal before construction, because the
  reduction runs on modality values and interpolating or reducing stored
  units through one slice's slope would be quietly wrong
  (`.claude/plans/F-203-design.md:229-234`).
- The reduction runs in the existing shader
  (`crates/ocelli-render/shaders/slab.wgsl:17-42`) through the existing
  `RenderGraph::show_slab` (`crates/ocelli-render/src/graph.rs:4177`). The
  presentation surface that carries it in the showcase is Open question 1.
  This plan's consumer map, state tables and acceptance inventory are written
  against the recommended answer (a browser GPU slab viewport reached through
  new `ocelli-wasm` exports wrapping the existing graph slab pass), and every
  row that depends on the cut says so.
- Page controls in the MPR cell F-203 establishes (ruling 2,
  `.claude/plans/F-203-design.md:690-695`): a thickness control in
  millimetres and a blend selector with composite, MIP, MinIP and average.
  The controls ride the same one batched request per animation frame
  discipline the page already uses (`page.html:9405-9410`).
- Defaults: thickness 0 and blend composite. At those defaults a slab cell
  draws the centre sample (`volumes.md:257`, `slab.wgsl:18-20`), which is the
  same plane F-203's route already serves, so the slab controls are additive
  and the MPR behaviour is the thickness 0 composite case.

Explicit non-goals:

- Labelmap edge projection on the slab pass. It is uncompiled and
  `show_slab` returns `BlendUnavailable` without binding composite
  (`crates/ocelli-render/src/slab.rs:44`, `render-graph.md:361-363`). The
  control offers the four compiled blends only.
- Oblique slabs. `Volume::slab_plane` takes `OrthoPlane` and has three arms,
  axial, sagittal and coronal (`slab.rs:62-101`). A hand-built oblique
  `SlabPlane` is possible (the existing test builds one,
  `crates/ocelli-volume/tests/slab.rs:64-73`) but this story offers no
  control for it. F-203's oblique plane mode keeps its single-sample
  behaviour.
- The remote route. The F-202 worker draws through the CPU raster and never
  requests an adapter on the normal route
  (`examples/folder-viewer/src/render-worker.js:9-11`), and `ocelli-wasm`
  exposes no slab surface (grep over `crates/ocelli-wasm/src` finds no slab
  export). Remote slab stays unavailable by name, joined to F-203's Open
  question 1, which is held for one consolidated operator question across the
  volume stories (`.claude/plans/F-203-design.md:644-671`).
- A new CPU reducer, anywhere. The allocation note rules it out for this
  story and D-07 does not require one (`allocation.json:5570`), F-054's plan
  refused one beside the shader (`.claude/plans/F-054-design.md:171`), and
  the LLD states the tier C answer that follows: "Tier C returns unavailable,
  because there is no CPU reducer" (`more.html:405`).
- Volume rendering, fusion slices, and changes to the stack route. They stay
  with F-255, F-256, F-254 and the existing routes
  (`docs/sprints/BACKLOG.md:442-444`).

Refusal policy, each by name, each preserving the cell's last usable view:

- Non-finite or negative thickness: `VolumeError::SlabThickness` before any
  buffer exists (`slab.rs:131-140`). A sample count that does not fit in
  `u32` is the same error (`slab.rs:141-146`).
- A slab extent above the device 3D texture limit:
  `SlabError::ExtentUnavailable`, and no clipped image is uploaded
  (`slab.rs:25`, `slab.rs:129-135`, `viewport.md:299-300`).
- A blend with no slab pipeline, including labelmap edge projection:
  `SlabError::BlendUnavailable` before the image is read
  (`slab.rs:21-22`, `slab.rs:120-121`).
- Tier C: `SlabError::TierCUnavailable` before the image is read. The reason
  is stated by the provider: "the slab viewport is unavailable on tier C,
  which holds no device" (`slab.rs:19-20`).
- A VOI chain that has no section 18.4 uniform (a Modality or VOI LUT
  Sequence): the GPU slab path reports unavailable rather than re-typing the
  window, per the established rule for `VoiParams::from_chain`
  (`docs/lld/feature-availability.md:31`,
  `examples/folder-viewer/src/use.html:799`).

Compatibility: existing S46 to S48 viewer workflows remain reachable and
unchanged. The stack route, window presets, links, marks and conformance
controls are not modified. At the defaults the slab cell is F-203's plane
cell, so F-203's per-frame tool refusals in an MPR cell
(`.claude/plans/F-203-design.md:315-317`) apply to a slab cell unchanged,
and a series that refuses the volume keeps its stack view.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Slab route post-pass, local route | `Volume::slab_plane` (`slab.rs:61`), `Volume::slab_samples` (`slab.rs:126`) | Thickness in mm, blend from the control, the F-203 volume cache holds the volume | `SlabImage` or `SlabThickness`, `SlabNormal`, `PlaneOutOfRange` |
| Slab viewport, browser, tier A and B | `RenderGraph::show_slab` (`graph.rs:4177`) over `slab.wgsl` | Blend from the control, `VoiParams` from the chain, extent against `Caps::max_tex_3d` | Reduced and windowed pixels, or `SlabError` by name |
| Blend change control | `mark_slab_blend` (`graph.rs:4283`), the `slab_blend` override (`slab.wgsl:12`) | Same staged textures | Data dirt, one re-render, no re-upload (`render-graph.md:374-375`) |
| Window and preset controls in a slab cell | The one `LutChain` (`volumes.md:257-259`), applied once after the reduction (`slab.wgsl:67`) | Same chain as the stack route | Same window result as the stack route on the same value |
| More matrix row and the slab section | The reachable viewer controls | Single-viewer inventory | `more.html:167` and `more.html:390-406` updated to the delivered state |
| Existing MPR plane consumers of F-203 | F-203's plane route, unchanged | A slab cell at defaults behaves as a plane cell | No change to F-203's outputs |

The owner of units is the provider: thickness and `step_mm` are millimetres,
indexes are voxels, `Present(f32)` is the stored container number and display
codes exist only after the one VOI following the reduction
(`.claude/plans/F-054-design.md:173`). The owner of the sample-count
conversion is `slab_samples` (`slab.rs:134-146`), not the page, and the page
never computes a sample count. Selection and state transitions are the page's
per-cell controls, same as F-203's orientation mode.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| MPR cell, slab control set | Thickness and blend submitted | Slab grid staged, slab pass draws the reduced plane | `SlabThickness` or `SlabNormal` keeps the cell's current plane |
| Slab cell, blend changed | New blend on the same samples | Textures kept, data marked dirty, one re-render | Labelmap edge projection is `BlendUnavailable` and does not draw composite (`slab.rs:120-121`) |
| Slab cell, thickness changed | New thickness, new sample count | New grid staged, old staged textures dropped on success | A failed upload drops the staged textures and keeps the last binding (`graph.rs:4171-4172`) |
| Slab cell, source or series changes | New file id set or `/forget` | F-203's generation discard applies to the slab request as to the plane request | No stale slab from the old series is drawn |
| Tier C browser or no adapter | Slab control used | The cell reports the slab unavailable by name and keeps the plane view | No CPU substitute image is produced (D-07, `DEVIATIONS.md:113-115`) |
| Equal slab request repeated | Same bytes, same blend | No new texture allocation, no dirt (`graph.rs:4169-4170`, `render-graph.md:374`) | Not an error, not a re-upload |

Invariants that span consumers: the sample grid is produced once by
`slab_samples` and every consumer, the page included, treats an absent column
as absent in every slot (`slab.rs:210-224`, `volumes.md:253-255`). The
reduction and the window never swap order (`slab.wgsl:67` reduces, then one
`lut_chain` call). One `queue.submit()` per frame still holds: a dirty slab
and a dirty stack in one tick submit once (`render-graph.md:376`).

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Staged slab value and mask textures | The graph's slab staging (`graph.rs:5281-5492`: `pre_apply_slab`, `stage_slab`, `slab_mask_bytes`, `slab_value_bytes`) | The staged sample bytes and blend, not the viewport address | The tick encoding this viewport after a successful upload (`graph.rs:4166-4167`) | A failed upload drops the staged textures and keeps the last binding (`graph.rs:4171-4172`) |
| The cell's visible slab | The slab pass fragment (`slab.wgsl:51-71`) | The staged pair plus the blend override | The present pixel written through the loaded colour target | An absent pixel discards before any value load and the previous colour stays (`slab.wgsl:63-66`, `viewport.md:302-304`) |
| The F-203 volume cache entry | F-203's route, unchanged | `VolumeKey { series }` plus the id set and page token (`.claude/plans/F-203-design.md:227-236, 295-305`) | The cached volume the slab grid is sampled from | Both `/forget` forms invalidate, a gone id refuses 410 before decode |

Browser or device setters this story touches: the OffscreenCanvas context
configuration and any new wasm slab surface's canvas binding, only if Open
question 1 resolves to the browser GPU route. An identical repeated slab
request with equal bytes and the same blend does not allocate again and does
not mark dirt (`graph.rs:4169-4170`), but equal arguments are not proven
harmless by that rule alone: the acceptance inventory carries a duplicate
request control. Failure after staging and before publication is the
failed-upload branch above, and the test injects it and then retries,
checking the last valid view survived. A refused request never replaces the
last usable mode: a blend or thickness refusal leaves the cell's previous
plane drawn, and a valid draw after an incompatible request returns the cell
to service both before and after settlement.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | In the canonical viewer, set a slab thickness and switch composite, MIP, MinIP and average on a local series. The cell redraws each time with the reduced plane. At thickness 0 and composite the cell shows exactly the F-203 plane | Browser case `f-253-primary` in `examples/folder-viewer/tests/browser/`, permanent selector | A text-only panel, a detached demo, or a control disconnected from the provider counted as usable | integrated browser |
| AC2 | Thickness to sample count through projected spacing, hand-computed. Volume spacing [1.6, 0.8, 10.0] as in F-203's fixture, ordered column, row, gap. Axial slab, normal the third axis, step 10.0 mm: thickness 5.0 gives half 2.5 and sample count 1, thickness 25.0 gives half 12.5 and t in {-1, 0, 1}, count 3. Coronal slab, normal the second axis (`slab.rs:89-99`), step 0.8 mm, thickness 5.0: ratio 3.125, steps 3 because 2.4 <= 2.5 and 3.2 > 2.5, count 7. Inclusion is `abs(t * step_mm) <= thickness_mm / 2` (`slab.rs:117`, `slab.rs:285-311`) | Route or crate fixture over the assembled volume, asserted against `SlabImage.sample_count` and `step_mm` | A walker stepping by `SpacingBetweenSlices` or `SliceThickness` (neither tag is read, `slab.rs:2-5`), or a thickness conversion that floors without the inclusive half window | implementation |
| AC3 | Hand-computed reduction and the average's rounding rule. Stored column 0, 30, 300, slope 1, intercept 0: MIP 300, MinIP 0, average (0 + 30 + 300) / 3 = 110 in f32, composite the centre sample 30, then one window. The provider's rule is `sum / f32(depth)` in f32 with no rounding before the single `lut_chain` (`slab.wgsl:37-41`, `slab.wgsl:67`) | GPU readback through the slab pass, the tier B readback pattern where "The readback is the test" (`tier_b.rs:7`) | Window-then-average, which the existing fixture pins at 95 against the correct 110 (`crates/ocelli-volume/tests/slab.rs:135-151`), or an integer-rounded mean | integrated, GPU adapter required |
| AC4 | Negative slope swaps MIP and MinIP. Slope -1, intercept 1000 over stored 0, 30, 300: the value texture holds modality values 1000, 970, 700 (`render-graph.md:356-358`), so MIP selects 1000, which is stored 0, and MinIP selects 700, which is stored 300 | Same GPU readback fixture with a negative-slope series | Reducing stored samples and windowing after, which selects stored 300 for MIP, the quietly wrong texel | integrated, GPU adapter required |
| AC5 | A column with any absent sample is absent in every slot, the mask texel is 0, the fragment discards and the previous colour stays (`slab.rs:210-224`, `slab.wgsl:63-66`) | Fixture with one absent slice under the slab, plus the browser refusal-retry case observing the kept view | Reducing the samples that did land, or painting absent as a stored zero or black (`volumes.md:253-255` forbids both) | implementation and integrated browser |
| AC6 | Rotated direction cosines are part of the step. Columns (0,1,0), (0,0,1), (1,0,0), spacing [2, 4, 8], patient Z normal: step 4.0 mm, index step (0,1,0), not 8.0 along (0,0,1). This is the sprint defect class's voxel-index-order case (`CURRENT_SPRINT.md:61`) | Regression row `crates/ocelli-volume/tests/slab.rs:155-186` plus a route-level assertion that the reply's `step_mm` follows the cosines | Sampling in voxel index order while calling the result patient space. Cites PS3.3 C.7.6.2.1-1 for the direction cosines | implementation |
| AC7 | On tier C, or with no adapter, the slab control names the unavailability, reason "which holds no device" (`slab.rs:19-20`), and the cell keeps its last valid plane. No CPU substitute image | Browser case with the declared forced-refusal control, and an external tier C host observation where one is available | A counterfeit CPU fallback, a silent composite, or a redraw of the single centre sample presented as the slab | integrated browser and external |
| AC8 | Refusal and recovery: a non-finite or negative thickness refuses `SlabThickness` (`slab.rs:131-140`), an extent above `max_tex_3d` refuses `ExtentUnavailable` with no clipped upload (`slab.rs:129-135`, `viewport.md:299-300`), a failed upload keeps the last binding and a retry succeeds (`graph.rs:4171-4172`) | Browser case `f-253-refusal-retry`, plus the injected failure between staging and publication | A partial commit, a clipped image, or a refusal that blanks the cell | integrated browser |
| AC9 | Lifecycle: change the source, the viewport selection and the frame while a slab request is pending, release and reopen, and repeat one equal request | Browser case `f-253-ownership` over the actual surface identity and F-203's generation discipline | A settled cache or late reply bypassing generation validation, a duplicate texture allocation, or a double release | integrated browser |
| AC10 | A blend change keeps the staged textures and marks data dirty, one re-render, no re-upload (`graph.rs:4170-4171`, `render-graph.md:374-375`). A window change in a slab cell is a uniform update, not a re-upload | Graph test observation plus the browser case counting renders | A control that re-stages the sample grid on blend or window change | implementation and integrated browser |
| AC11 | Existing S46 to S48 workflows, F-203's MPR suites and the stack route still pass on the stacked tree | The permanent suites | A slab control that breaks another source kind, the links, marks, presets or conformance flows | integration |
| AC12 | The More matrix row and the slab section state the delivered capability, its limits and the tier answers, and the single-viewer inventory names the workflow | `more.html:167` and `more.html:390-406` updated, checked by the inventory test | Library-only status passed off as viewer availability, or an unavailable mode listed as drawn | integration |
| AC13 | On the remote route the slab control names the unavailability instead of drawing a weaker copy, riding the consolidated F-203 cut | Browser case over a DICOMweb source | A remote slab drawn through an undeclared surface, or a silent no-op | integrated browser, contingent on Open question 2 |
| AC14 | The changed display path keeps its measured performance evidence: `viewer.scroll_rate`, `viewer.window_step` and `viewer.resident_memory` before and after on the final tree, raw observations, no threshold (`tools/bench/subjects.json:188-223`) | The named subjects, release build, idle host | A debug-build timing, an unrun measurement claimed green, or a new performance axis claimed without its instrument first | external, idle host, recorded as open evidence when the host is busy |

## Approach

The smallest implementation in terms of the transcribed source. Steps 1 to 4
hold under any resolution of Open question 1, step 5 is the recommended
resolution:

1. Write the AC2, AC5 and AC6 fixtures first against the existing
   `ocelli-volume` API, extending the patterns of
   `crates/ocelli-volume/tests/slab.rs`. If any hand-computed row fails, the
   defect is in the plan or the crate and the plan stops for review before
   any viewer code. No tolerance changes and no new numeric rule.
2. Extend the F-203 route with the slab request: `thickness_mm`, the blend,
   the `slab_plane` and `slab_samples` calls on the cached volume, and the
   named refusals. The route owns no new arithmetic.
3. Add the page controls to the MPR cell: thickness in millimetres and the
   four-blend selector, riding the existing batch discipline
   (`page.html:9405-9410`).
4. Wire the refusal, recovery and lifecycle browser cases
   `f-253-primary`, `f-253-refusal-retry` and `f-253-ownership`.
5. The presentation surface for the reduction, per Open question 1's
   recommended answer: new `ocelli-wasm` exports that wrap the existing graph
   slab pass, `show_slab`, the blend mark and the tick, beside the session
   and canvas exports that already exist (`canvas.rs:75-99`, `canvas.rs:785`,
   `session.rs`). The wasm crate already holds the full GPU session
   machinery: the adapter and context and graph fields (`canvas.rs:35-37`),
   the adapter opening (`canvas.rs:209-216`) and the graph construction
   (`canvas.rs:254-257`). The sample grid crosses to the browser as one
   transferred buffer the way frames already cross
   (`render-worker.js:12-14`, the view built inside `bulk.ts`), and
   JavaScript never reduces or windows anything. The wasm size budget gate
   (`bin/ocelli.sh wasm`) measures the growth before and after.

Rejected alternatives:

- A host reduction in the route post-pass, in the viewer server or anywhere.
  It duplicates the shader's reduction formula, which F-054's plan refused
  beside the shader (`.claude/plans/F-054-design.md:171`), and the allocation
  note rules it out for this story (`allocation.json:5570`).
- A server-native GPU presentation: the graph renders into surfaces and
  grouped targets, and the only readbacks in the crate are the test paths.
  "The readback is the test. It is not a product path"
  (`tier_b.rs:7`) and the probe's rule "Nothing is read back"
  (`probe.rs:21-24`) state why a product readback is a new boundary the plan
  does not open.
- Re-using F-203's plane reply for a slab. The plane post-pass serves one
  reslice, while a slab serves a sample grid whose reduction is a shader
  decision. Serving the centre sample as a plane reply would silently
  present composite as MIP, the substitution D-07 forbids.
- A separate demo page. Refused by the operator's one-viewer ruling.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:441`: F-203 and F-054.
Status at planning: F-054 is done (`BACKLOG.md:207`), F-203 is pending in S49
(`BACKLOG.md:430`). Same-sprint dependencies must be done before the consumer
starts, as `/start-feature` requires. A source review or partial checkpoint
does not satisfy that precondition.

Source-level dependencies: the route reuses F-203's volume cache, conversion
and post-pass structure in `examples/folder-viewer/src/serve.rs` and
`preview.rs`, the slab providers in `crates/ocelli-volume/src/slab.rs`, the
graph slab pass in `crates/ocelli-render`, and, on the recommended route, new
exports in `crates/ocelli-wasm`. The browser page gains its controls in
`page.html`.

Files that cannot have concurrent writers: `serve.rs` (the slab request
joins the route F-203 is adding), `page.html` (controls), `more.html`,
`use.html`, the new crate fixture file, the new route test file, the new
browser case and, on the recommended route, `crates/ocelli-wasm/src/canvas.rs`
and `tools/bench/subjects.json` if a slab subject is approved. F-203, F-251,
F-252 and F-254 all touch `page.html` and `serve.rs` in this sprint, so the
implementation order and the shared-page rule of the sprint plan apply.

Resources: the GPU observations need one adapter slot. The existing GPU test
files (`crates/ocelli-render/tests/shared_target.rs:43` uses `SlabImage`
through the graph) are the pattern for the readback fixture. No ledger is
written by this story. The wasm size budget is measured by
`bin/ocelli.sh wasm` when the boundary changes.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check` and
`bin/ocelli.sh test` for `ocelli-volume`, `ocelli-render` and, on the
recommended route, `ocelli-wasm`, then `bin/ocelli.sh clippy` and
`bin/ocelli.sh fmt`. The GPU readback fixture runs wherever the existing GPU
graph tests run, on an adapter, not on a busy-machine substitute.

Final required profile and configuration: the feature profile runs once on
the final staged integration tree, after staging and before recording, with
`OCELLI_AGENT` set. Evidence records the exact source tree, the selected
tests, direct exit codes read from the command, and the observations.

Evidence reuse: F-054's fixtures
(`crates/ocelli-volume/tests/slab.rs`, fixture file
`crates/ocelli-volume/tests/fixtures/f054_mip_stored_0_200.txt`, named at
`tests/slab.rs:19`) are reused as regression rows, not extended silently.
F-203's route tests and browser case are reused for the series identity,
generation and refusal machinery. The cornerstone mapping
(`planarVolumeSliceBlendMode.js`) is the parity reference for the blend to
slab-type direction, not a numeric oracle, because the composite divergence
is named.

What invalidates evidence: any provider, tolerance, plan status or boundary
change after the run. A wasm boundary change re-runs `bin/ocelli.sh wasm`
against the recorded budget.

Performance policy: no threshold. The named subjects are re-measured on the
final tree and the raw observations recorded. A measurement that needs an
idle host or the F-216 host class is recorded as open evidence, never passed
on a busy machine, as the operator's ruling states. A missing observation
does not become a passed row.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, and only if Open question 1 resolves to
  the recommended browser GPU route. The route and fixture work touches no
  boundary.
- Pixels across the boundary: no final image crosses. The sample grid crosses
  inbound as one transferred buffer the way frames already cross
  (`render-worker.js:12-14`), and the reduction and window run in Rust and
  WGSL only. JavaScript never interprets a sample.
- Render-loop allocation: none. The graph's equal-bytes rule keeps a repeated
  slab from re-allocating (`graph.rs:4169-4170`), blend changes reuse staged
  textures (`graph.rs:4170-4171`), and slab requests ride the page's one
  batched request per animation frame (`page.html:9405-9410`).
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): full, through the existing slab pipelines
  (`slab.rs:48-56`) and `show_slab`, subject to `max_tex_3d`
  (`SlabError::ExtentUnavailable`) and the section 18.4 uniform rule for the
  chain (`feature-availability.md:31`).
- Tier B (WebGL2): full, the same shader as tier A (`viewport.md:304`),
  through wgpu's downlevel profile, with the 256 3D-texture floor of HLD
  section 7 making `ExtentUnavailable` more likely, not a degraded image.
- Tier C (CPU): unavailable, stated precisely. The provider's own reason:
  "the slab viewport is unavailable on tier C, which holds no device"
  (`slab.rs:19-20`), refused before the image is read. The CPU present path
  that does exist, F-X004's `present_cpu_plane`, presents reslice samples and
  not a slab: "F-X004 does not present a slab" (`viewport.md:306`), and no
  CPU reducer exists by ruling (`allocation.json:5570`,
  `.claude/plans/F-054-design.md:171`, `more.html:405`). The sample grid
  remains available on the host (`viewport.md:305`), which is what the route
  still computes and what the fixtures pin. Cornerstone's own CPU planar path
  also discards slabThickness (`CpuVolumeSliceRenderPath.js:186`), so the
  unavailability is not a departure from the 5.8.2 floor on the planar path.
  The last valid view is preserved on every refusal.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC2 thickness conversion. Volume spacing [1.6, 0.8, 10.0], built through `group_volumes` and `Volume::construct` as `crates/ocelli-volume/tests/construct.rs:48-66` builds frames. Axial thickness 5.0: `step_mm` 10.0, `sample_count` 1. Axial thickness 25.0: count 3, sample slots ordered most negative step to most positive (`slab.rs:35-36` documents the order). Coronal thickness 5.0: `step_mm` 0.8, count 7. Cites PS3.3 C.7.6.2 Table C.7-10 for PixelSpacing and the projected spacing rule `volumes.md:240-244` | new file in `crates/ocelli-volume/tests/` |
| fixture | AC3 and AC4 reduction values with readback. One column, stored 0, 30, 300 in a u16 container, slope 1 and -1 variants, window centre 150 width 300. Hand values: MIP 300, MinIP 0, average 110, composite 30 on the positive slope. On slope -1 with intercept 1000 the modality column is 1000, 970, 700 and MIP is 1000, MinIP 700. The average is `sum / f32(depth)` compared by exact bits against the hand expression, per `slab.wgsl:37-41`. Cites PS3.3 C.11.2.1.2 for the LINEAR window and PS3.3 C.7.6.2 for the geometry | `crates/ocelli-render/tests/`, beside the existing graph GPU tests (`shared_target.rs`) |
| fixture | AC5 absence. A slab whose column touches one missing slice: every slot `PlaneSample::Absent` (`slab.rs:210-224`), mask 0, fragment discard, previous colour preserved. Cites `volumes.md:253-255` | same render test file |
| fixture | AC6 rotated cosines. Regression on `crates/ocelli-volume/tests/slab.rs:155-186` plus the route-level `step_mm` assertion. Cites PS3.3 C.7.6.2.1-1 | existing file and the route test |
| unit | Refusals: `SlabThickness` on non-finite, negative and overflowing thickness (`slab.rs:131-146`), `SlabNormal` on a zero normal (`slab.rs:124-125`), `BlendUnavailable` for labelmap edge projection without binding composite (`slab.rs:120-121`), `ExtentUnavailable` above `max_tex_3d` (`slab.rs:129-135`), `TierCUnavailable` before the image is read | `crates/ocelli-render` tests |
| route | The slab request's reply shape, series identity and both `/forget` invalidations, the modality-agreement refusal before construction, generation discard on source change, and the duplicate equal request that does not re-stage | `examples/folder-viewer/tests/`, new file beside F-203's route test |
| browser | AC1, AC7 to AC10 and AC13: the named cases `f-253-primary`, `f-253-refusal-retry`, `f-253-ownership`, the tier C forced-refusal control and the remote refusal | `examples/folder-viewer/tests/browser/`, new case file |
| regression | AC11 suites and the F-054 fixture file reused as-is | existing permanent suites |

## Parity surface covered

The Appendix B "Blend modes" row, 5 modes
(`docs/hld/B-parity-surface.md:26`). This story can establish observations
for the three reduction modes, MIP, MinIP and average, and for composite on
the slab pass, against cornerstone3D 5.8.2. It cannot establish the labelmap
edge projection row: that blend is uncompiled on the slab pass
(`slab.rs:44`, `render-graph.md:361-363`) and belongs to the segmentation
stories.

Named divergences, not parity claims:

- Composite on the slab pass is the centre sample (`volumes.md:257`,
  `slab.wgsl:18-20`), while cornerstone's planar path maps COMPOSITE to a
  MEAN slab (`planarVolumeSliceBlendMode.js:11-12`). The ocelli rule is kept.
- Cornerstone clamps thickness to a 0.05 mm floor
  (`planarVolumeSliceBlendMode.js:31-36`, `constants/rendering.js:2`). This
  story keeps the provider's own 0 acceptance and its single centre sample
  (`volumes.md:247`).

## Deviations

None. The tier C unavailability is not a new deviation: it is D-07's declared
answer applied to an existing provider ruling, and the allocation note states
that D-07 requires no new CPU reducer (`allocation.json:5570`). If Open
question 1's resolution needs a boundary change, that is a scope decision for
the operator, not a deviation row, unless the review finds one.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/feature-availability.md`: one declaration row for the showcase
  slab controls, with the tier A, B and C answers this plan states.
- `docs/lld/benchmarks.md`: only if a new slab subject is approved under Open
  question 3.
- `docs/lld/cache.md`: no change expected. The slab samples F-203's volume
  cache and adds no cache.
- `docs/lld/viewport.md` and `render-graph.md`: no library behaviour change,
  so no change expected unless the review finds the showcase route needs a
  documented note here.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the matrix row at `more.html:167`
  and the slab section at `more.html:390-406` move from "Not yet in the
  viewer" to the delivered state, keeping the tier C sentence
  (`more.html:405`) accurate either way.
- `examples/folder-viewer/src/use.html`: the sentence pointing reslice, slab
  and fusion at the More page (`use.html:931`) stays true. The slab controls'
  user-facing how-to joins the viewer's controls section if the review wants
  one, decided at implementation.
- `README.md`: no change expected. The README does not inventory viewer
  controls today (grep finds no slab mention in `README.md`), and the More
  page is the feature inventory.

## Open questions

1. Where the showcase's slab reduction runs. The only reduction
   implementation in the tree is the GPU shader (`slab.wgsl:17-42`), no CPU
   reducer may be added (`allocation.json:5570`,
   `.claude/plans/F-054-design.md:171`), and the showcase has no GPU
   presentation surface today: the local route paints server bytes
   (`page.html:7302`), the remote worker never requests an adapter on the
   normal route (`render-worker.js:9-11`), and the wasm crate exposes no slab
   export. Affects AC1, AC3, AC4, AC7, AC13 and the tier rows. Options:
   - Recommended: a browser GPU slab viewport for local sources, through new
     `ocelli-wasm` exports wrapping the existing graph slab pass. The wasm
     crate already holds the adapter, context and graph machinery
     (`canvas.rs:35-37`, `canvas.rs:209-216`, `canvas.rs:254-257`), so the
     exports are thin, the reduction stays single, and the tier rows above
     hold as written. Trade-off: new boundary surface, measured against the
     wasm size budget, and a second presentation path in the page beside
     `paintGrey`.
   - Amend the allocation note and F-054's ruling to permit one host reducer
     beside `slab_samples` in `ocelli-volume`, served through the F-203 route
     and painted as bytes. Smallest surface and identical on all tiers, but
     it duplicates the reduction formula, makes tier C available, and
     overturns two recorded rulings, so it is the operator's call and not
     this plan's.
   - Server-native GPU with a product readback path. Rejected by this plan:
     "The readback is the test. It is not a product path" (`tier_b.rs:7`) and
     "Nothing is read back" (`probe.rs:21-24`).
   Decision owner: operator, consolidated with F-203's Open question 1, which
   holds the same volume-family presentation cut for the remote route
   (`.claude/plans/F-203-design.md:644-671`). Consequence of deferral: this
   plan stays draft on that point alone. If the operator picks the host
   reducer instead, AC3's and AC4's evidence moves from GPU readback to the
   route fixture, and the tier C row becomes available through the declared
   provider, with `viewport.md:306` and `more.html:405` updated.
2. The remote route cut, joined to F-203's consolidated question. This plan
   names remote slab unavailable by name (AC13) and does not schedule wasm
   work for it. Same owner, same consequence.
3. A slab-specific benchmark subject. The story changes the display path for
   slab cells, and the operator's ruling requires an instrument before any
   new performance axis is claimed. Option: one subject, `viewer.slab_change`
   or similar, registered in `tools/bench/subjects.json` with a runner,
   measured in the end-of-sprint batch with no threshold, in the pattern of
   F-203's ruling 5 (`.claude/plans/F-203-design.md:679-681, 704-707`).
   Otherwise AC14 covers the story with the existing subjects. Decision
   owner: operator with the design review. Consequence of deferral: no
   slab-specific timing claim is made, which AC14 already forbids.
4. The thickness control's maximum. The provider refuses only non-finite,
   negative and overflowing thickness (`slab.rs:131-146`), and the practical
   ceiling is where `ExtentUnavailable` begins at the device's `max_tex_3d`
   (`slab.rs:129-135`). The plan offers no user-facing maximum beyond those
   refusals. If the review wants a stated cap in the control, it is a
   one-line scope addition with its own refusal text. Decision owner:
   operator with the design review. Consequence of deferral: the control
   relies on the named provider refusals, which AC8 pins.


## Lead rulings after the current-tree design review, 2026-11-29

The review (.claude/reviews/F-253-design-pass-S49-current.md) found the plan written against F-203's removed native `/mpr` route. The operator started F-253 in S49 on 2026-11-29. The plan is redesigned against the GPU route F-203 delivered, and these rulings settle the five blocking questions.

- **Q1.** A new `slab` message kind, so F-203's `plane` contract stays fixed. The redesign names its exact key list. Thickness 0 never reaches the slab path: it stays on F-203's plane path on every tier.
- **Q2.** Tier C refuses every blend at a thickness above 0 by name, consistent with `present_slab`, and a thickness 0 cell still draws F-203's tier C plane. cornerstone3D 5.8.2 throws for a slab under CPU rendering, so this is at the floor.
- **Q3.** A second render row per cell, registered at that cell's first slab request, with a named capacity refusal at the same cell limit F-203 already holds.
- **Q4.** The thickness is refused before any allocation, against the sample count's ceiling from the adapter's `max_texture_dimension_3d` and a host byte budget the implementer measures and pins in a test. The control shows the maximum derived from the same rule.
- **Q5.** Oblique slabs are in scope, because F-203 draws oblique planes and cornerstone slabs them, and leaving them out falls below the floor. On a slab cell at a thickness above 0, the probe refuses by name, as F-203 refuses per-frame tools on an MPR cell, and the More page names that gap against cornerstone.
- Every defect and smell in the review is applied in the redesign, its amendment text taken as the starting point and re-verified on the tree. AC4's windows are replaced with the review's hand-computed values per PS3.3 C.11.2.1.2.1, recomputed by the redesigner. The estimate is redone for the delivered route.
