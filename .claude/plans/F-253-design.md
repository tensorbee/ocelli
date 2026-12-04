# F-253, MIP, MinIP and average slab controls in the showcase

**Status**: approved
**Epic ref**: E38.48
**Sprint**: S49
**Estimate**: 6w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The operator started F-253 in S49 on 2026-11-29. This plan is redesigned
against the browser WebGPU route F-203 delivered on `sprint/s49` at
`40cc0b87`, source tree `4211eae913a9031a6a6d6da5cb9415c6c602d3e6` on
`work/f-253-glm-s49` at `aa90783a`, and revised after redesign review pass
1 (`.claude/reviews/F-253-redesign-pass-1.md`) on the same source. Every
tree citation below was read on that tree. The estimate is a provisional lead engineering estimate, not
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
[line 360, the `slab_plane` frame sentence, elided]
`Volume::slab_samples` then walks along the patient normal. `M` is the
matrix whose column `i` is `spacing[i] * direction.col(i)`. `d` is the
inverse of `M` times the unit normal. The step in millimetres is
`1 / length(d)`. The index step is `d / length(d)`. It is not
`SpacingBetweenSlices` and it is not `SliceThickness`.

Integer `t` is included when `abs(t * step_mm)` is within half the
thickness. `t = 0` is the centre. Thickness 0 is that one sample.
[lines 368 to 372, the `SlabThickness` and `SlabNormal` refusals, elided]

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

`volumes.md:378-379` is wrong for a negative slope and is corrected at
`/complete-feature` step 9. The shader comment
(`crates/ocelli-render/shaders/slab.wgsl:1-10`), the reduction
(`slab.wgsl:17-42`) and `render-graph.md:356-360` are right, and AC4
decides the case.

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
   arithmetic exists once (slice 2a).
5. The second row and its surface. The ruling on Q3 gives each slab cell a
   second render row. A bound surface belongs to one graph row
   (`graph.rs:2486-2518`, one `AttachedSurface` per index), so this plan adds
   a surface handover in `ocelli-render` that moves the cell's one surface
   between its plane row and its slab row. The lead ruled OQ1 on
   2026-11-29: `move_surface` in `ocelli-render`.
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
   `Background::Mask`. The lead ruled OQ2 on 2026-11-29: refuse
   `slab-incomplete` and fold the in-volume limit into the maximum, oblique
   keeps `Background::Mask`. The reach is `ocelli-volume`'s
   `named_slab_reach`.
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
    axis direction signed to agree with the patient row cosine crossed with
    the column cosine, `NamedPlane::row x NamedPlane::column`. Refuses as
    `named_plane` does.
  - `pub fn named_slab_reach(volume: &Volume, name: PlaneName, index: u32) -> Result<u32, VolumeError>`,
    the largest step count whose every slot stays inside the still axis,
    the lesser of `index` and the still axis extent minus 1 minus `index`,
    resolved through the same helper, so the in-volume rule of ruling OQ2 is
    geometry owned here and the worker computes no index distance.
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
    the `PlaneStamp`, the thickness as `f32`, the blend, and the staged
    width, height and sample count the byte budget's `held` reads.
  - `pub fn slab_stagings(&self) -> u64`, incremented once per successful
    `stage_slab` and never on the equal or same-pixels branches
    (`graph.rs:4460-4486`), the ruling on review D4. `uploads` does not
    count slabs (`graph.rs:4391`, `render-graph.md:374`), so this is the
    only observable a no-restage claim can assert on.
  - `pub fn move_surface(&mut self, from: ViewportId, to: ViewportId) -> Result<(), GraphError>`,
    item 5 above: drops `from`'s frame texture, moves the `AttachedSurface`,
    sets both rows' `surface_bound` and marks `to` camera dirty, with no
    upload and no reconfigure. The flag, frame texture and dirt transition is
    one private helper over the registry, so an in-crate row can drive it
    through the fixture seam `place_surface_bound_for_fixture`
    (`graph.rs:4854-4866`), because a native test cannot hold a surface
    (`graph.rs:6875-6880`). The refusals, the ruling on redesign review 2
    D2, each changing nothing:
    - A `from` with no attached surface refuses a new
      unit variant `GraphError::SurfaceNotAttached`, the graph's own
      name for the condition `reconfigure_surface` refuses with
      `SurfaceError::NotAttached` (`graph.rs:2531`, `2551`). It is a unit
      variant rather than a wrapper of `SurfaceError` because `GraphError`
      derives `Copy` (`graph.rs:313`) and `SurfaceError` does not, its
      `Create(String)` variant holding a `String` (`gpu.rs:76`, `80`).
      Slice 2b adds it.
    - A `from` or `to` the graph never issued refuses the existing
      `GraphError::UnknownViewport` (`graph.rs:320`).
    - A `to` that already holds a surface refuses a new
      `GraphError::SurfaceAlreadyBound`, so a second surface is never
      dropped silently.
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
    adapter's `max_tex_3d`, a named plane's steps are at most
    `named_slab_reach` (`slab-incomplete` otherwise), and the bytes pass
    `held + request <= SLAB_HOST_BYTES`. `SLAB_HOST_BYTES` is a named
    constant the implementer measures, records with its reason beside it and
    pins in a test, the residency constant's pattern
    (`F-203-design.md:1729-1737` ruling 3).
  - The byte terms, the ruling on review D5. `held` is the host bytes
    every held cell keeps, each cell's held stamp, one `SlabStamp` entry
    per sample times `Bs`, plus its retained image, per image sample.
    `held` is an input of the pure admission
    function. The worker sums it from the cells through `cell_held_bytes`,
    the admission and every maximum read alike, so no host test sets it
    and the glue has no held sum to keep. Each binding keeps a `SlabStamp` with one entry per sample
    (`graph.rs:1281-1301`, `5498-5505`), stored at `graph.rs:4501` until the
    next staging or a device loss. `request` is the request's own peak,
    width times height times count times `Br`, plus the clone of the same
    cell's held stamp that `commit_slab` takes (`graph.rs:4459`). `Br` is the
    `SlabImage` sample, `pre_apply_slab`'s clone (`graph.rs:5524-5532`), the
    incoming stamp (`graph.rs:4453`) and the value texel bytes. `Bs` and
    `Br` are each pinned in a test from `size_of` or the selected format,
    never written here.
  - The reported maximum. When the plane's width or height exceeds
    `max_tex_3d`, `C` is 0, every thickness refuses `slab-extent` and
    `maxThicknessMm` is 0. Otherwise `C` is the least of `max_tex_3d` and
    the largest count whose `request` still fits beside `held` for the
    plane's width and height, saturating at 0. When that budget count is 0
    every thickness refuses `slab-budget` and `maxThicknessMm` is 0. Otherwise `S` is `(C - 1) / 2`
    in integers, for a named plane also at most `named_slab_reach`, and
    `maxThicknessMm` is `slab_thickness_for(plane, S)`.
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
    `show_slab` with the `SlabTag`, then `set_view` with the fitted
    camera, then one tick. D2's lead ruling after slice 4 review pass 2
    amended the order: the request's camera reaches the graph only when
    its draw is admitted, so a refusal leaves the held binding its own
    camera. The camera comes from one fit function taking width,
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
  - The `facts` record gains one trailing field, `maxThicknessMm`, the
    ruling on review S3: after every plane draw the worker computes the
    maximum for a slab over that plane by the rule above, 0 on tier C, so
    the control shows the maximum before the first slab draw and it follows
    the still index. The `plane` message's keys are unchanged (ruling Q1).
    The field lands in slice 3a with every consumer of the record, the
    ruling on redesign review 2 D1: the Rust encoder and its length pin
    (`volume.rs:3226-3227`, `9538`), the worker's parse and its fixed-length
    check (`volume-worker.js:590-596`), the header contract
    (`volume-worker.js:104-107`) and the hand-built vitest fixture
    (`volume-worker.test.ts:80-88`), so no slice boundary leaves F-203's
    MPR facts reply refusing `ExportUnavailable`.
  - A slab refusal that reached the frame carries `maxThicknessMm` for the
    requested frame beside the cell's drawn record.
  - A thickness above 0 whose count is 1 still draws through the slab pass,
    where every blend is the centre sample, and the reply names count 1.
  - Wire codes, the review's S4. `SlabThickness` and `SlabNormal` leave the
    shared code 28 (`volume.rs:333-339`) for their own, and the slab
    refusals take new codes from 60, after F-252's `cursor-uid-too-long` 59
    (`volume.rs:374`): `slab-thickness`, `slab-normal`, `slab-extent`,
    `slab-budget`, `slab-blend`, `slab-capacity`, `slab-incomplete` and
    `slab-probe`. Tier C reuses `tier-c-unavailable` 41, whose doc comment
    (`volume.rs:166-169`) stops saying it is unreachable. `SlabError::Upload`
    stays `graph-refused` 42 with its text.
  - The three slab exports, `volume_slab`, `volume_slab_facts` and
    `volume_refusal_max`, join `VOLUME_EXPORTS`
    (`scripts/pin_and_size_check.py:733`). No other export is added: a blend
    change rides a repeated `slab` message and the probe refusal rides
    `volume_probe` (`volume.rs:3825`). `volume_refusal_max` reads the
    requested frame's maximum of the last slab refusal, one number or none,
    the D1 scope amendment after slice 3b review pass 7.
  - A worker counter `slab_sample_calls`, incremented by each
    `slab_samples` call and read by the host tests of AC11, AC12 and AC16,
    owned by slice 3a.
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
  and `slab` above 0, a selection rule with no arithmetic. The thickness
  input commits on `change`, never on `input`, and the blend select on
  `change`. It sets the input's `max` from the latest `facts` or
  `slabFacts` reply's `maxThicknessMm` and prints the reply's `sampleCount`
  and maximum. A refused reply restores the drawn still index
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
| Worker slab admission | `named_slab_frame`, `oblique_slab_frame`, `named_slab_reach`, `slab_sample_count`, `slab_thickness_for` | Tier, wire values, `max_tex_3d`, `held + request <= SLAB_HOST_BYTES` | Admitted count and maximum, or a named refusal before allocation |
| Worker slab sampling | `Volume::slab_samples` (`slab.rs:126`) | Resident volume, admitted frame and thickness | `SlabImage`, dropped after upload |
| Slab draw, tiers A and B | `set_voi`, `show_slab`, `set_view`, `tick` | Cell chain, fitted camera, slab row holding the surface | Reduced, windowed, fitted pixels in the cell's canvas |
| Blend change | `set_slab_blend` | Held slab binding | One redraw, no re-stage, no host recompute |
| Window change on a slab cell | `set_voi` on the row holding the surface | Same chain as the plane | Uniform update and one redraw |
| Mode switch | `move_surface` | Plane row and slab row of one cell | One canvas, the active row draws |
| Device loss | `reshow_entries`, `recovery_steps`, `rebind_steps` | Slab request carried in the entry | The slab re-shown, or the plane with the refusal named |
| Probe on a slab cell | `volume_probe` | Slab active | `slab-probe` refusal |
| Thickness control maximum | `facts` and `slabFacts` `maxThicknessMm` | Computed after every draw by the admission rule | The control's `max`, before the first slab |
| More row and slab section | Reachable viewer controls | Single-viewer inventory | `more.html:167` and `more.html:394-410` |
| F-203 plane consumers | `resolve_plane`, `show_ortho`, `present_cpu_plane` | Unchanged | Unchanged output, AC10 |

