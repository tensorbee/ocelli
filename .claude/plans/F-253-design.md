# F-253, MIP, MinIP and average slab controls in the showcase

**Status**: draft
**Epic ref**: E38.48
**Sprint**: S49
**Estimate**: 6w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The operator started F-253 in S49 on 2026-11-29. This plan is redesigned
against the browser WebGPU route F-203 delivered on `sprint/s49` at
`40cc0b87`, source tree `4211eae913a9031a6a6d6da5cb9415c6c602d3e6` on
`work/f-253-glm-s49` at `aa90783a`. Every tree citation below was read on
that tree. The estimate is a provisional lead engineering estimate, not
measured capacity or a calendar promise, and its reasoning is under Approach.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, line 20, the tier contract:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/05-rendering.md`, section 7, line 28, quoted exactly as the file
holds it, including its dashes:

```text
- **Blend modes are shader variants** — composite, MIP, MinIP, average — selected by specialisation constant rather than branching per fragment.
```

`docs/hld/DEVIATIONS.md:113-115`, D-07, the tier C rule:

```text
a feature that cannot run on the resolved tier reports unavailable, and never
silently produces a different answer.
```

`docs/hld/B-parity-surface.md:26`, Appendix B, the blend mode row. The
appendix says v5.8.9, which D-11 records does not exist
(`docs/hld/DEVIATIONS.md:28`), so the pinned reference is 5.8.2:

```text
| Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
```

DICOM PS3.3 C.7.6.2.1.1, the image plane equation the volume crate states
for `ObliquePlane` (`crates/ocelli-volume/src/ortho.rs:14-19`):

```text
Pixel `(c, r)` is `origin + c * column_mm * row + r * row_mm * column`.
`column_mm` multiplies the row cosine. `row_mm` multiplies the column
cosine. The cosines are not renormalised. `origin` is the centre of pixel
`(0, 0)`.
```

The plane normal of PS3.3 C.7.6.2.1.1 is the row direction cosine crossed
with the column direction cosine. This plan uses that order for every slab
normal.

DICOM PS3.3 C.11.2.1.2.1, the LINEAR VOI function every display value
below is computed with, for window centre `c`, width `w` and output range
`ymin` to `ymax`:

```text
if (x <= c - 0.5 - (w-1)/2), then y = ymin
else if (x > c - 0.5 + (w-1)/2), then y = ymax
else y = ((x - (c - 0.5)) / (w-1) + 0.5) * (ymax - ymin) + ymin
```

`docs/lld/volumes.md:358-381`, "Thick slab", the step, inclusion, absence
and reduction rules:

```text
`Volume::slab_samples` then walks along the patient normal. `M` is the
matrix whose column `i` is `spacing[i] * direction.col(i)`. `d` is the
inverse of `M` times the unit normal. The step in millimetres is
`1 / length(d)`. The index step is `d / length(d)`. It is not
`SpacingBetweenSlices` and it is not `SliceThickness`.

Integer `t` is included when `abs(t * step_mm)` is within half the
thickness. `t = 0` is the centre. Thickness 0 is that one sample.

Each included index is one `sample_at` call. A pixel with any absent
sample is `PlaneSample::Absent` in every slot of its column. It is not
stored zero and it is not a reduction of the samples that did land.

Composite display is the centre sample. MIP, MinIP and average reduce the
stored samples and then apply the existing VOI once. That window is
`LutChain` in `ocelli-pixel`. This crate does not keep a second copy.
Display of the column is `RenderGraph::show_slab`.
```

`docs/lld/render-graph.md:353-363`, "Thick slab", the pipeline and slope
rules:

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

The two LLD statements reconcile through that last sentence. The shader
comment (`crates/ocelli-render/shaders/slab.wgsl:1-10`) and the reduction
(`slab.wgsl:17-42`) follow `render-graph.md`, and AC4's fixture decides the
negative slope case by it.

`docs/lld/viewport.md:329-330`, "Thick slab", the tier C rule:

```text
Tier C does not draw a slab. The sample grid remains available on the host.
F-X004 does not present a slab.
```

The operator's allocation note for this story,
`docs/sprints/allocation.json:5570`:

```text
F-203 slab remainder. No new CPU reducer is required by this story or by D-07.
```

F-054's plan, `.claude/plans/F-054-design.md:171`, ends: "No host production
reducer is added beside the shader."

The operator's GPU route ruling, `.claude/plans/F-203-design.md:1677-1682`
and `1725-1727`: the showcase presents GPU render-graph features "through
browser WebGPU via `ocelli-wasm`'s existing canvas `RenderGraph`, with new
exports for the volume passes", which "SUPERSEDES the native `/mpr` route",
and "The slab, fusion and segmentation passes are their own stories'
exports on the same module."

Cornerstone3D 5.8.2, the parity reference. The installed copy is
`tools/oracle/node_modules/@cornerstonejs/core` in the main checkout
(`package.json` version 5.8.2). The worktree holds no `tools/oracle/node_modules`,
so these were read in the main checkout, paths relative to that package's
`dist/esm/`:

- The five blend modes, `enums/BlendModes.js:5-9`.
- The generic planar viewport's mapping,
  `RenderingEngine/GenericViewport/Planar/planarVolumeSliceBlendMode.js:4-18`:
  MAXIMUM_INTENSITY to `SlabTypes.MAX`, MINIMUM_INTENSITY to `SlabTypes.MIN`,
  AVERAGE_INTENSITY and COMPOSITE both to `SlabTypes.MEAN`, labelmap edge to
  `SlabTypes.MAX`. Its `resolveSlabThickness` (`:31-36`) returns 0 for a
  non-number or non-positive thickness and otherwise
  `Math.max(slabThickness, RENDERING_DEFAULTS.MINIMUM_SLAB_THICKNESS)`,
  where that constant is `5e-2` (`constants/rendering.js:2`).
- The generic planar CPU path drops the slab thickness from its props
  (`RenderingEngine/GenericViewport/Planar/CpuVolumeSliceRenderPath.js:186`).
- The classic volume viewport's `setSlabThickness` raises any thickness
  below 0.1 to that 0.05 constant (`RenderingEngine/VolumeViewport.js:340-343`)
  and applies the slab through actor clipping planes (`:350-357`), so its
  sampling along the normal is the vtk mapper's.
- The classic volume viewport refuses CPU rendering outright:
  `throw new Error('VolumeViewports cannot be used whilst CPU Fallback Rendering is enabled.')`
  (`RenderingEngine/BaseVolumeViewport.js:349`).

## What the specification does not cover

The HLD names the blend modes and the tier contract. It names no viewer
surface, no slab frame for a viewer's named or oblique plane, no camera for
the slab pass, no thickness ceiling and no refusal text. This plan makes
these decisions:

1. Where the reduction runs. Settled by the operator's GPU route ruling of
   2026-11-24 (`F-203-design.md:1675-1727`): in `slab.wgsl` through
   `RenderGraph::show_slab`, inside the volume module, with new exports in
   `crates/ocelli-wasm/src/volume.rs` only (decision D2). The sample grid is
   computed in the worker's linear memory from the resident volume and
   uploaded to the device from there. No sample crosses to JavaScript.
2. The slab frame for F-203's planes. `Volume::slab_plane(OrthoPlane)`
   (`crates/ocelli-volume/src/slab.rs:61-113`) is the voxel-index frame with
   no display flips, so it is not F-203's plane. F-203 resolves every plane
   to an `ObliquePlane` geometry in `resolve_plane`
   (`crates/ocelli-wasm/src/volume.rs:2825-2856`): named planes through
   `named_plane` (`ortho.rs:379`), which signs the display axes by
   cornerstone's `MPR_CAMERA_VALUES` flips (`ortho.rs:348-353`, `427-429`),
   and the oblique through `oblique_plane` (`ortho.rs:544`). This plan adds
   two frame constructors in `ocelli-volume`, one exact for a named plane and
   one for an `ObliquePlane`, so named and oblique slabs share F-203's
   geometry (slice 1).
3. Exact named steps. A named plane's samples sit on integral indexes, and
   `sample_at` reads a corner past the last index as absent when its weight
   is non-zero (`ortho.rs:236-284`). A matrix-inverse step with a rounding
   residual on another axis would therefore make the last row or column of a
   complete volume absent. This plan adds one exact branch to `step_along`
   (`slab.rs:247`): a normal bit-equal to plus or minus one volume axis
   direction steps along that axis by the signed unit index vector, with
   `step_mm` that axis's spacing times the f64 length of that direction.
   That is the existing formula evaluated exactly, because `M e_a` is
   `spacing[a] * direction.col(a)` by the definition of `M`, so no new
   numeric rule enters.
4. The camera. The slab fragment indexes texels by framebuffer position
   (`slab.wgsl:58-62`) and has no camera binding. F-203 fits every GPU plane
   to its cell through `plane_camera` (`volume.rs:2962-2967`) and `set_view`.
   This plan gives the slab module the stack pass's camera at group 0
   binding 4 (`graph.rs:699`) through one shared WGSL snippet, so the fit
   arithmetic exists once (slice 2).
5. The second row and its surface. The ruling on Q3 gives each slab cell a
   second render row. A bound surface belongs to one graph row
   (`graph.rs:2486-2518`, one `AttachedSurface` per index), so this plan adds
   a surface handover in `ocelli-render` that moves the cell's one surface
   between its plane row and its slab row. Open question 1 asks the lead to
   confirm that mechanism.
6. The thickness control's units and ceiling. Millimetres, converted to a
   sample count only by `ocelli-volume` through the projected spacing
   (`slab.rs:1-5`). Neither `SpacingBetweenSlices` nor `SliceThickness` is
   read. No minimum floor like cornerstone's 0.05 mm is adopted, because
   thickness 0 is F-203's plane path. The ceiling is the ruling on Q4.
7. A named slab that leaves the volume. With exact named steps a named slab
   whose half thickness reaches past the first or last index has an absent
   sample in every column, so every pixel is absent. This plan refuses that
   request by name, the named-plane rule F-203 holds (`Background::Refuse`,
   `volume.rs:2826-2856`), and draws an oblique slab under F-203's
   `Background::Mask`. Open question 2 asks the lead to confirm.
8. The composite divergence. Cornerstone's generic planar path maps
   COMPOSITE to a MEAN slab, ocelli's slab composite is the centre sample
   (`slab.wgsl:18-20`). The ocelli rule is kept and named under Parity
   surface covered.

## Problem and reproducer

At source tree `4211eae913a9031a6a6d6da5cb9415c6c602d3e6`, run
`npm run dev`, open a local folder with a CT series on the Images page,
press the toolbar's MPR preset, which sets the 3 by 1 layout
(`examples/folder-viewer/src/more.html:359`), and look at a cell's Plane
control (`examples/folder-viewer/src/page.html:1021-1034`). It offers Stack,
Acquired, Axial, Sagittal, Coronal and Oblique, and two angle inputs. There
is no thickness and no blend control. The More matrix says so: "Not yet"
with "No thickness or reduction controls" (`more.html:167`), and the slab
section says "Not yet in the viewer. The library draws slabs on GPU tiers A
and B. CPU reduction is unavailable." (`more.html:396`).

The library capability exists: `Volume::slab_samples` (`slab.rs:126-186`)
produces the sample grid and `RenderGraph::show_slab` (`graph.rs:4401`)
presents it with four compiled blends
(`crates/ocelli-render/src/slab.rs:48-55`). Five gaps sit between those and
F-203's cell: a slab frame built from F-203's plane geometry, a camera on the
slab pass, a slab-pass row on the cell's surface, a ceiling checked before
the host buffer exists, and slab state in device-loss recovery.

The sprint's defect class applies directly: "F-203's MPR, F-253's slabs and
F-254's fusion resample a source volume, and the quietly wrong case is
sampling it in voxel index order while calling the result patient space"
(`docs/sprints/CURRENT_SPRINT.md:61`). A slab built on `slab_plane` instead
of F-203's flipped geometry, a slab stepped by a slice-spacing tag, or an
absent column drawn as a stored zero is that case, and each has a
hand-computed fixture below.

## Scope, API and compatibility

In scope, the local route, over F-203's volume worker:

- **`ocelli-volume`**, `crates/ocelli-volume/src/slab.rs` and a shared
  index transform in `ortho.rs`:
  - `pub fn named_slab_frame(volume: &Volume, name: PlaneName, index: u32) -> Result<SlabPlane, VolumeError>`.
    The still axis, display axes and flips come from the same private
    resolution `named_plane` uses, refactored into one helper both call, so
    the axis choice exists once. `origin_index` is the integral index of
    output pixel `(0, 0)` (`ortho.rs:477-489`'s rule), `column` and `row` are
    the signed unit index vectors of the display axes, `width`, `height`,
    `column_mm` and `row_mm` are `named_plane`'s, and `normal` is the still
    axis direction signed to agree with `row x column`. Refuses as
    `named_plane` does.
  - `pub fn oblique_slab_frame(volume: &Volume, plane: &ObliquePlane) -> Result<SlabPlane, VolumeError>`.
    `origin_index` is the plane origin under the index transform
    `fill_oblique` uses (`ortho.rs:188-192`), refactored into one private
    function that `fill_oblique`, `sample_world` (`ortho.rs:102-114`) and
    this constructor call, bit-identical to today. `column` is the linear part
    of that transform applied to `row * column_mm`, `row` the same for
    `column * row_mm`, `normal` is `row x column`, and the grid is the plane's
    own. Refuses `ObliquePlane` as `oblique_pixel_count` does.
  - The exact axis branch in `step_along`, item 3 above.
  - `pub fn slab_sample_count(&self, plane: SlabPlane, thickness_mm: f64) -> Result<u32, VolumeError>`
    and `pub fn slab_step_mm(&self, plane: SlabPlane) -> Result<f64, VolumeError>`
    over the existing private `step_along` and `included_steps`
    (`slab.rs:247`, `285`), and `pub fn slab_thickness_for(&self, plane: SlabPlane, steps: u32) -> Result<f64, VolumeError>`
    returning `f64::from(2 * steps) * step_mm`, the inclusion rule's inverse
    beside it. `slab_samples` calls the same helpers, so the conversion
    exists once and the worker never counts samples itself.
- **`ocelli-render`**:
  - One `CAMERA_WGSL` snippet holding `DeviceCamera`, the group 0 binding 4
    declaration and the device-to-image mapping now inline at
    `graph.rs:795-798`, included by `GRAPH_WGSL` and by `slab_module()`
    (`crates/ocelli-render/src/slab.rs:90-96`). The stack and plane output is
    unchanged.
  - The slab fragment maps its position through that camera before the
    texel bounds check and discards outside the value texture, as it does
    today for an out-of-range texel (`slab.wgsl:55-62`). Nearest texel only.
  - The slab uniform layout (`graph.rs:2027-2031`) gains binding 4 for the
    slot's camera buffer, and `stage_slab` binds it.
  - `set_view` (`graph.rs:2994`) admits `Pass::Slab` beside `Pass::Stack`
    (today `PassHasNoUniform` at `graph.rs:3008-3012`), nearest lane only.
  - `pub fn set_slab_blend(&mut self, id: ViewportId, blend: BlendMode) -> Result<(), SlabError>`,
    refusing tier C, an uncompiled blend and a row with no slab binding by
    the existing `SlabError` variants, keeping the held stamp's blend in step
    and marking data dirty. It replaces a host recompute on a blend change.
  - `show_slab` gains a caller identity stored beside the slab binding, and
    `pub fn held_slab(&self, id: ViewportId) -> Option<SlabTag>` reads it
    back, in the pattern F-203's ruling D2 after slice D review pass 9 gave
    `show_ortho` and `held_plane` (`graph.rs:4325`, `4376`). `SlabTag` holds
    the `PlaneStamp`, the thickness as `f32` and the blend.
  - `pub fn move_surface(&mut self, from: ViewportId, to: ViewportId) -> Result<(), GraphError>`,
    item 5 above: drops `from`'s frame texture, moves the `AttachedSurface`,
    sets both rows' `surface_bound` and marks `to` camera dirty, with no
    upload and no reconfigure.
  - The `show_slab` doc comment (`graph.rs:4393-4396`) says equal input does
    not mark dirt, while the equal-content branch marks data dirty
    (`graph.rs:4461-4465`). The comment is corrected to the code, which the
    existing restage tests in `crates/ocelli-render/tests/slab.rs` exercise.
- **`ocelli-wasm`**, `crates/ocelli-wasm/src/volume.rs` and
  `crates/ocelli-wasm/src/canvas.rs`:
  - `volume_slab(handle, viewport, mode, index, horizontal, vertical, thickness_mm: f64, blend: u32) -> u32`
    beside `volume_plane` (`volume.rs:3771`), 1 drawn and 0 refused, the
    refusal recorded for `volume_refusal_code`.
  - `volume_slab_facts(viewport) -> Vec<u8>`, one fixed record whose layout
    the implementer defines in the worker header contract and pins in a host
    test: the plane facts fields, `sampleCount`, `stepMm`, `thicknessMm`,
    `blend`, `maxThicknessMm` and the drawn still index.
  - The admission order, every step before `slab_samples` allocates: the
    cell is a GPU cell (tier C refuses), the thickness is finite and above 0,
    the blend wire code is 0 to 3, the frame resolves, the count comes from
    `slab_sample_count`, width, height and count are each at most the
    adapter's `max_tex_3d`, and width times height times count times the
    per-sample host bytes is at most `SLAB_HOST_BYTES`, a named constant the
    implementer measures, records with its reason beside it and pins in a
    test, the residency constant's pattern (`F-203-design.md:1729-1737`
    ruling 3). The per-sample host bytes are the staging path's own: the
    `SlabImage` sample, `pre_apply_slab`'s clone (`graph.rs:5524-5532`), the
    stamp (`graph.rs:5482-5520`) and the value texel bytes, each pinned in a
    test from `size_of` or the selected format, never written here.
  - The reported maximum. `C` is the least of `max_tex_3d` and the largest
    count the byte budget admits for the plane's width and height. `S` is
    `(C - 1) / 2` in integers, and for a named plane also at most the index
    distance to the nearer end of the still axis (item 7). `maxThicknessMm`
    is `slab_thickness_for(plane, S)`.
  - A slab row per cell, registered with `Pass::Slab` through `register`
    (`graph.rs:2157`) at the cell's first slab request, tracked in the canvas
    table's `ViewportRow` beside the plane row's id (`canvas.rs:39-41`). A
    graph with no free slot refuses `slab-capacity` and the cell keeps its
    plane. The graph capacity stays `CAPACITY` 8 (`canvas.rs:37`, `570`),
    the limit F-203 already holds.
  - Mode switching. A slab request moves the cell's surface to the slab row
    with `move_surface`. A plane request on a slab cell moves it back and
    draws F-203's plane through `show_ortho` unchanged. Resize reconfigures
    the surface on the row that holds it.
  - The slab draw: `set_voi` with the cell's chain before `show_slab`, so the
    stamp's rescale pair is the series' (`graph.rs:4446-4452`), then
    `set_view` with the fitted camera, then `show_slab` with the `SlabTag`,
    then one tick. The camera comes from one fit function taking width,
    height, `column_mm` and `row_mm`, which `plane_camera` then calls, so the
    fit exists once.
  - Blend change on the held slab calls `set_slab_blend` and ticks. Window
    change calls `set_voi` on the row holding the surface and ticks. Neither
    re-runs `slab_samples`.
  - The presented event's payload bytes 28 to 32, unused today
    (`volume.rs:2748-2771`), carry the drawn slab's thickness as `f32`, 0.0
    on a plane draw, read from `held_slab` after the tick, never from the
    request.
  - Device loss. `ReshowEntry` (`volume.rs:770`) gains the slab request. The
    recovery re-attaches the surface, rebinds the slab row with `rebind`
    (`graph.rs:2590`), moves the surface to it and re-shows the slab through
    the same admission and draw. A slab the rebuilt device refuses shows the
    plane with that refusal named. The step order extends `recovery_steps`
    and `rebind_steps` (`volume.rs:840`, `878`), pinned by host tests.
  - Probe on a slab cell refuses `slab-probe` by name, the ruling on Q5.
  - In slab mode the cell's `facts` record, which the window and resize
    replies carry, names the slab's grid and its absent column count, so the
    page's layout path reads one shape.
  - A thickness above 0 whose count is 1 still draws through the slab pass,
    where every blend is the centre sample, and the reply names count 1.
  - Wire codes, the review's S4. `SlabThickness` and `SlabNormal` leave the
    shared code 28 (`volume.rs:333-339`) for their own, and the slab
    refusals take new codes from 59, after `SurfaceCreate` 58
    (`volume.rs:374`): `slab-thickness`, `slab-normal`, `slab-extent`,
    `slab-budget`, `slab-blend`, `slab-capacity`, `slab-incomplete` and
    `slab-probe`. Tier C reuses `tier-c-unavailable` 41, whose doc comment
    (`volume.rs:166-169`) stops saying it is unreachable. `SlabError::Upload`
    stays `graph-refused` 42 with its text.
  - The new exports join `VOLUME_EXPORTS` (`scripts/pin_and_size_check.py:733`).
- **`examples/folder-viewer/src/volume-worker.js`**: a new `slab` kind, the
  ruling on Q1, with exactly these own keys:
  `["kind", "id", "generation", "series", "viewport", "mode", "index", "horizontal", "vertical", "thicknessMm", "blend"]`.
  `blend` is 0 composite, 1 MIP, 2 MinIP, 3 average, the shader's own codes
  (`crates/ocelli-render/src/slab.rs:37-45`). The reply is a `slabFacts`
  kind carrying the `facts` fields plus `sampleCount`, `stepMm`,
  `thicknessMm`, `blend`, `maxThicknessMm` and `index`, or a `status`
  refusal carrying its code, its name and the cell's drawn slab record. The
  `plane` kind and its `facts` reply are unchanged. The header contract and
  `REFUSAL_NAMES` (`volume-worker.js:217-274`) gain every new row.
- **`examples/folder-viewer/src/page.html`**: in the `.mpr-bar`, a
  `Thickness` number input in millimetres, default 0, and a `Blend` select
  with Composite, MIP, MinIP and Average, default Composite, both shown in
  every MPR mode and hidden in Stack. The page sends `plane` at thickness 0
  and `slab` above 0, a selection rule with no arithmetic. It sets the
  input's `max` from the reply's `maxThicknessMm` and prints the reply's
  `sampleCount` and maximum. A refused reply restores the drawn still index
  from the reply's drawn record. The slab request rides `volumeSchedule` and
  `volumeFlush` (`page.html:15502-15534`), one per dirty cell per frame,
  with F-203's generation and residency discard (`page.html:15963-15968`).
  The per-cell thickness and blend survive a trap respawn, so the first
  request after the re-stage is `slab` when the thickness is above 0.

Explicit non-goals:

- Labelmap edge projection on the slab pass. It is uncompiled
  (`crates/ocelli-render/src/slab.rs:43`) and the blend wire code cannot
  name it.
- The remote route. F-203 refuses an MPR mode on a DICOMweb cell before the
  module loads (AC25, `F-203-design.md:1118`, the page sentence at
  `page.html:15385`), so the slab controls are unreachable there rather
  than separately refused. When F-203's phase 2 lands remote MPR in the same
  worker (`F-203-design.md:1527-1535`), the slab controls follow it with no
  F-253 change.
- A CPU reducer, anywhere (`allocation.json:5570`, `F-054-design.md:171`).
- Volume rendering, fusion and the stack route.

Compatibility: S46 to S48 workflows and F-203's MPR stay as they are. At
thickness 0 every cell is F-203's plane cell on every tier, byte for byte,
because no slab message is sent. F-203's per-frame tool refusals in an MPR
cell apply to a slab cell unchanged.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Page Thickness and Blend controls | `volume-worker.js` `slab` kind, `volume_slab` | Thickness 0 sends `plane`, above 0 sends `slab`, batched per frame | `slabFacts` or a named `status` refusal |
| Worker slab admission | `named_slab_frame`, `oblique_slab_frame`, `slab_sample_count`, `slab_thickness_for` | Tier, wire values, `max_tex_3d`, `SLAB_HOST_BYTES`, named-plane in-volume rule | Admitted count and maximum, or a named refusal before allocation |
| Worker slab sampling | `Volume::slab_samples` (`slab.rs:126`) | Resident volume, admitted frame and thickness | `SlabImage`, dropped after upload |
| Slab draw, tiers A and B | `set_voi`, `set_view`, `show_slab`, `tick` | Cell chain, fitted camera, slab row holding the surface | Reduced, windowed, fitted pixels in the cell's canvas |
| Blend change | `set_slab_blend` | Held slab binding | One redraw, no re-stage, no host recompute |
| Window change on a slab cell | `set_voi` on the row holding the surface | Same chain as the plane | Uniform update and one redraw |
| Mode switch | `move_surface` | Plane row and slab row of one cell | One canvas, the active row draws |
| Device loss | `reshow_entries`, `recovery_steps`, `rebind_steps` | Slab request carried in the entry | The slab re-shown, or the plane with the refusal named |
| Probe on a slab cell | `volume_probe` | Slab active | `slab-probe` refusal |
| More row and slab section | Reachable viewer controls | Single-viewer inventory | `more.html:167` and `more.html:394-410` |
| F-203 plane consumers | `resolve_plane`, `show_ortho`, `present_cpu_plane` | Unchanged | Unchanged output, AC10 |

Owners: thickness and `step_mm` are millimetres and indexes are voxels
(`F-054-design.md:173`). `ocelli-volume` owns the count, the step, the frame
and the inverse used for the maximum. The worker owns admission order, the
device limit and the byte budget. The page owns only the selection between
`plane` and `slab` and the per-cell control state. Display codes exist only
after the one `lut_chain` following the reduction (`slab.wgsl:67`).

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| MPR cell at thickness 0 | Thickness above 0 | First request registers the slab row, moves the surface, draws the slab, `slabFacts` | Any admission refusal keeps the plane and its row on the surface |
| Slab cell | Thickness, index or plane change | New `slab_samples`, new staging, one redraw | Refusal keeps the last drawn slab, the page restores the drawn index |
| Slab cell | Blend change | `set_slab_blend`, one redraw, no host recompute | A blend wire code outside 0 to 3 refuses `slab-blend` |
| Slab cell | Window change | `set_voi`, one redraw | F-203's window refusals unchanged |
| Slab cell | Thickness to 0 | `plane` sent, surface moves back, F-203's plane drawn | F-203's plane refusals unchanged |
| Slab cell | Equal request repeated | No texture allocation, no re-stage, data marked dirty and one redraw (`graph.rs:4461-4465`) | Not an error |
| Tier C cell | Thickness above 0, any blend | `tier-c-unavailable`, no host slab buffer | The tier C plane stays (ruling Q2) |
| Full graph | First slab request of a cell | `slab-capacity` | The plane stays |
| Named slab past an end | Thickness reaching past index 0 or the last index | `slab-incomplete`, maximum reported | The last drawn view stays (Open question 2) |
| Slab cell | Series replace, release or generation change | F-203's discard applies to slab replies | No stale slab is drawn or adopted |
| Slab cell | Device loss, `Unknown` reason | Re-shown as the slab | A refused re-show draws the plane and names the refusal |
| Slab cell | Trap respawn | Re-stage, then `slab` with the held thickness and blend | Controls and drawn state agree |
| Slab cell | Probe | `slab-probe` | Readout names the refusal |

Invariants across consumers: the sample grid is produced once per accepted
request by `slab_samples`, and an absent column is absent in every slot
(`slab.rs:216-224`). The reduction precedes the one window
(`slab.wgsl:67`). One `queue.submit()` per tick holds
(`docs/lld/render-graph.md:376`). The canvas shows what the row holding the
surface last drew, and the presented report names the graph's held identity.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Host `SlabImage` | `volume_slab` after admission | One request, dropped after `show_slab` returns | None, it never reaches the page | Refused before allocation when over a ceiling |
| Slab value and mask textures | `stage_slab` (`graph.rs:5538`) | The slab row and its `SlabTag` | The tick after a successful upload | A failed upload keeps the last binding, a retry restages |
| Slab row | `register` at the first slab request | The cell, until release | The surface moved onto it | Capacity refusal registers nothing |
| The cell's one surface | `bind_surface` at the bind, then `move_surface` | The canvas, one per cell (`F-203-design.md:1769-1770`) | The row holding it draws | A refused move leaves it where it was |
| Visible pixels | The slab or stack fragment | `held_slab` or `held_plane` | The presented event after the tick | An absent column draws the bound surface's cleared black (`graph.rs:5443-5450`) |

Every side effect before the commit point: the row registration, the
surface move and `set_voi` happen before `show_slab`. A refusal after the
surface move and before a successful upload moves the surface back, so a
refused request never replaces the last usable view. The equal-request rule
is the graph's, and an equal request still marks data dirty, so the
duplicate control counts texture allocations, not dirt. The injected
failure between staging and publication is the failed-upload branch, then a
valid retry, before and after settlement.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | In the canonical viewer, an MPR cell of a local series, set a thickness above one step and switch Composite, MIP, MinIP and Average. Each redraws and `slabFacts` names the count and step | `slab.mjs` GPU row, `f-253-primary` | A text-only panel, a detached demo, or controls not connected to `volume_slab` | integrated browser, GPU |
| AC2 | Thickness to count, hand-computed. Volume spacing [1.6, 0.8, 10.0], identity direction. Named axial: step 10.0, thickness 5.0 gives ratio 0.25 and count 1, thickness 25.0 gives ratio 1.25 and count 3. Named coronal: step 0.8, thickness 5.0 gives ratio 3.125, 3 * 0.8 is 2.4000000000000004 <= 2.5 and 3.2 > 2.5, count 7. `slab_sample_count` equals `slab_samples`' count on every row | `crates/ocelli-volume/tests/slab_frame.rs`, PS3.3 C.7.6.2 Table C.7-10 | A walker using `SpacingBetweenSlices` or `SliceThickness`, or a floor without the inclusive half window | implementation |
| AC3 | Positive slope reduction. Stored column 0, 30, 300, slope 1, intercept 0, window centre 150 width 400, LINEAR, 0 to 255. Composite 30 gives 51.1278, MIP 300 gives 223.6842, MinIP 0 gives 31.9549, average 110 gives 102.2556. Bytes 51, 224, 32, 102 | Native readback through the camera in `crates/ocelli-render/tests/slab.rs` on its `Rgba32Float` target against value/255 within that file's existing tolerance, and the `slab.mjs` GPU row against the bytes | Window-then-average, an integer mean, or a slab drawn without the camera | integrated, GPU adapter |
| AC4 | Negative slope swap. Slope -1, intercept 1000, modality 1000, 970, 700, window centre 860 width 400. Composite 970 gives 198.1203, MIP 1000 gives 217.2932, MinIP 700 gives 25.5639, average 890 gives 146.9925 | Same native readback | Reducing stored samples then rescaling, which selects stored 300, modality 700, 25.5639, for MIP, or `show_slab` before `set_voi`, which stages with the neutral pair | integrated, GPU adapter |
| AC5 | Named frame, hand-computed. Dims [4, 3, 5], spacing [1.6, 0.8, 10.0], identity direction, named sagittal index 2: `origin_index` [2, 0, 4], `column` [0, 1, 0], `row` [0, 0, -1], `normal` [-1, 0, 0], width 3, height 5, `column_mm` 0.8, `row_mm` 10.0. Thickness 5.0: index step [-1, 0, 0], step 1.6, count 3, pixel (0, 0) slots at [3, 0, 4], [2, 0, 4], [1, 0, 4] | `slab_frame.rs`, PS3.3 C.7.6.2.1.1 | `slab_plane`'s unflipped frame, which puts pixel (0, 0) at k 0 | implementation |
| AC6 | Named centre identity and no edge absence. On a complete volume whose orientation is rotated 30 degrees about patient Z, a named axial, sagittal and coronal slab at an interior index has no absent sample and its centre slot equals `named_plane`'s sample bit for bit | `slab_frame.rs` | A matrix-inverse step whose residual makes the last row or column absent, or a frame recomputed in floating point | implementation |
| AC7 | Rotated cosines stay part of the step: the regression `crates/ocelli-volume/tests/slab.rs:154-186`, plus `slabFacts.stepMm` naming the projected step | Existing row, worker host test | Sampling in voxel index order while calling it patient space, PS3.3 C.7.6.2.1.1 | implementation |
| AC8 | Oblique frame, hand-computed. Spacing [2, 2, 2], identity direction, volume origin 0, `ObliquePlane` origin (2, 4, 6), row (0.6, 0.8, 0), column (0, 0, 1), `column_mm` 5, `row_mm` 4, 3 columns and 3 rows: `origin_index` [1, 2, 3], `column` [1.5, 2, 0], `row` [0, 0, 2], `normal` (0.8, -0.6, 0). Step in real arithmetic 2.0, the f64 distance measured and pinned. The centre slot against `reslice_oblique` on that plane: the implementer measures the largest difference and any presence disagreement and pins them, the plan claims no bound | `slab_frame.rs` | A frame that drops `column_mm` or `row_mm`, or swaps which cosine each multiplies | implementation |
| AC9 | Composite at a sample count of 3 on a named plane is byte-identical, over the whole canvas, to F-203's plane at thickness 0 under the same window and cell, on the anisotropic sagittal of F-203's fixture spacing | `slab.mjs` GPU row, the band pattern of `mpr.mjs:46-52` | A slab drawn at the surface corner, squashed 1 texel to 1 pixel, or a different centre texel | integrated browser, GPU |
| AC10 | Thickness 0 never reaches the slab path. `mpr.mjs` passes unchanged and `slab.mjs` asserts no `slab` message at 0 and a byte-identical canvas to F-203's on the headless tier C gate | `mpr.mjs`, `slab.mjs` tier C row | Defaults routed through the slab pass, which regresses tier C and a plane above `max_tex_3d` | integrated browser |
| AC11 | Tier C, thickness above 0, every blend: `tier-c-unavailable`, the plane kept, `slab_samples` not called | Worker host test counting the call, `slab.mjs` tier C row | A CPU reducer, a silent composite, or the centre plane presented as a slab | implementation and integrated browser |
| AC12 | Ceilings before allocation, hand-computed with step 1.0 and a 4 by 3 plane. With `max_tex_3d` 7: `S` 3, maximum 6.0, thickness 6.0 and 7.9 admit count 7, thickness 8.0 refuses `slab-extent`. With a budget of 4 * 3 * 5 * `B` bytes: maximum 4.0, thickness 6.0 refuses `slab-budget`. Width 4 above a `max_tex_3d` of 3 refuses `slab-extent` at every thickness. No refusal calls `slab_samples` | Pure admission host test with `B` the pinned per-sample bytes | `ExtentUnavailable` reached only after the host buffer exists, which traps the worker | implementation |
| AC13 | The maximum round-trips. Step 0.8, `S` 3: `slab_thickness_for` is `f64` 6 * 0.8, which is 4.800000000000001, and counts 7. A typed 4.8 counts 5, because 3 * 0.8 is above 2.4, and the reply names 5 | `slab_frame.rs`, worker host test | A page or worker that derives the count from the thickness itself | implementation |
| AC14 | Refusal and recovery: non-finite, negative or 0 thickness on `slab` refuses `slab-thickness`, blend 4 refuses `slab-blend`, an injected failed upload keeps the last binding and a valid retry draws, before and after settlement | Worker host tests, `slab.mjs` `f-253-refusal-retry` | A partial commit, a clipped image, a blanked cell | implementation and integrated browser |
| AC15 | Slab row and surface: the first slab request registers one row, later requests reuse it, a full graph refuses `slab-capacity`, and thickness 0 then above 0 then 0 keeps one canvas, with `uploads` unchanged by the moves | `move_surface` GPU test in `crates/ocelli-render/tests/`, volume worker GPU row under `gate gpu` | A second surface on one canvas, or a re-registration per mode change | integrated, GPU adapter |
| AC16 | Blend change: no re-stage and no `slab_samples` call, one redraw. Window change on a slab cell: a uniform update only | Graph test, worker host test counting calls | A control that recomputes or restages on blend or window | implementation |
| AC17 | Lifecycle: source change, generation bump and release while a slab request is pending discard the late reply, and an equal request allocates no texture | `slab.mjs` `f-253-ownership`, graph allocation counter | A late reply adopted, a duplicate texture, a double release | integrated browser |
| AC18 | Device loss with a slab cell re-shows the slab, and the presented thickness names it. A re-show the rebuilt device refuses draws the plane with the refusal named | Host tests over `reshow_entries` and the step lists, F-203's `recovery_action` pattern (`F-203-design.md:1045`, `1115`) | A slab cell returning as its centre plane while the controls say MIP | implementation |
| AC19 | Trap respawn: a slab cell comes back as its slab | `slab.mjs` trap row on the panic-probe build | Controls saying MIP over a plane | integrated browser |
| AC20 | Probe on a slab cell refuses `slab-probe` and the readout names it. At thickness 0 the probe is F-203's | Worker host test, `slab.mjs` | A centre-plane value labelled as the slab's | implementation and integrated browser |
| AC21 | Named slab past an end refuses `slab-incomplete` with the maximum reported. An oblique slab leaving the volume draws byte 0 at a hand-chosen absent pixel on the bound surface | `slab_frame.rs`, `slab.mjs` GPU row | Absent drawn as stored 0, or a reduction of the samples that landed (`volumes.md:374-376`) | implementation and integrated browser, contingent on Open question 2 |
| AC22 | The presented report names the graph's held slab after a resize and a window change, F-203's angle-row pattern | `slab.mjs` GPU row | A report built from the request | integrated browser, GPU |
| AC23 | Wire codes: each slab refusal has its own code and name in `VolumeRefusal` and `REFUSAL_NAMES`, and code 28 no longer covers the slab variants | Rust map test, JS vocabulary row | Two refusals sharing a code, or a code of 0 | implementation |
| AC24 | Remote: on a DICOMweb cell the slab controls are absent or disabled wherever the MPR mode is refused, and nothing is sent | `slab.mjs` over the DICOMweb panel | A remote slab drawn through an undeclared surface | integrated browser |
| AC25 | Existing suites pass on the integrated tree: `gate --floor`, `gate viewer-browser`, `gate gpu` | Permanent suites | A slab change that breaks the stack route, links, marks or F-203 | integration |
| AC26 | More and Use name the delivered state, the tier answers, the oblique probe gap and the composite divergence | Updated pages, the inventory check | Library-only status passed off as viewer availability | integration |
| AC27 | Size: the volume module and the render module are measured before and after | `bin/ocelli.sh wasm-volume`, `bin/ocelli.sh wasm`, `python3 scripts/pin_and_size_check.py --with-size` | A guessed size, or a re-baseline past the ceiling | the size gate |
| AC28 | Performance: `viewer.mpr_first_plane`, `viewer.mpr_plane_step` (`tools/bench/subjects.json:260`, `272`) and `viewer.resident_memory` (`subjects.json:212`) re-measured on the final tree in release, raw observations, no threshold, plus the slab subject if Open question 3 approves it | End-of-sprint measurement batch | A debug timing, an unrun measurement claimed, or a busy-host figure | external, idle host |

Every display value in AC3 and AC4 is recomputed here with PS3.3
C.11.2.1.2.1 LINEAR. For AC3, `c - 0.5` is 149.5 and `(w - 1)` is 399, the
linear range is `-50 < x <= 349`, and 30 gives `((30 - 149.5) / 399 + 0.5) * 255`,
which is 51.1278. 300 gives 223.6842, 0 gives 31.9549 and 110 gives
102.2556. For AC4, `c - 0.5` is 859.5, the linear range is `660 < x <= 1059`,
and 970, 1000, 700 and 890 give 198.1203, 217.2932, 25.5639 and 146.9925.
The averages 330 / 3 and 2670 / 3 are exact in f32. No value sits at a half,
the nearest being 25.5639 at 0.064 from one, so the browser bytes do not
depend on how a tie rounds. They do depend on the float to unorm conversion
rounding to nearest, so the browser row quotes that rule from the WebGPU
specification text in its comment, the same surface and readback path
`mpr.mjs`'s band row already asserts through. The review's claim that every
fraction sits at least 0.12 from a half was rechecked and is wrong for
25.5639, which does not change the conclusion.

## Approach

The smallest implementation in terms of the transcribed source, split into
six slices one implementer can finish and test in one bounded run. Each
slice ends with its own checks and a self-review before the coordinator's
review. Slices 1 and 2 touch no F-203-owned file. Slices 3 to 6 edit
F-203's files (Open question 4).

### Slice 1, `ocelli-volume` frames, exact step, count and inverse

Write AC2, AC5, AC6, AC8 and AC13 in a new
`crates/ocelli-volume/tests/slab_frame.rs` first, red against today's tree.
Then refactor the named-plane axis resolution and the oblique index
transform into private helpers with bit-identical output, add
`named_slab_frame`, `oblique_slab_frame`, the exact axis branch,
`slab_sample_count`, `slab_step_mm` and `slab_thickness_for`. If a
hand-computed row fails, the plan or the crate is wrong and the slice stops
for review. No tolerance changes.

Checks:
- `bin/ocelli.sh check ocelli-volume`
- `bin/ocelli.sh test ocelli-volume`, every existing file green, `slab.rs`,
  `ortho.rs`, `oblique.rs`, `mpr_planes.rs` and `tilted.rs` among them
- `bin/ocelli.sh clippy ocelli-volume` and `bin/ocelli.sh fmt`
- Mutation: remove the exact branch and confirm AC6 goes red, swap the
  normal's cross order and confirm AC5 goes red

### Slice 2, `ocelli-render` camera, blend, identity and surface handover

Extract `CAMERA_WGSL`, give the slab module and layout binding 4, map the
slab fragment through it, admit `Pass::Slab` in `set_view`, add
`set_slab_blend`, `SlabTag` with `held_slab`, and `move_surface`, and correct
the `show_slab` doc comment. Write AC3 and AC4's native readbacks through a
fitted camera on a slab row, the `set_slab_blend` no-restage row and the
`move_surface` row in `crates/ocelli-render/tests/slab.rs`.

Checks:
- `bin/ocelli.sh check ocelli-render`, `bin/ocelli.sh test ocelli-render`
- `bin/ocelli.sh gate gpu` on a host with an adapter, the new rows and every
  existing slab, ortho and stack GPU row
- `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`
- Mutation: drop the camera multiply in the slab fragment and confirm the
  fitted readback goes red, swap MIP and MinIP codes and confirm AC4 goes
  red

### Slice 3, the worker's host half in `volume.rs`

Parse and admission as a pure function, the `SLAB_HOST_BYTES` constant and
its pin, the codes and names, `CellSlab` state, the slab facts record, the
probe refusal, `ReshowEntry` and the step lists, the presented payload, and
the three exports with `VOLUME_EXPORTS`. Host tests for AC11 to AC14, AC16,
AC18, AC20 and AC23. The GPU draw is a seam the wasm32 glue fills in slice 4.

Checks:
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`
- `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings`
- `bin/ocelli.sh fmt`, `python3 scripts/pin_and_size_check.py` unit suite
  under `python3 -B -m unittest discover -s scripts/tests`