Owners: thickness and `step_mm` are millimetres and indexes are voxels
(`F-054-design.md:173`). `ocelli-volume` owns the count, the step, the frame,
the named in-volume reach and the inverse used for the maximum. The worker
owns admission order, the device limit and the byte budget. The page owns only the selection between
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
| Slab cell | Equal request repeated | `slab_stagings` unchanged, data marked dirty and one redraw (`graph.rs:4461-4465`) | Not an error |
| Tier C cell | Thickness above 0, any blend | `tier-c-unavailable`, no host slab buffer | The tier C plane stays (ruling Q2) |
| Full graph | First slab request of a cell | `slab-capacity` | The plane stays |
| Any slab cell | Request whose bytes beside every held stamp exceed the budget | `slab-budget`, maximum reported | The last drawn view stays |
| Named slab past an end | Thickness reaching past index 0 or the last index | `slab-incomplete`, maximum reported | The last drawn view stays (ruling OQ2) |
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
| Held `SlabStamp` | `commit_slab` (`graph.rs:4501`) | The slab binding | None | Counted in `held`, dropped by the next staging or `install_recovered` |
| Slab value and mask textures | `stage_slab` (`graph.rs:5538`) | The slab row and its `SlabTag` | The tick after a successful upload | A failed upload keeps the last binding, a retry restages |
| Slab row | `register` at the first slab request | The cell, until release | The surface moved onto it | Capacity refusal registers nothing |
| The cell's one surface | `bind_surface` at the bind, then `move_surface` | The canvas, one per cell (`F-203-design.md:1769-1770`) | The row holding it draws | A refused move leaves it where it was |
| Visible pixels | The slab or stack fragment | `held_slab` or `held_plane` | The presented event after the tick | An absent column draws the bound surface's cleared black (`graph.rs:5443-5450`) |

Every side effect before the commit point: the row registration, the
surface move and `set_voi` happen before `show_slab`. A refusal after the
surface move and before a successful upload moves the surface back, so a
refused request never replaces the last usable view. The equal-request rule
is the graph's, and an equal request still marks data dirty, so the
duplicate control asserts `slab_stagings`, not dirt. The injected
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
| AC12 | Ceilings before allocation, hand-computed with step 1.0 and a 4 by 3 plane. With `max_tex_3d` 7: `S` 3, maximum 6.0, thickness 6.0 and 7.9 admit count 7, thickness 8.0 refuses `slab-extent`. With nothing held and a budget of 4 * 3 * 5 * `Br` bytes: `C` 5, maximum 4.0, thickness 6.0 refuses `slab-budget`. With a budget below 4 * 3 * `Br`: `C` 0, every thickness refuses `slab-budget` and the maximum is 0. Two cells, both 4 by 3: cell 1 holds a slab of count 5, the budget is 12 * (5 * `Bs` + 7 * `Br`), and cell 2's first request admits count 7, exactly at the budget, refuses count 9 with `slab-budget`, and reports `S` 3, maximum 6.0. Width 4 above a `max_tex_3d` of 3 refuses `slab-extent` at every thickness and the maximum is 0. No refusal changes `slab_sample_calls` | Pure admission host test with `Bs` and `Br` the pinned per-sample bytes, the two-cell row setting the admission function's `held` input to 12 * 5 * `Bs` | `ExtentUnavailable` reached only after the host buffer exists, which traps the worker | implementation |
| AC13 | The maximum round-trips. Step 0.8, `S` 3: `slab_thickness_for` is `f64` 6 * 0.8, which is 4.800000000000001, and counts 7. A typed 4.8 counts 5, because 3 * 0.8 is above 2.4, and the reply names 5 | `slab_frame.rs`, worker host test | A page or worker that derives the count from the thickness itself | implementation |
| AC14 | Refusal and recovery: non-finite, negative or 0 thickness on `slab` refuses `slab-thickness`, blend 4 refuses `slab-blend`, an injected failed upload keeps the last binding and a valid retry draws, before and after settlement | Worker host tests, `slab.mjs` `f-253-refusal-retry` | A partial commit, a clipped image, a blanked cell | implementation and integrated browser |
| AC15 | Slab row and surface: the first slab request registers one row, later requests reuse it, a full graph refuses `slab-capacity`, and thickness 0 then above 0 then 0 keeps one canvas, with `uploads` unchanged by the moves | An in-crate `#[cfg(test)]` row in `graph.rs` beside `surface_grouping_tests` (`graph.rs:6890`), on the registry seam: the transition clears `from`'s `surface_bound` and frame texture, sets `to`'s, marks `to` camera dirty and leaves `uploads` and `slab_stagings` unchanged, and changes nothing on each refusal: a `from` with no attached surface refuses `GraphError::SurfaceNotAttached`, an unknown `to` refuses `GraphError::UnknownViewport`, and a `to` that already holds a surface refuses `GraphError::SurfaceAlreadyBound`, one row each, run under `gate gpu` because the registry seam needs a graph over a device. Registration and the capacity refusal on a volume worker GPU row under `gate gpu`. One canvas across thickness 0, above 0 and 0 is the `slab.mjs` GPU row `f-253-surface`, reading the canvas bytes after each switch and the worker's registration count | A second surface on one canvas, or a re-registration per mode change | implementation, integrated GPU and integrated browser |
| AC16 | Blend change: `slab_stagings` unchanged by `set_slab_blend` and by `set_voi` on a slab row, `slab_sample_calls` unchanged, one redraw. Window change on a slab cell: a uniform update only | Graph test on `slab_stagings`, worker host test on `slab_sample_calls` | A control that recomputes or restages on blend or window | implementation |
| AC17 | Lifecycle: source change, generation bump and release while a slab request is pending discard the late reply, and an equal `show_slab` leaves `slab_stagings` unchanged | `slab.mjs` `f-253-ownership` for the reply discard only, since the page cannot read the counter, and a graph test for the equal request | A late reply adopted, a duplicate texture, a double release | integrated browser |
| AC18 | Device loss with a slab cell re-shows the slab, and the presented thickness names it. A re-show the rebuilt device refuses draws the plane with the refusal named | Host tests over `reshow_entries` and the step lists, F-203's `recovery_action` pattern (`F-203-design.md:1045`, `1115`) | A slab cell returning as its centre plane while the controls say MIP | implementation |
| AC19 | Trap respawn: a slab cell comes back as its slab | `slab.mjs` trap row on the panic-probe build | Controls saying MIP over a plane | integrated browser |
| AC20 | Probe on a slab cell refuses `slab-probe` and the readout names it. At thickness 0 the probe is F-203's | Worker host test, `slab.mjs` | A centre-plane value labelled as the slab's | implementation and integrated browser |
| AC21 | Named slab past an end, ruling OQ2. Dims [4, 3, 5], named sagittal: `named_slab_reach` is 1 at index 2 and 0 at index 0. At index 2 with step 1.6, thickness 5.0 (one step) admits and thickness 6.4 (two steps) refuses `slab-incomplete`, its refusal carrying the maximum 3.2, `slab_thickness_for` at one step. An oblique slab leaving the volume draws byte 0 at a hand-chosen absent pixel on the bound surface | `slab_frame.rs` for the reach, worker host test for the refusal and maximum, `slab.mjs` GPU row asserting the refusal's maximum on the past-end row and the oblique byte 0 | Absent drawn as stored 0, a reduction of the samples that landed (`volumes.md:374-376`), or the worker computing the reach itself | implementation and integrated browser |
| AC22 | The presented report names the graph's held slab after a resize and a window change, F-203's angle-row pattern | `slab.mjs` GPU row | A report built from the request | integrated browser, GPU |
| AC23 | Wire codes: each slab refusal has its own code and name in `VolumeRefusal` and `REFUSAL_NAMES`, and code 28 no longer covers the slab variants | Rust map test, JS vocabulary row | Two refusals sharing a code, or a code of 0 | implementation |
| AC24 | Remote: on a DICOMweb cell the slab controls are absent or disabled wherever the MPR mode is refused, and nothing is sent | `slab.mjs` over the DICOMweb panel | A remote slab drawn through an undeclared surface | integrated browser |
| AC25 | Existing suites pass on the integrated tree: `gate --floor`, `gate viewer-browser`, `gate gpu` | Permanent suites | A slab change that breaks the stack route, links, marks or F-203 | integration |
| AC26 | More and Use name the delivered state, the tier answers, the slab-cell probe refusal against cornerstone (ruling Q5), the composite divergence, and the corrected negative-slope sentence | Updated pages, with `preview.rs`'s `more_and_use_are_static_pages` (`examples/folder-viewer/tests/preview.rs:764`) green | Library-only status passed off as viewer availability | integration |
| AC27 | Size: the volume module and the render module are measured before and after | `bin/ocelli.sh wasm-volume`, `bin/ocelli.sh wasm`, `python3 scripts/pin_and_size_check.py --with-size` | A guessed size, or a re-baseline past the ceiling | the size gate |
| AC28 | Performance: `viewer.mpr_first_plane`, `viewer.mpr_plane_step` (`tools/bench/subjects.json:260`, `272`) and `viewer.resident_memory` (`subjects.json:212`) re-measured on the final tree in release, raw observations, no threshold, plus `viewer.slab_step`, one thickness step's post to its `slabFacts` reply on the runner's own series, registered with no threshold (ruling OQ3) | End-of-sprint measurement batch | A debug timing, an unrun measurement claimed, or a busy-host figure | external, idle host |
| AC29 | A `slab` message with an extra or a missing own key is refused the F-230 way and nothing is drawn, and the `facts` record's trailing `maxThicknessMm` parses at its pinned offset | New rows in `examples/folder-viewer/src/volume-worker.test.ts` beside the existing per-kind key rows | A worker that ignores an unknown key, or a facts parse at F-203's old length | implementation, `gate packages` |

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
eight slices one implementer can finish and test in one bounded run. Each
slice ends with its own checks, which mirror every gate arm the slice's
files reach, and a self-review before the coordinator's review. Every slice
may start in order, slices 1, 2a and 2b first (ruling OQ4).