- Mutation: move the ceiling check after `slab_samples` and confirm the
  call-count row goes red

### Slice 4, the wasm32 glue and the canvas table

The slab draw arm through `with_volume_graph`, the slab row id in
`ViewportRow`, `move_surface` on mode change, resize on the row holding the
surface, and the recovery driver's slab steps. Native volume worker GPU rows
for AC15 under `gate gpu`. Build and measure the volume module.

Checks:
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings`
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib -- --ignored --test-threads=1` on an adapter
- `bin/ocelli.sh wasm-volume` and `bin/ocelli.sh wasm`, then
  `python3 scripts/pin_and_size_check.py --with-size`, the before and after
  figures recorded in the slice handoff
- `bin/ocelli.sh gate wasm`

### Slice 5, the worker script, the page and `slab.mjs`

The `slab` kind, its key list, the vocabulary and the `slabFacts` parse,
the page controls, selection, batching, reply discard, drawn-index restore
and trap resume, and `examples/folder-viewer/tests/browser/slab.mjs` with a
tier C headless row set and a GPU row set launched with `mpr.mjs`'s
`GPU_ARGS` (`mpr.mjs:114`) and its adapter counter. The fixture series is
built in the test, never corpus data in git, with slices `k - 1`, `k`,
`k + 1` holding 0, 30 and 300 around the still index `k`. `slab.mjs` joins
the `viewer-browser` arm in `bin/ocelli.sh` beside `mpr.mjs` (`:395`) and
its list (`:70`).

Checks:
- Rebuild all five wasm modules, then `bin/ocelli.sh gate viewer-browser`,
  every suite, `mpr.mjs` and `slab.mjs` included
- `bin/ocelli.sh gate lint` and `bin/ocelli.sh gate types`, with
  `npx tsc --build --force` in a worktree
- The page duplicate top-level declaration scan after the `page.html` edit
- Mutation: send `slab` at thickness 0 and confirm AC10 goes red, drop the
  drawn-index restore and confirm the refusal row goes red

### Slice 6, documents, bench and LLD preparation

`more.html:167` and the slab section `more.html:394-410` move to the
delivered state with the tier answers, the oblique probe gap and the
composite divergence. `use.html` gains the slab control sentence beside
F-203's MPR text (the tier C sentence at `use.html:967` included). The
`feature-availability.md`, `volumes.md`, `viewport.md` and
`render-graph.md` text for `/complete-feature` step 9 is prepared in the
handoff. The bench subject lands here if Open question 3 approves it, with
its runner and no figure until the end-of-sprint batch.

Checks:
- `python3 scripts/prose_check.py`, `bin/ocelli.sh gate bench` when a
  subject is added
- `bin/ocelli.sh gate --floor` once on the integrated tree, then the feature
  profile once

Rejected alternatives:

- Re-registering one row between `Pass::Stack` and `Pass::Slab`. Ruled out
  by the answer to Q3.
- Two wgpu surfaces over one OffscreenCanvas. Both would configure the same
  canvas context, and no pinned behaviour says which presents.
- A second canvas element per cell. It breaks F-203's one dedicated canvas
  per cell (`F-203-design.md:1769-1770`) and puts visibility logic in the
  page, where a stale canvas could show.
- `slab_plane(OrthoPlane)` for named planes. It is not F-203's geometry.
- A host reduction anywhere (`allocation.json:5570`, `F-054-design.md:171`).
- Retaining the `SlabImage` for a blend change. `set_slab_blend` costs no
  host memory.

Estimate, 6w provisional. The 4w estimate counted a server route and a
transferred grid that no longer exist. The work now is two library slices
with GPU readback evidence (about a week each, by F-054's and F-203's slab
and plane rows of similar shape), a worker host slice and a glue slice of
about a week each, judging by F-203's slices C2a to D, a page and browser
slice of about a week including the GPU row set, and two to three days of
documents and bench. F-203's slice reviews ran to twelve passes
(`F-203-design.md:2104`), so the review loops are inside each week rather
than added. S49 completion depends on F-203's close, and the operator
already accepted that the volume stories may carry part of their work to S50
(`F-203-design.md:1680-1681`).