### Slice 1, `ocelli-volume` frames, reach, exact step, count and inverse

Write AC2, AC5, AC6, AC8, AC13 and AC21's reach rows in a new
`crates/ocelli-volume/tests/slab_frame.rs` first, red against today's tree.
Then refactor the named-plane axis resolution and the oblique index
transform into private helpers with bit-identical output, and add
`named_slab_frame`, `named_slab_reach`, `oblique_slab_frame`, the exact axis
branch, `slab_sample_count`, `slab_step_mm` and `slab_thickness_for`. If a
hand-computed row fails, the plan or the crate is wrong and the slice stops
for review. No tolerance changes.

Checks:
- `bin/ocelli.sh check ocelli-volume`
- `bin/ocelli.sh test ocelli-volume`, every existing file green, `slab.rs`,
  `ortho.rs`, `oblique.rs`, `mpr_planes.rs` and `tilted.rs` among them
- `bin/ocelli.sh clippy ocelli-volume` and `bin/ocelli.sh fmt`
- `bin/ocelli.sh gate docs` for the new public items' doc comments, and
  `bin/ocelli.sh gate native` for the shared crate's wasm32 and native build
- Mutation: remove the exact branch and confirm AC6 goes red, swap the
  normal's cross order and confirm AC5 goes red, return `index` from
  `named_slab_reach` and confirm AC21's reach row goes red

### Slice 2a, `ocelli-render` camera on the slab pass

Extract `CAMERA_WGSL`, give the slab module and layout binding 4, map the
slab fragment through it, and admit `Pass::Slab` in `set_view`. Write AC3
and AC4's native readbacks through a fitted camera on a slab row in
`crates/ocelli-render/tests/slab.rs`.

Checks:
- `bin/ocelli.sh check ocelli-render`, `bin/ocelli.sh test ocelli-render`
- `bin/ocelli.sh gate gpu` on a host with an adapter, the new rows and every
  existing slab, ortho and stack GPU row
- `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`,
  `bin/ocelli.sh gate docs`, `bin/ocelli.sh gate native`
- Mutation: drop the camera multiply in the slab fragment and confirm the
  fitted readback goes red, swap MIP and MinIP codes and confirm AC4 goes
  red

### Slice 2b, `ocelli-render` blend, identity, counter and surface handover

Add `set_slab_blend`, `SlabTag` with `held_slab`, `slab_stagings`, and
`move_surface` with its private transition helper, and correct the
`show_slab` doc comment. Write the `set_slab_blend` and equal-request rows
on `slab_stagings` (AC16, AC17) in `crates/ocelli-render/tests/slab.rs` and
the in-crate `move_surface` row beside `surface_grouping_tests` (AC15).

Checks:
- `bin/ocelli.sh check ocelli-render`, `bin/ocelli.sh test ocelli-render`
- `bin/ocelli.sh gate gpu` on an adapter for the `slab_stagings` rows and
  the in-crate `move_surface` rows, which are `#[ignore]` for a real adapter
  like their `surface_grouping_tests` neighbours (`graph.rs:7088-7090`)
- `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`,
  `bin/ocelli.sh gate docs`, `bin/ocelli.sh gate native`
- Mutation: restage in `set_slab_blend` and confirm AC16 goes red, leave
  `from`'s `surface_bound` set and confirm the in-crate row goes red, drop
  the already-bound check and confirm its row goes red

### Slice 3a, the worker's admission, codes, facts and exports

Parse and admission as a pure function, the `held + request` byte rule with
`SLAB_HOST_BYTES`, `Bs` and `Br` and their pins, the codes and names,
`CellSlab` state, the `slabFacts` record, the `facts` record's trailing
maximum with every consumer of that record (the Rust encoder and its pin,
the worker's `parseFactsRecord` and length check, the header contract and
the vitest fixture), the `slab_sample_calls` counter, and the three slab
exports with `VOLUME_EXPORTS`. Host tests for AC11 to AC14, AC16's worker half, AC21's
refusal and AC23. The GPU draw is a seam the wasm32 glue fills in slice 4.

Checks:
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`
- `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings`
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings`
- `bin/ocelli.sh fmt`, `bin/ocelli.sh gate docs`, and the size check's unit
  suite, `python3 -B -m unittest discover -s scripts/tests`, for the
  `VOLUME_EXPORTS` change
- `npm run test`, the `gate packages` arm, for the facts parser and its
  fixture at the new length
- Mutation: move the ceiling check after `slab_samples` and confirm the
  `slab_sample_calls` row goes red, drop `held` from the byte rule and
  confirm the two-cell row goes red

### Slice 3b, the worker's recovery, probe and presented payload

`ReshowEntry` with the slab request, the extended `recovery_steps` and
`rebind_steps`, the `slab-probe` refusal, and the presented payload's
thickness read from `held_slab`. Host tests for AC18 and AC20 and the
payload layout.

Checks:
- the same four Rust lines as slice 3a
- Mutation: drop the slab request from `ReshowEntry` and confirm AC18 goes
  red, write the payload thickness from the request and confirm the payload
  row goes red

### Slice 4, the wasm32 glue and the canvas table

The slab draw arm through `with_volume_graph`, the slab row id in
`ViewportRow`, `move_surface` on mode change, resize on the row holding the
surface, and the recovery driver's slab steps. Native volume worker GPU
rows for AC15's registration and capacity under `gate gpu`. Build and
measure the modules.

Checks:
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings`
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib -- --ignored --test-threads=1` on an adapter
- `bin/ocelli.sh wasm-volume` and `bin/ocelli.sh wasm`, then
  `python3 scripts/pin_and_size_check.py --with-size`, the before and after
  figures recorded in the slice handoff
- `node examples/folder-viewer/tests/browser/mpr.mjs` after the module
  build, so F-203's suite is green at slice 4's tree
- `bin/ocelli.sh gate wasm`, `bin/ocelli.sh gate docs`

### Slice 5, the worker script, the page and `slab.mjs`

The `slab` kind, its key list, the vocabulary, the `slabFacts` parse, the
page's use of the `facts` record's trailing maximum (its parse lands in
slice 3a), the page controls committing on
`change`, selection, batching, reply discard, drawn-index restore and trap
resume, and `examples/folder-viewer/tests/browser/slab.mjs` with a tier C
headless row set and a GPU row set launched with `mpr.mjs`'s `GPU_ARGS`
(`mpr.mjs:114`) and its adapter counter, `f-253-surface` among them. The
fixture series is built in the test, never corpus data in git, with slices
`k - 1`, `k`, `k + 1` holding 0, 30 and 300 around the still index `k`.
`slab.mjs` joins the `viewer-browser` arm in `bin/ocelli.sh` beside
`mpr.mjs` (`:395`) and its list (`:70`).

Checks:
- `npm run test`, the `gate packages` arm (`bin/ocelli.sh:608-609`), with
  new rows in `examples/folder-viewer/src/volume-worker.test.ts` for the
  `slab` own-key list (AC29), the `slabFacts` parse and every new
  `REFUSAL_NAMES` row, and new rows in
  `examples/folder-viewer/src/page-volume.test.ts` for the plane-or-slab
  selection and the drawn-index restore
- `bin/ocelli.sh test ocelli-folder-viewer --test preview`, the `gate test`
  arm for `examples/folder-viewer/tests/preview.rs`, which includes
  `page.html` and holds F-203's page assertions
- Rebuild all five wasm modules, then `bin/ocelli.sh gate viewer-browser`,
  every suite, `mpr.mjs` and `slab.mjs` included
- `bin/ocelli.sh gate lint` and `bin/ocelli.sh gate types`, with
  `npx tsc --build --force` in a worktree
- The page duplicate top-level declaration scan after the `page.html` edit
- Mutation: send `slab` at thickness 0 and confirm AC10 goes red, drop the
  drawn-index restore and confirm the refusal row goes red, admit an extra
  `slab` key and confirm AC29 goes red

### Slice 6, documents, bench and LLD preparation

`more.html:167` and the slab section `more.html:394-410` move to the
delivered state with the tier answers, the slab-cell probe refusal against
cornerstone (ruling Q5), the composite divergence and the corrected
negative-slope sentence. `use.html` gains the slab control sentence beside
F-203's MPR text (the tier C sentence at `use.html:967` included). The
`feature-availability.md`, `volumes.md`, `viewport.md`, `render-graph.md`
and `benchmarks.md` text for `/complete-feature` step 9 is prepared in the
handoff. `viewer.slab_step` lands in `tools/bench/subjects.json` with its
runner `tools/bench/src/runners/viewer_slab_step.mjs`, beside
`viewer_mpr_plane_step.mjs`, reusing `tools/bench/src/viewer_mpr_work.mjs`'s
workload, with F-203's sample validity and tier rules
(`F-203-design.md:2108-2140`) and unit rows beside
`tools/bench/tests/viewer_mpr_work_test.mjs`. No figure is recorded until
the end-of-sprint batch (ruling OQ3).

Checks:
- `python3 scripts/prose_check.py`, `bin/ocelli.sh gate bench`
- `bin/ocelli.sh test ocelli-folder-viewer --test preview` for the More and
  Use pages
- `bin/ocelli.sh gate --floor` once on the integrated tree, then the feature
  profile once

Rejected alternatives:

- Re-registering one row between `Pass::Stack` and `Pass::Slab`. Ruled out
  by the answer to Q3.
- Two wgpu surfaces over one OffscreenCanvas, and a second canvas element
  per cell. Ruled out by OQ1.
- `slab_plane(OrthoPlane)` for named planes. It is not F-203's geometry.
- A host reduction anywhere (`allocation.json:5570`, `F-054-design.md:171`).
- Retaining the `SlabImage` for a blend change. `set_slab_blend` costs no
  host memory.

Estimate, 6w provisional. The 4w estimate counted a server route and a
transferred grid that no longer exist. The work now is the library slices 1,
2a and 2b with GPU readback evidence, about two weeks together by F-054's
and F-203's slab and plane rows of similar shape, the worker slices 3a and
3b and the glue slice 4, about two weeks together judging by F-203's slices
C2a to D, slice 5's page and browser work, about a week including the GPU
row set, and two to three days for slice 6. Splitting slices 2 and 3 moves
no work, so the estimate does not change. F-203's slice reviews ran to
twelve passes (`F-203-design.md:2104`), so the review loops are inside each
week rather than added. The operator already accepted that the volume
stories may carry part of their work to S50 (`F-203-design.md:1680-1681`).
`docs/sprints/BACKLOG.md:443` still reads 4w. The coordinator changes it to
6w, and `/complete-feature` reconciles the ledgers to it. This plan does not
edit `BACKLOG.md`.

## Dependencies, write ownership and resources

Declared dependencies (`docs/sprints/BACKLOG.md:443`): F-203 and F-054.
F-054 is done. F-203's code is integrated on `sprint/s49` at `40cc0b87`,
`BACKLOG.md:432` still reads `in-progress` at this tree, and the lead ruled
F-203 code-complete with only its measurement rows remaining (ruling OQ4).
Slices 1 and 2 do edit files F-203 changed: `git log -- crates/ocelli-render/src/graph.rs`
shows F-203 slice D fix rounds, and `git log -- crates/ocelli-volume/src/ortho.rs`
shows F-203 slice A. OQ4's ruling, not file ownership, is what lets them
start.

Write set by slice: slice 1 `crates/ocelli-volume/src/slab.rs`, `ortho.rs`,
the new test file. Slices 2a and 2b `crates/ocelli-render/src/graph.rs`,
`slab.rs`, `shaders/slab.wgsl`, `crates/ocelli-render/tests/slab.rs`.
Slices 3a, 3b and 4 `crates/ocelli-wasm/src/volume.rs`, `canvas.rs`,
`scripts/pin_and_size_check.py`, and in slice 3a also `volume-worker.js`
and `volume-worker.test.ts` for the facts record. Slice 5 `volume-worker.js`,
`volume-worker.test.ts`, `page.html`, `page-volume.test.ts`, the new
`slab.mjs`, `bin/ocelli.sh`, and `preview.rs` where an F-203 page assertion
moves. Slice 6 `more.html`, `use.html`, `tools/bench/subjects.json`, the new
runner and its unit rows. F-251, F-252 and F-254 also touch `page.html`,
`volume.rs` or `graph.rs` this sprint, so the sprint's shared-file order
applies. The adapter is one exclusive resource for `gate gpu` and the GPU
browser rows.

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
exceeds a frame, nothing changes in the design, because the thickness input
already commits on `change`, not on `input`.

What invalidates evidence: any provider, shader, tolerance, plan status or
boundary change after a run, and a wasm boundary change re-runs the size
check.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, the three slab exports in `volume.rs`,
  `volume_slab`, `volume_slab_facts` and `volume_refusal_max`, the third
  reading the last slab refusal's requested-frame maximum, one number or
  none, the D1 scope amendment after slice 3b review pass 7.
- Pixels across the boundary: no. Control values go down, the slab facts
  record and ring events come up. The sample grid lives in the worker's
  linear memory and goes to the device.
- Render-loop allocation: none. Textures are created at `show_slab`, a row
  at the first slab request, and the host grid once per accepted request,
  bounded with every held stamp by `SLAB_HOST_BYTES`. A tick allocates
  nothing new.
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): full, through the four slab pipelines with the camera,
  within the adapter's reported `max_tex_3d` (`caps.rs:2096` states
  the limit is reported unclamped) and `SLAB_HOST_BYTES`, each refused by
  name.
- Tier B (WebGL2): declared full on the same shader within the adapter's
  reported `max_tex_3d`, where the HLD's 256 is a floor and not the value.
  A plane wider or taller than the limit refuses `slab-extent` at every
  thickness, and its `facts` reply reports a maximum of 0. Evidence open until a run resolves tier B.
- Tier C (CPU): unavailable by name. Every blend at a thickness above 0
  refuses `tier-c-unavailable` before `slab_samples` allocates, and a
  thickness 0 cell draws F-203's tier C plane through the worker's
  `present_cpu_slot` (`volume.rs:2973`), which calls `present_cpu_plane`
  (`crates/ocelli-render/src/ortho.rs:239`). No CPU reducer exists by ruling. Cornerstone's classic
  volume viewport throws under CPU rendering (`BaseVolumeViewport.js:349`)
  and its generic planar CPU path drops the slab thickness
  (`CpuVolumeSliceRenderPath.js:186`), so this is at the 5.8.2 floor.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC2 counts, AC5 named frame, AC6 identity and no edge absence, AC8 oblique frame, AC13 round trip, AC21 reach, each hand-computed above, citing PS3.3 C.7.6.2.1.1 and Table C.7-10 and `docs/lld/volumes.md:358-381` | `crates/ocelli-volume/tests/slab_frame.rs`, new |
| fixture | AC3 and AC4 display values through the camera on a slab row, PS3.3 C.11.2.1.2.1 and C.11.1, HLD section 18.4 | `crates/ocelli-render/tests/slab.rs` |
| fixture | AC21 named past-end refusal and its maximum, the oblique absent byte 0 | `volume.rs` host tests, `slab.mjs` |
| fixture | AC12 ceilings with step 1.0 and a 4 by 3 plane, the `C` 0 row and the two-cell budget row | `volume.rs` host tests |
| unit | `set_slab_blend` refusals and `slab_stagings` unchanged, the equal request on `slab_stagings`, `held_slab` after upload and after recovery | `crates/ocelli-render/tests/slab.rs` |
| unit | The `move_surface` transition on the registry seam and its three named refusals, under `gate gpu` | in-crate `#[cfg(test)]` row in `crates/ocelli-render/src/graph.rs` beside `surface_grouping_tests` |
| unit | Admission order, `slab_sample_calls`, codes and names, `slabFacts` and `facts` layouts, probe refusal, reshow entries and step order, presented payload | `crates/ocelli-wasm/src/volume.rs` tests |
| unit | AC29 `slab` own keys, `slabFacts` parse, `facts` length, new vocabulary rows, the page's plane-or-slab selection and drawn-index restore | `examples/folder-viewer/src/volume-worker.test.ts`, `page-volume.test.ts`, under `gate packages` |
| GPU | AC15 row registration and capacity on a real adapter | volume worker GPU rows, `gate gpu` |
| browser | AC1, AC9 to AC11, AC14, AC15's `f-253-surface`, AC17's reply discard, AC19 to AC22, AC24 | `examples/folder-viewer/tests/browser/slab.mjs`, new |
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
- A named slab past an end refuses by name (ruling OQ2).
- The probe refuses on a slab cell, which the More page names against
  cornerstone (ruling Q5).