## Dependencies, write ownership and resources

Declared dependencies (`docs/sprints/BACKLOG.md:443`): F-203 and F-054.
F-054 is done. F-203's code is integrated on `sprint/s49` at `40cc0b87`, and
`BACKLOG.md:432` still reads `in-progress` at this tree.

Write set by slice: slice 1 `crates/ocelli-volume/src/slab.rs`, `ortho.rs`,
the new test file. Slice 2 `crates/ocelli-render/src/graph.rs`, `slab.rs`,
`shaders/slab.wgsl`, `crates/ocelli-render/tests/slab.rs`. Slices 3 and 4
`crates/ocelli-wasm/src/volume.rs`, `canvas.rs`,
`scripts/pin_and_size_check.py`. Slice 5 `volume-worker.js`, `page.html`,
the new `slab.mjs`, `bin/ocelli.sh`. Slice 6 `more.html`, `use.html`,
`tools/bench/subjects.json` and its runner if approved. F-251, F-252 and
F-254 also touch `page.html`, `volume.rs` or `graph.rs` this sprint, so the
sprint's shared-file order applies. The adapter is one exclusive resource
for `gate gpu` and the GPU browser rows.

## Verification and evidence reuse

Per slice, the checks above. Per story, once on the final staged
integration tree with `OCELLI_AGENT` set: the feature profile, recording the
tree, the selected tests, direct exit codes and observations. `gate
--sprint` runs once at sprint end, not per story.

Reused evidence: F-054's slab fixtures (`crates/ocelli-volume/tests/slab.rs`
and `crates/ocelli-render/tests/slab.rs`) as regression rows, not extended
silently. F-203's `mpr.mjs` for the plane path, generation and refusal
machinery. The cornerstone mapping is the parity reference for the blend
direction, not a numeric oracle.

The volume module's size rule: `ci/wasm-volume-size.json` holds 4,364,767
bytes against a ceiling of 4,583,005. The implementer measures before and
after with `bin/ocelli.sh wasm-volume` and attributes growth with
`/wasm-size`. The render module, which links the changed `ocelli-render`,
is measured against `ci/wasm-size-budget.json` the same way. No size is
guessed in this plan. A measurement past a ceiling or tolerance stops for
the operator and is not re-baselined. The record is re-baselined once with
`--accept-volume` at F-253's integration and never before.

Tier evidence: tier A rows run where the host resolves WebGPU. Tier B has
no recorded browser run (`docs/lld/render-graph.md:500` records that
native GL found no adapter), so tier B evidence stays open unless a run
resolves tier B. A headless run resolves tier C (`subjects.json:269`), so
the tier C rows run in the gate.

Performance: no threshold. The subjects in AC28 are measured in the
end-of-sprint idle-host batch. The host time of one thickness step and the
worker's peak heap on the bench series are measured there too. If one step
exceeds a frame, the control already commits on change, not per keystroke.

What invalidates evidence: any provider, shader, tolerance, plan status or
boundary change after a run, and a wasm boundary change re-runs the size
check.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, the three new exports in `volume.rs`.
- Pixels across the boundary: no. Control values go down, the slab facts
  record and ring events come up. The sample grid lives in the worker's
  linear memory and goes to the device.
- Render-loop allocation: none. Textures are created at `show_slab`, a row
  at the first slab request, and the host grid once per accepted request,
  bounded by `SLAB_HOST_BYTES`. A tick allocates nothing new.
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): full, through the four slab pipelines with the camera,
  within the adapter's reported `max_tex_3d` (`caps.rs:2096` states
  the limit is reported unclamped) and `SLAB_HOST_BYTES`, each refused by
  name.
- Tier B (WebGL2): declared full on the same shader within the adapter's
  reported `max_tex_3d`, where the HLD's 256 is a floor and not the value.
  A plane wider or taller than the limit refuses `slab-extent` at every
  thickness. Evidence open until a run resolves tier B.
- Tier C (CPU): unavailable by name. Every blend at a thickness above 0
  refuses `tier-c-unavailable` before `slab_samples` allocates, and a
  thickness 0 cell draws F-203's tier C plane through `present_cpu_plane`
  (`volume.rs:2973`). No CPU reducer exists by ruling. Cornerstone's classic
  volume viewport throws under CPU rendering (`BaseVolumeViewport.js:349`)
  and its generic planar CPU path drops the slab thickness
  (`CpuVolumeSliceRenderPath.js:186`), so this is at the 5.8.2 floor.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC2 counts, AC5 named frame, AC6 identity and no edge absence, AC8 oblique frame, AC13 round trip, each hand-computed above, citing PS3.3 C.7.6.2.1.1 and Table C.7-10 and `docs/lld/volumes.md:358-381` | `crates/ocelli-volume/tests/slab_frame.rs`, new |