## Deviations

None. Tier C unavailability is D-07's declared answer applied to an
existing provider ruling (`allocation.json:5570`). The library additions
are API, not departures from the HLD.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/volumes.md`, "Thick slab": the two frame constructors,
  `named_slab_reach`, the exact axis branch, the pre-count and the inverse,
  and `:378-379` corrected to reduce modality values, per
  `render-graph.md:356-360`.
- `docs/lld/render-graph.md`, "Thick slab": the camera binding, `set_view`
  on a slab, `set_slab_blend`, `held_slab`, `slab_stagings` and
  `move_surface`. `:374-375` gains "and marks data dirty". `:365-367` is
  qualified to an unbound target, because a bound surface clears to black
  (`graph.rs:5443-5450`).
- `docs/lld/viewport.md`, "Thick slab": a bound surface clears, so an absent
  slab pixel on a cell draws black, and the previous-colour rule at `:327`
  holds for an unbound target only. The showcase paragraph at `:304-311`
  gains the slab row and the surface handover.
- `docs/lld/feature-availability.md`: one row for the showcase slab with
  the three tier answers, beside the CPU MPR row at `:36`.
- `docs/lld/benchmarks.md`: the `viewer.slab_step` subject (ruling OQ3).

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the matrix row at `:167` and the
  slab section at `:394-410` move from "Not yet" to the delivered state, the
  tier sentence at `:409` is corrected to "MIP, MinIP and average reduce
  modality values, after the rescale, and then apply the one VOI stage.
  Tiers A and B draw it. Tier C refuses by name, because there is no CPU
  reducer.", because today's "reduce stored samples" is false for a
  negative slope (`slab.wgsl:5-8`, AC4), the library sample at `:399-407`
  gains the frame constructors, and the MPR section at `:359` gains the two
  controls.
- `examples/folder-viewer/src/use.html`: one sentence on the slab controls
  beside the tier C MPR sentence at `:967`. `use.html:223` lists slab under
  `ocelli-volume` already and stays true.
- `README.md`: no change. It does not inventory viewer controls.

## Open questions

None. OQ1 to OQ4 are ruled below and applied in the body.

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

## Lead approval, 2026-11-29

Redesign review passes 1 to 3 against the delivered volume worker route. Pass 3 found one defect, `GraphError` deriving `Copy` while `SurfaceError` does not, and the coordinator applied its amendment, the unit variant `GraphError::SurfaceNotAttached`, with both citations re-read. Every other finding is closed. The plan is approved at 6w and implementation starts with slice 1, then slices in the plan's order.

## Lead rulings after slice 1 review pass 1, 2026-11-29

- **S1.** AC6 drives each named plane at the thickness `slab_thickness_for(frame, reach)` gives for that plane's own reach, and asserts the count, so the sagittal exact branch is exercised and its removal goes red.
- **S2.** AC8 gains a hand-computed row with a non-zero volume origin, so dropping `- volume_origin` in `oblique_slab_frame` goes red.
- **S3.** A row with a non-unit direction cosine exercises the exact branch's `* length` factor, hand-computed from PS3.3 C.7.6.2.
- **N1.** AC13 pins the literal `4.800000000000001`. **N2.** `named_origin_index` refuses a zero extent by name before `width - 1`, with a row. **N3.** Slice 6's LLD update names the one ULP move of `step_mm` on existing `slab_plane` frames.

## Lead rulings after slice 2a review pass 1, 2026-11-29

- **S1.** A slab row on an unbound target clears before it draws, as a bound target already does, so a pan never leaves stale grey in pixels outside the drawn area. A native GPU row pans a slab on an unbound target and reads the uncovered pixels as the clear colour, red with the load op restored.
- **S2.** AC3 and AC4's fixtures give their two texel columns different values, so a mirrored texel index goes red.
- **N1.** The `CAMERA_WGSL` doc names `tier_b_fragment_module()` as the includer. **N2.** The slab Nearest override in `set_view` is removed if the slab pipeline has no linear lane, or made observable by a row if it does. **N3.** AC3's comment names the rows that reject window-then-average and an integer mean (tests/slab.rs around 620 to 640, and AC10). **N4.** `CAMERA_WGSL` becomes `pub(crate)` with no crate-root re-export.

## Lead rulings after slice 2b review pass 1, 2026-11-29

- **D1.** A GPU row reads the pixels `set_slab_blend` draws after a tick and asserts they are the new blend's hand-computed values, red when the pass blend is left unchanged. AC16's one redraw after `set_voi` is ticked and asserted.
- **D2.** Rows for each of `set_slab_blend`'s refusals: tier C, an uncompiled blend and a row with no slab binding, each red with its check disabled.
- **D3.** Rows assert `held_slab` is cleared after `rebind` and after `install_recovered`, each red with its clear removed.
- **S1.** An unknown viewport id in `set_slab_blend` refuses as `show_slab` does, `SlabError::Upload(UploadError::UnknownViewport)`, with a row.
- **S2.** The thickness row uses three samples, which `included_count` can produce, and expects 5.0 mm from PS3.3 C.7.6.2, and its comment is true.
- **S3.** Rows pin the tag update on the same-pixels branch and the stamp update in `set_slab_blend`, so a later equal `show_slab` draws the blend the tag names.
- **N3, decided.** An equal-pixels request for a different plane updates the held `PlaneStamp` to the new request, because the pixels on screen are what that request asked for and slice 3a reads the drawn index from it. A row asserts it.
- **N1, N2.** The move row's doc says the frame-texture drop is not natively observable. The fixture exemption follows the move, and the grouping `debug_assert`'s comment lists every writer. **N4** is slice 6's.

## Lead rulings after slice 2b review pass 2, 2026-11-30

- **D2, tier C.** `set_slab_blend`'s tier C refusal is reachable natively: `install_recovered` sets the graph's tier from `Recovered.caps`, whose fields are public. A row builds a tier A graph, installs a recovery with `Caps { tier: Tier::Cpu, .. }`, and asserts `set_slab_blend` refuses `TierCUnavailable`, red with the check at graph.rs around 4828 disabled. The doc comment that called the case unreachable is corrected.
- **Citation.** The blend rows cite PS3.3 C.11.2.1.3.2, LINEAR_EXACT, the function this chain uses. The pass 1 ruling's C.11.2.1.2.1 was the coordinator's error.
- **Nitpicks.** A row ticks after a `move_surface` so the exemption transfer is pinned, the AC16 doc says the frame after `set_voi` is counted rather than read (or the row reads it), and a row asserts `held_slab` is cleared by `rebind_stored`.

## Lead rulings after slice 3a review pass 1, 2026-11-30

- **D1.** A `slab` message at thickness 0, or negative zero, refuses `slab-thickness` as AC14 says. The self-review change that routed it to the plane path is undone. Q1's thickness 0 rule is the page's: it sends `plane` at 0, never `slab`.
- **D2.** A refusal's reply carries the requested frame's maximum, read from the record the refusal answers with, never from the last draw's facts. A row tells the two apart.
- **D3.** Rows for the thickness and blend refusals, each red with its check removed.
- **D4.** A row where `held` changes admission's answer (sample counts chosen so the request fits alone and not beside the held stamps), and a row that pins the `own_stamp` clone term, each red with its term dropped.
- **D5.** The clone term reads the graph's held slab binding, which a plane request does not clear, so a slab, plane, slab sequence charges the real peak. A row drives that sequence.
- **S1.** `Br` counts the upload's padded row (256-byte alignment) and its mask, per texel and per row as the upload actually stages them, and `Bs` is pinned against the stamp type itself. The doc claim is true for narrow planes.
- **S2.** The `SLAB_HOST_BYTES` comment states the count its arithmetic gives, and its pin derives the count rather than comparing the literal with itself.
- **S3.** A row pins the plane draw's reported maximum on a GPU cell.
- **S4, and an amendment to slice 4.** The 256 tier B floor stays only as the value before a device opens. Slice 4 sets `slab_max_tex_3d` from the adapter's `max_texture_dimension_3d` when the device opens and again after every recovery, with a row each, and the facts index reads the graph's held stamp rather than the request.
- **S5.** The JS refusal merge keeps the requested maximum, with a row, and the vacuous assertion is replaced by one that can fail.
- **Nitpicks.** `SlabCapacity`'s allow gives its reason, and `SlabAdmission`'s test-only fields are `cfg(test)`. Slice 3b's probe refusal stays where it landed and slice 3b's review counts it.

## Lead rulings after slice 3a review pass 2, 2026-11-30

- **S2.** A held slab's real cost counts the `SlabImage` the worker's `CellSlab` retains as well as the graph's stamp. The byte rule's `held` and the clone term both charge the retained image, per sample, measured and pinned by a test, and the `SLAB_HOST_BYTES` comment states the count of full slabs the budget then holds, derived by its pin. The image is kept, because slice 3b's recovery re-shows from it. A row with held slabs at the real cost refuses the request the old accounting admitted.
- **S1, amendment to slice 4.** Slice 4 owns three named rows under `gate gpu`, on a GPU cell with the slice 3a D5 fixture: a slab, then a plane, then `volume_facts` bytes 56 to 64 read as 4.0. The same slab sent again refuses with code 63. A sagittal plane reports 3.2 at index 2 and 0.0 at index 0. They pin the `is_cpu` gate in `plane_draw`, the plane path's `slab_stamp` preservation and the clone term `plane_draw` passes. Slice 4 also keeps the worker's held-stamp mirror in step with the graph's `held_slab`, or reads the term from the graph.
- **N1.** The `Bs` pin compares the stamp type's real size with the constant, and graph.rs's compile-time assert names the constant. **N2.** The vitest row asserts both sends reached the export.

## Lead rulings after slice 3a review pass 3, 2026-11-30

- **S1, the pass 2 ruling corrected.** `held` covers every cell's held slab, the requesting cell included, and charges each one's stamp and retained `SlabImage`. The clone term is the stamp `commit_slab` clones and nothing more, because the requesting cell's old image is already in `held` and the new image replaces it rather than living beside a copy. The pass 2 sentence charging the image in the clone term double counts and is withdrawn. The `slab_held_bytes` doc says which cells `held` covers. The clone row is re-derived with `held` at the requesting cell's own real held cost, and goes red with the image added back to the clone term. The `SLAB_HOST_BYTES` comment's full-slab count is re-derived by its pin.

## Lead rulings after slice 3b review pass 1, 2026-11-30

- **D1.** A re-show charges what the rebuilt device actually allocates. The retained `SlabImage` is already in `held` under pass 3's ruling and the re-show reuses it, so `reshow_slab`'s admission charges no second image. A row stages a slab at exactly the budget and re-shows it on an identical rebuilt device, admitted, red with the second image charged.
- **D2.** The surface moves to the slab row only once the re-show's admission succeeds. A refused re-show leaves the surface on the plane row, or moves it back there, and the plane draws with the refusal named, as the ownership section's rule says. A row drives the refused re-show and reads the plane drawn on the surfaced row, red with the move ahead of the admission.
- **S1.** A row pins the re-show's clone term, red under a non-zero clone.
- **S2.** The `rebind_steps` doc says what canvas.rs runs today. Slice 4 owns the canvas loop reaching the slab steps, and its rows drive them.
- **S3.** The JS half lands in this slice: the worker's presented-payload parser reads bytes 28..32 into the presented event as the thickness, and its header comment and the vitest fixtures describe the new length. Slice 5 consumes the value on the page.
- **S4.** The choice `held_frame` makes, the thickness from `held_slab` after the tick, is a host-callable function with a row, red when it reads the request. The wasm32 glue only calls it.
- **S5.** The worker's `slab_stamp` mirror follows the graph on all three recovery paths: set on an admitted re-show, cleared on a refused one and on a slab-then-plane cell. A row covers each, red with its update removed, and the comment claiming the mirror stays in step is true.
- **Nitpicks.** The `stage_slab_series` doc says `k + 10j + i`. The payload row's comment names the tier C `Slot` frame it uses. The payload doc says the thickness is the staged span, (count - 1) times the step, not the requested value. A host row probes a cell after slab, then plane, and gets F-203's probe.

## Lead rulings after slice 3b review pass 2, 2026-11-30

- **D1.** A re-show admits with the re-show's term and reports the control's maximum with the first-draw term, because the next request allocates a new image. A row pins the reported maximum after a re-show equal to the one before the loss on an identical device, red with the re-show term in the maximum.
- **S1.** The D1 row's comment states the bytes over as the assertion computes them.
- **S2.** A cell's held cost is its stamp, read from the `slab_stamp` mirror, plus its image, read from `cell.slab`. `slab_held_cell_bytes`' doc says so, and the D1 and S1 rows use that rule.
- **S3.** The host row pins the step lists, and its comment says the driven half cannot see a surface. Slice 4's `gate gpu` rows read the plane drawn on the surfaced row after a refused re-show, a fourth named row beside pass 2's three. `slab_reshow_steps` takes the admission's answer and starts at what follows it.
- **Nitpicks.** The S4 row stays ignored and runs under `gate gpu`, whose comment counts the ignored rows it runs. Slice 4 sets the stamp mirror only once the re-show's show succeeds. `reshow_slab`'s doc says `held` covers the surviving cells and the re-showing cell's retained image.

## Lead rulings after slice 3b review pass 3, 2026-12-01

- **D1, option (b).** The control's maximum is what the cell's next request admits, on a first draw and after a re-show alike. It is derived from the same admission rule the request meets, not from a separate term, so the two cannot drift. Rows at two budgets the review names, 20,000 and 21,000, on an identical device before the loss and after the re-show: a fresh request at the shown maximum admits and one step above refuses. Each row goes red when the maximum ignores `held` or leaves out the cell's own new stamp and image. Pass 2's equality before and after the loss follows from this and is not pinned on its own.
- **S1.** One host-compiled function gives a cell's held cost, its stamp from the `slab_stamp` mirror plus its image from `cell.slab`. The rows call it and slice 4's glue will call it. The inline copies go, and every doc that says the glue sums over the graph's held slab rows says the function instead.
- **Nitpicks.** `SlabReshowStep::Admit` goes if nothing constructs it. Slice 4 updates the `gate gpu` comment's ignored-row count when it adds its row.

## Lead rulings after slice 3b review pass 4, 2026-12-01

The shown maximum has drawn findings on four passes because each fix covered one path. This ruling states it once as a property.

- **D1 and S1, one function.** The shown maximum is a function of the cell's state after the request's outcome, whatever the outcome: admitted, refused, re-shown, or a first draw. It is the largest thickness the admission rule would admit for that cell's next request in that state, and it is never below the thickness the cell holds, because an equal request short-circuits and admits. One function computes it by the admission rule's own charge, calling `cell_held_bytes` for the held term. `admit_slab` and the maximum share that charge, and no second derivation of the steps, reach or thickness remains. A refusal leaves the state unchanged, so its maximum is the one that state already showed.
- **D2, the property is the test.** Every row that reads a shown maximum drives two requests in that same state: one at the maximum, which admits or short-circuits, and one a step above, which refuses. The rows cover a first draw, a draw from a cell that already holds a slab, a refusal, a re-show at budgets 20,000 and 21,000, and two cells where the other cell's held slab moves the maximum by a step. Each mutation pass 4 lists turns a row red, including dropping other cells' `held` and passing `own_held` as 0.
- **N2 resolved by D1.** The maximum is never below the held thickness, so the range input never clamps the held value. Slice 4's brief still says a clamped value is never sent as a new request.
- **N1.** The 21,000 row's doc says what the pre-pass-3 code showed before the loss and after the re-show.

## Lead rulings after slice 3b review pass 5, 2026-12-01

- **D1, option (a).** A refusal's maximum names the requested frame, as slice 3a's refusal record already does: the largest thickness the admission rule admits at that frame in the unchanged state. The clamp at the held thickness applies only when the requested frame bitwise equals the held one, because only then does an equal request short-circuit. The property helper takes the frame it prices, and a row drives a refusal at a frame other than the held one, the review's sagittal 2 then sagittal 0 case, reading 0.0 and admitting or refusing at that frame as the property says. `the_refusal_record_carries_the_requested_frames_maximum` pins the requested frame's value.
- **S1.** A row re-shows a thin slab, the review's 6.0 at budget 18,624, and goes red under M7.
- **S2.** A row at budget 17,984 refuses 16.0 after a 6.0 draw and goes red with `own_stamp` 0 in the refusal call. A row reaches `slab_shown_max`'s zero-ceiling return through a cell whose room another cell has used up.
- **Nitpicks.** The 20,000 row's comment says the next 14.0 request short-circuits. The two clamp inputs that cannot matter are removed or commented as what they are. The admitted fold calls `cell_held_bytes`.

## Lead rulings after slice 3b review pass 6, 2026-12-01

- **D1 and S1, the maximum is read, never stored.** A cell's shown maximum is computed from the current state each time it is read, by `slab_facts`, the `facts` record and every reply that carries one, through the one function. No cell field caches it, so a refusal at another frame cannot leave a value behind and another cell's draw cannot leave one stale. A refusal reply carries the requested frame's maximum in its own field, the value slice 3a's refusal record names, and that value is never written into the cell. Rows: after a refusal at another frame, `slab_facts` reads the held frame's clamped maximum, with the property holding there. After another cell draws, the first cell's next read reflects it, with the property holding. Slice 5 owns the page re-reading a cell's maximum when any cell's held slab changes, and its brief names this.
- **S2.** Rows for a mode-only, a horizontal-only and a vertical-only difference from the held frame, each red with its comparison dropped from the frame test.
- **Nitpicks.** The `admit_slab` and `slab_shown_max` docs state the current rule. When the maximum is 0.0 the helper's at-maximum request uses a count-one thickness. `volume_slab`'s doc says what thickness 0 does. An existing row asserts the fold's input tuple equals the committed cell's.

## Lead rulings after slice 3b review pass 7, 2026-12-01

- **D1, a scope amendment.** The volume module gains a third slab export, `volume_refusal_max`, which reads the requested frame's maximum of the last slab refusal. Reaching the page otherwise needs a record layout change, and an export is the smaller change. This amends Scope's "No other export is added" and the Boundary section's export list to name it, and every place that counts the slab exports, including the size row and `VOLUME_EXPORTS`, names three. No pixel crosses the boundary through it: it returns one number or none.
- **S1.** The value has exactly `last_refusal`'s lifetime: it is set by a slab refusal, and cleared by any other refusal and by any admitted request, as `last_refusal` is. The export's doc says so, and a row drives a slab refusal then a plane refusal and reads none.
- **S2, one source for `held`.** The admission and the read both take `held` as the sum of `cell_held_bytes` over every cell, computed from the cells. The `slab_held_bytes` field goes, the rows stop re-summing it by hand, and slice 4's glue no longer has a held sum to set. The pass 2 S1 amendment to slice 4 is narrowed accordingly.
- **S3.** `SlabAdmission.max_thickness_mm`, its `allow(dead_code)`, and the sites that only feed it go, with the read's identity fold replaced by its direct call. The `admit_of` rows pin the admission's decision and its sample count. Every maximum row reads through `slab_facts` or the refusal export.
- **Nitpicks.** When a refusal carries no maximum, the page reply's top-level `maxThicknessMm` is absent, never the held frame's value. The self-comparing input-tuple assertion goes with S3.

## Lead rulings after slice 4 review pass 1, 2026-12-01

- **The surface decisions become host-testable.** Which row holds the surface, whether a request moves it, when it moves back, which row a resize or a window change targets, and how `surface_on_slab` changes across rebind and recovery are one host-compiled state machine. The wasm32 glue in canvas.rs only applies its answers. Rows drive each transition below. Slice 5's `slab.mjs` still drives the browser path end to end, and its brief names each behaviour the review's S2 lists.
- **D1, a wrong pixel.** A window change reaches every row the cell owns. The plane row's chain is marked stale when the window changes while the slab row holds the surface, so the next plane draw applies it. A GPU row: slab, window change, thickness 0, and the plane's pixels read under the new window, red with the stale mark removed.
- **D2.** Rebinding the surface after a device loss leaves `surface_on_slab` false, so the re-show's move, resize and later plane draws act on the row that holds the surface. A row drives a loss on a slab cell through re-show, resize and a plane draw.
- **D3.** A refused request moves the surface back only when that request moved it. A refused request on a cell already showing a slab leaves the slab showing, and the worker, the controls and the canvas agree. A row covers it.
- **D4.** The amendment 2 rows open a device and drive the real plane draw and commit, under `gate gpu`, rather than building the state by hand. Each goes red when the real plane commit clears `slab_stamp`, and the `is_cpu` gate and the clone term are pinned the same way.
- **D5.** Replacing a cell's series clears its `slab`, its `slab_stamp` and the graph's held slab for that cell. A row replaces the series and sends the old blend, which is refused or recomputed, never retagged.
- **S1.** The refused re-show row drives the recovery driver's own fallback. **S3.** The facts index reads the graph's held stamp, with a row red when it reads the request. **S4.** A blend change lands a presented event, with a row. **S5.** An admitted re-show whose draw fails falls back to the plane with the failure named, with a row. **S6.** If F-203 re-attaches a row, the slab row id is kept or its graph slot released, with a row. If nothing re-attaches, the slice says so with the call sites.
- **Nitpicks.** The four row docs describe the current read. `placeholder_source` reuses canvas.rs's source half. The recovery ceiling reads `recovered.caps`. The plan sentence before the corrected one prices `held` at each held cell's stamp and retained image.

## Lead rulings after slice 4 review pass 2, 2026-12-01

- **D1.** The main wasm build compiles: `placeholder_views` returns its source view rather than calling a method `TextureView` does not have. Every slice 4 fix round runs `bin/ocelli.sh wasm` and the scripts unit suite, so a stale `pkg/` cannot stand in for a build.
- **D2, a wrong picture.** A request's camera reaches the graph only when its draw is admitted. On a refusal the held binding keeps its own camera, so a refused mode change leaves the canvas showing the held slab at the held geometry. A GPU row on the adapter: axial held, a coronal request refused, and the next tick's pixels equal the held ones, red with the camera applied before the admission.
- **S1, the rows call the code that ships.** The draw order the glue runs is one host-compiled function the wasm32 glue calls and the GPU rows call. The rows stop replaying it. A row goes red with `plane_draw`'s `needs_chain` read forced false, and the graph halves of the S1 and S4 rows go through the same function.
- **S2.** `surface_on_slab` is cleared at the bind, so a rebind step failing after it leaves the flag false. A row covers the failing later step.
- **S3.** The S5 driver arm asks `refusal_restores` and keeps the plan `MoveToSlab` gave. A refused move back still pushes the refusal and still draws the plane fallback, with a row.
- **S4.** The sagittal row is replaced by one that goes red when the real plane commit clears the stamp. A GPU row pins the `is_cpu` gate: on a GPU cell the GPU branch is taken, red with the gate forced true.
- **Nitpicks.** The D1 row's doc sits on the D1 row. It cites PS3.3 C.11.2.1.3.2 for LINEAR_EXACT. The two assertion messages keep their continuations. The `(from, to)` choice and the re-attach flag move into the state machine. Repeated `holds()` assertions are folded.

## Lead rulings after slice 4 review pass 3, 2026-12-02

- **D1, in scope.** The plane path follows the rule pass 2 set for the slab path: a request's camera reaches the graph only when its draw is admitted. `draw_plane_order` and the recovery's re-show run `show_ortho` before `set_view`, so a refused plane leaves the held plane at the held geometry. The order dates from F-203, which is integrated on the sprint branch, so this fix also closes it there when F-253 lands, and the F-203 completion entry names it. A GPU row in the probe's shape, a held plane then a refused plane of other geometry with the next tick's pixels equal to the held ones, red with `set_view` first.
- **S1.** The recovery's re-show calls `draw_plane_order` and holds no copy of the order. The refused re-show row calls the shipping function, not the graph directly.
- **S2, lift the applying code.** Where canvas.rs and the recovery driver apply the state machine's answers, the step that applies them is a host-compiled function, so a row goes red when the flag reset moves after the rebind loop or the driver's move back becomes fatal. The wasm32 code calls it. The S2 row's doc states what it pins.
- **Nitpicks.** `glue::show_slab`'s doc gives the current order. The D2 row cites LINEAR's threshold, c - 0.5 - (w - 1)/2, for the neutral window. The `gate gpu` comment counts the rows it runs. `volume_move_surface` matches `Move { to }` and has no `unreachable!`.

## Lead rulings after slice 4 review pass 4, 2026-12-02

- **S1, lift the loop, not the answer.** The rebind loop runs as a host-compiled function over a step closure, with the flag reset placed by that function, and canvas.rs calls it with its wasm32 steps. The recovery driver's failure arm, the move back, the refusal push and the plane fallback, is one host-compiled function the glue calls. Rows go red when the reset moves after the loop and when the arm returns early on a failed move back. Browser coverage is not accepted in their place, because `slab.mjs` cannot reliably drive a device loss. The two doc sentences state what their rows pin. The F-203 completion entry's note of D1 is the coordinator's, at completion.

## Lead rulings after the sprint merge review, 2026-12-02

- **D1, the cursor on a slab cell.** F-252's linked cursor works on a slab cell, as cornerstone3D 5.8.2's crosshairs do on a slab viewport: the cursor's source point and its target answers use the geometry of the plane the slab is centred on, the slab's still frame, never a plane the cell drew earlier. A slab draw at a new index or mode moves the geometry the cursor reads in step, and a refused slab leaves it on the held state. No new refusal code. Host rows: a plane, then a slab at another index, then a cursor exchange answering at the slab's centre plane, red with the cursor reading the earlier plane. Another row has a refused slab leaving the cursor on the held geometry.
- **S1.** The Rust uniqueness row enumerates the variants through a `match` with no wildcard arm, so a new variant missing from the row is a compile error.
- **Nitpicks.** The vitest comment wraps as its neighbours do, and the vitest header lists the cursor's code 59 beside the slab codes.

## Lead rulings after slice 5 review pass 1, 2026-12-02

- **D1, the whole drawn state is restored.** On any refusal the page restores the cell's controls and its own state from the reply's drawn record: the still index, the thickness and the blend, with thickness 0 when the cell holds no slab. The plan's "restores the drawn still index" is widened to the whole drawn state, because the worker, the controls and the canvas must agree (slice 4 pass 1's D3). Browser rows: a 60 mm refusal over a held 10 mm slab, then a scroll that draws, a refused MIP leaving the select on the held blend, and a tier C scroll at a slab thickness leaving the page's index on the drawn plane. Each red with only the index restored.
- **D2 and S1, every wait waits on something observable.** No fixed sleep in slab.mjs. A wait matches a reply by request id, a presented event with the expected thickness, or polls a canvas byte until the hand value. The three rows the review names each go red under its mutation (M5, M6, M8), and every fingerprint comparison follows a wait that proves a redraw happened or proves none could.
- **D3.** slab.mjs gains rows for AC20, AC21's oblique byte 0 and AC24, each able to fail.
- **Smells.** S2: window rows assert a byte that differs from the clear colour. S3: AC9 on the anisotropic sagittal. S4: the cursor row's slab sits at an index other than the entry plane's. S5: slab row reuse is counted on the worker side. S6: the trap row uses a non-default blend. S7: names, never the bare code. S8: the tier C row drives every blend.
- **Nitpicks.** N1: slab.mjs imports `GPU_ARGS` and the adapter counter from one shared place. N2: the trap reset clears the drawn-slab state. N3: the maximum re-read runs when a cell's held slab changes, not on every presented frame, so a window drag sends no extra requests, with a row counting requests over a drag.

## Lead rulings after slice 6 review pass 1, 2026-12-02

- **D1.** The composite difference is a named divergence, the pinned 5.8.2 mapping COMPOSITE to MEAN cited, never "measured", because no slab comparison exists in the oracle. D14 is cited only for a measured claim.
- **S1.** `commitSlabThickness` stops early on a stale-reply discard as `waitForFirstFacts` and `takeStep` do, naming it, and unit rows go red with its `ok` check removed and with it waiting on a plane post. The catalogue limit and the runbook say what each wait's rows prove.
- **S2.** The Slab section's status matches MPR's: partial, because both draw only over a local series until the DICOMweb route lands, and the sentence says so.
- **S3.** A row pins the per-sample tier in `runSlabStep`, red when samples from mixed tiers pool into one figure, and a row goes red when the slab run audits or steps plane posts. `runPlaneStep` gains the same tier row.
- **Nitpicks.** "Above 0" for the texture-limit refusal. The page keeps the latest reply's maximum and the worker computes it on each read, and the refusal's maximum and drawn record are named as present when the frame resolved and a slab is held. The unused `Volume` import goes. The five-sample row's comment says what it pins.
- **The bench precondition, carried by this slice.** The 180 s self-test timeout was an unbuilt `@ocelli/core` in a fresh worktree, not a regression: the volume worker's imports fail and nothing names it. `ensureVolumeGlueBuilt` also checks the five `packages/core/dist` modules the worker imports and fails by name with the build command. `waitForFirstFacts` and `commitSlabThickness` end early, naming the fault, when the cell shows a worker trap. F-203's and F-252's runners share both and their rows stay green.
- **The slab self-test on tier C.** A headless run resolves tier C, which refuses every slab. The self-test reports a named outcome, that the subject does not apply on tier C, when the tier reads C and the commit is refused `tier-c-unavailable`, and records nothing. A unit row pins that outcome.

## Lead rulings after slice 6 review pass 2, 2026-12-02

- **S1.** The per-sample tier list is built by a pure helper, and a row feeds it two pages of different tiers and reads two tiers back, red when every sample takes the first page's tier. It covers `runSlabStep` and `runPlaneStep`.
- **S2.** A row pins the slab self test's rethrow: a commit failure that is not the tier C refusal makes the self test fail, red when the rethrow becomes a return.
- **S3.** Two stubs on `stubFactsPage` drive `waitForFirstFacts`'s refusal and stale branches, each red with its branch removed, and the catalogue limit and the runbook say what each row reaches.
- **Nitpicks.** The `waitForFirstFacts` comment names the `.fault` nodes it reads. The runner's header says what the self test proves on a tier C host. A row checks the hook's recorded refusal name.

## Lead rulings after slice 5 review pass 2, 2026-12-02

- **D1.** A tier C browser row scrolls at a slab thickness from the still index to another, and the page's index stays on the drawn plane, red with the stamp-index restore removed.
- **D2.** "When a cell's held slab changes" means any change to what that slab charges: its thickness, its mode, its angle or its series. The other cells' maxima are re-read on each. A row drives an axial to sagittal switch at an equal thickness and reads the neighbour's request, red with the gate keyed on thickness alone.
- **D3.** README, use.html and more.html say that a refusal restores the whole drawn state, thickness, blend and index, and that on tier C the Thickness control returns to 0.
- **S1.** The reuse row clears its log each cycle and asserts the slab requests it counts.
- **Nitpicks.** The stack-return assertions describe an ok reply. `gpu_env.mjs` keeps the comment explaining the `installed` and `absent` markers.

## Lead rulings after slice 5 review pass 3, 2026-12-02

- **S1, plane refusals restore too.** The page, the controls and the canvas agree after any refusal, a plane's as well as a slab's. `volumePlaneReply`'s refusal branch restores the cell's drawn index, mode and angles from the shown stamp, through the same restore the slab path uses, so the documents' sentence about a refused plane is true. This corrects a mismatch F-203's plane path carried, and F-253 lands the fix because its documents state the rule. A browser row: the worker refuses a plane at index 7 after a scroll from 6, and the page's index returns to 6, red with the restore removed.
- **N1.** The unit row also moves the vertical angle, red with `event.vertical` dropped from the stamp.

## Lead rulings after slice 5 review pass 4, 2026-12-02

Pass 1 to pass 4 each found a refusal path that restored only part of the cell, so the rule is stated once as a property.

- **D1 to D3, one drawn snapshot.** Each MPR cell keeps one snapshot of what its canvas shows: mode, still index, horizontal and vertical angles, thickness, blend, and whether a slab is held. It is written only when a reply is presented (a plane or slab drawn), never when a request is sent, and a mode change does not clear it. Every refusal, of a plane or a slab, from any control (scroll, thickness, blend, mode, angle), restores the cell's state and every control from that snapshot, never from the refused request or a refusal record. The existing slab and plane restores become this one restore.
- **The property is the test.** A browser row drives a refusal from each control in turn, the review's three cases among them (a plane refused over a held slab, a refused oblique angle change, a refused plane after a mode switch), and after each asserts that every control value and the cell's state equal the snapshot of what the canvas shows. Each case goes red under its own mutation. A unit row in page-volume.test.ts pins the snapshot's write points.
- **N1.** The new row's final canvas comparison polls, as `pollFingerprint` does.

## Lead rulings after slice 5 review pass 5, 2026-12-02

The snapshot property holds, and pass 5 drove eight per-field mutations red. These close the three sequences it did not yet cover.

- **D1, a superseded refusal never restores.** Each cell carries a send sequence recorded in the drawn record. A refusal restores only when it answers the cell's newest request, so a refused older request cannot undo a newer one still in flight.
- **D2.** The drawn record keeps the stack image. In acquired mode the restore puts `viewIndex` back to it, for a refused scroll and for a refused switch away from acquired.
- **D3.** A mode switch records the drawn plane's planar turn before resetting it. A refused switch restores that turn, and a second switch before the reply does not overwrite it.
- **S1.** The max-quiet row waits for the re-read after the presented 10, never the cell's entry plane request.

Implemented by a Claude implementer under the hybrid rule, reviewed by a separate agent.

## Lead rulings after slice 5 review pass 6, 2026-12-02

- **D1, the turn belongs to the snapshot.** The drawn snapshot records the planar turn the shown picture is displayed at. An accepted reply writes it with the reader's turn at that moment (0 after a mode switch). The reader's own rotation of the shown picture (the rotate button, the wheel and drag rotate, a reset) updates it while the cell is on the snapshot's mode. A mode switch's reset to 0 does not, because the picture has not changed. Every refusal of the cell's newest request restores the turn from the snapshot, whatever the modes. `mprDrawnRotation` goes. Rows: switching away and back in one frame with the newest axial refused restores the axial turn. An accepted switch then a refused switch shows the accepted plane at its own turn, not the earlier plane's. The earlier cases stay green. The README and more.html turn sentence states the rule.
- **Correction, the same day.** The pass 6 ruling's "while the cell is on the snapshot's mode" condition is withdrawn. Until an accepted reply replaces the snapshot, the canvas shows the snapshot's picture, so every reader turn is a turn of that displayed picture and updates the snapshot's turn, a turn made while a switch is pending included. A mode switch's own reset to 0 still never does.

## WebGL2 volume presentation follow-up, 2026-12-04

The browser's WebGL2 adapter requires a surface attached to the same GL
context used during adapter resolution. The volume worker keeps that
private OffscreenCanvas for the life of the adapter. The transferred cell
canvases receive a 2D context owned by the same worker. A plane and its
slab share one cell's presentation texture and rectangle.

The graph draws each dirty row at the cell's own pixel origin. It composes
the drawn cell textures into disjoint integer rectangles on the private
surface, then submits one command buffer. The worker copies the drawn
rectangles into the cell canvases in the same task after presentation.
A cell without a new draw keeps its own last displayed picture. The
private surface uses RGBA8 unorm because the slab shader has already
produced display values. The browser's sRGB surface option otherwise
changed the expected composite byte 51 to 124 before the 2D copy.

The worker packs cells into horizontal shelves at attach or resize, starting
with the tallest cells. It checks the packed surface against the device's
actual 2D texture limit before moving the accepted layout or cell extent.
A resize the surface cannot fit uses the existing oversize-surface refusal.
Slab sampling and its texture limits continue to use their existing
admission path.

The explicit `slab.mjs --tier-b` run checks actual Tier B binds with WebGPU
absent from the worker, two independent cells, the four hand-computed blend
bytes, surface handover, a held-slab resize and window changes on the restored
plane. On the Apple M4 Max ANGLE renderer the fixture passed. A crop that
always read the first rectangle turned the second cell's byte assertion red.
The overlap and size-refusal unit tests were also challenged by mutation.

## Integrated acceptance evidence, 2026-12-04

Release tree `bb7ad286` passed the floor, corpus, GPU and viewer-browser
gates. The explicit Tier B slab run passed on the Apple M4 Max ANGLE
WebGL2 adapter. The normal browser suites include the Tier C refusal
and retained plane.

The release render and volume Wasm measured 2,237,656 and 4,428,433 bytes
against ceilings of 2,317,649 and 4,583,005 bytes. The matching pre-follow-up
build measured 2,229,286 and 4,408,713 bytes. The registered measurements
and reserved worker Wasm memory observation are in `docs/lld/benchmarks.md`.