| fixture | AC3 and AC4 display values through the camera on a slab row, PS3.3 C.11.2.1.2.1 and C.11.1, HLD section 18.4 | `crates/ocelli-render/tests/slab.rs` |
| fixture | AC21 named past-end refusal and the in-volume maximum, the oblique absent byte 0 | `slab_frame.rs`, `slab.mjs` |
| fixture | AC12 ceilings with step 1.0 and a 4 by 3 plane | `volume.rs` host tests |
| unit | `set_slab_blend` refusals and no restage, `move_surface` flags and `uploads`, `held_slab` after upload and after recovery | `crates/ocelli-render/tests/slab.rs` |
| unit | Admission order, codes and names, slab facts layout, probe refusal, reshow entries and step order, presented payload | `crates/ocelli-wasm/src/volume.rs` tests |
| GPU | AC15 row registration, capacity and surface moves on a real adapter | volume worker GPU rows, `gate gpu` |
| browser | AC1, AC9 to AC11, AC14, AC17, AC19 to AC22, AC24 | `examples/folder-viewer/tests/browser/slab.mjs`, new |
| regression | AC7 and AC25, F-054's fixtures and F-203's `mpr.mjs` as they stand | existing suites |

## Parity surface covered

The Appendix B "Blend modes" row (`docs/hld/B-parity-surface.md:26`). This
story establishes viewer observations for MIP, MinIP and average, and for
composite on the slab pass, on tiers A and B. It does not establish
labelmap edge projection, which belongs to the segmentation stories.

The oracle comparison, when it is built for slabs, compares against the
generic planar viewport, whose one sample per projected spacing is not the
classic volume viewport's vtk mapper sampling through clipping planes
(`VolumeViewport.js:350-357`). Under decision D14 the MIP, MinIP and
average comparison is recorded as measured divergence, not parity, wherever
the step rule differs.

Named divergences, not parity claims:

- Composite on the slab pass is the centre sample, while the generic planar
  path maps COMPOSITE to MEAN (`planarVolumeSliceBlendMode.js:11-12`). That
  mapping is the planar path's only.
- No 0.05 mm floor. Thickness 0 is F-203's plane.
- A named slab past an end refuses by name (Open question 2).
- The probe refuses on a slab cell, which the More page names against
  cornerstone (ruling Q5).

## Deviations

None. Tier C unavailability is D-07's declared answer applied to an
existing provider ruling (`allocation.json:5570`). The library additions
are API, not departures from the HLD.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/volumes.md`, "Thick slab": the two frame constructors, the exact
  axis branch, the pre-count and the inverse.
- `docs/lld/render-graph.md`, "Thick slab": the camera binding, `set_view`
  on a slab, `set_slab_blend`, `held_slab`, `move_surface`, and the equal
  content sentence at `:374-375` corrected to "re-stages nothing and marks
  data dirty".
- `docs/lld/viewport.md`, "Thick slab": a bound surface clears, so an absent
  slab pixel on a cell draws black, and the previous-colour rule at `:327`
  holds for an unbound target only. The showcase paragraph at `:304-311`
  gains the slab row and the surface handover.
- `docs/lld/feature-availability.md`: one row for the showcase slab with
  the three tier answers, beside the CPU MPR row at `:36`.
- `docs/lld/benchmarks.md`: only if Open question 3 approves a subject.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the matrix row at `:167` and the
  slab section at `:394-410` move from "Not yet" to the delivered state, the
  tier sentence at `:409` stays accurate, the library sample at `:399-407`
  gains the frame constructors, and the MPR section at `:359` gains the two
  controls.
- `examples/folder-viewer/src/use.html`: one sentence on the slab controls
  beside the tier C MPR sentence at `:967`. `use.html:223` lists slab under
  `ocelli-volume` already and stays true.
- `README.md`: no change. It does not inventory viewer controls.

## Open questions

1. **The surface handover.** The ruling on Q3 gives a slab cell a second
   row, and a surface belongs to one row. Recommended: `move_surface` in
   `ocelli-render`, moving the cell's one surface between its rows, so one
   canvas always shows the row that drew last. Alternatives are under
   Rejected alternatives. Affects AC15, AC18 and slices 2 and 4. Owner: the
   lead. Deferral blocks slice 2's `move_surface` and all of slice 4.
2. **A named slab past an end.** Recommended: refuse `slab-incomplete` and
   fold the in-volume limit into the reported maximum, consistent with
   F-203's `Background::Refuse` for named planes, and keep
   `Background::Mask` for oblique slabs. The other option draws the absent
   columns black under the library rule (`volumes.md:374-376`), which leaves
   a black cell near the first and last slices. Affects AC12, AC21 and the
   parity list. Owner: the lead. Deferral leaves AC21 contingent.
3. **A slab benchmark subject.** Recommended: register `viewer.slab_step`,
   one thickness step's post to its `slabFacts` reply on the runner's own
   series, with F-203's sample validity and tier rules
   (`F-203-design.md:2108-2140`), measured in the end-of-sprint batch with no
   threshold. Otherwise AC28's existing subjects stand and no slab timing is
   claimed. Owner: the lead with the design review.
4. **Starting before F-203 completes.** `/start-feature` requires a
   same-sprint dependency to be done. Recommended: slices 1 and 2 start now,
   because they touch no F-203-owned file, and slices 3 to 6 start after
   F-203 completes. Owner: the lead.

## Lead rulings after the current-tree design review, 2026-11-29

The review (.claude/reviews/F-253-design-pass-S49-current.md) found the plan written against F-203's removed native `/mpr` route. The operator started F-253 in S49 on 2026-11-29. The plan is redesigned against the GPU route F-203 delivered, and these rulings settle the five blocking questions.

- **Q1.** A new `slab` message kind, so F-203's `plane` contract stays fixed. The redesign names its exact key list. Thickness 0 never reaches the slab path: it stays on F-203's plane path on every tier.
- **Q2.** Tier C refuses every blend at a thickness above 0 by name, consistent with `present_slab`, and a thickness 0 cell still draws F-203's tier C plane. cornerstone3D 5.8.2 throws for a slab under CPU rendering, so this is at the floor.
- **Q3.** A second render row per cell, registered at that cell's first slab request, with a named capacity refusal at the same cell limit F-203 already holds.
- **Q4.** The thickness is refused before any allocation, against the sample count's ceiling from the adapter's `max_texture_dimension_3d` and a host byte budget the implementer measures and pins in a test. The control shows the maximum derived from the same rule.
- **Q5.** Oblique slabs are in scope, because F-203 draws oblique planes and cornerstone slabs them, and leaving them out falls below the floor. On a slab cell at a thickness above 0, the probe refuses by name, as F-203 refuses per-frame tools on an MPR cell, and the More page names that gap against cornerstone.
- Every defect and smell in the review is applied in the redesign, its amendment text taken as the starting point and re-verified on the tree. AC4's windows are replaced with the review's hand-computed values per PS3.3 C.11.2.1.2.1, recomputed by the redesigner. The estimate is redone for the delivered route.

## Lead rulings on the redraft's open questions, 2026-11-29

- **OQ1.** `ocelli-render` gains `move_surface`, so the cell's one canvas moves between its plane row and its slab row. No second surface on one canvas and no second canvas per cell.
- **OQ2.** A named slab that reaches past the first or last slice refuses as `slab-incomplete`, and the reported maximum folds in the in-volume limit, matching F-203's rule that a named plane outside the volume refuses. An oblique slab keeps F-203's black background outside the volume.
- **OQ3.** `viewer.slab_step` is registered with no threshold and measured in the end-of-sprint batch, as F-203's two subjects are.
- **OQ4.** F-203 is integrated on sprint/s49 and only its measurement rows remain, so it is code-complete and every slice may start, in order. Slices 1 and 2 first, then 3 to 6.
