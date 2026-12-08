# F-296, Volume ray shading gradient across brick seams

**Status**: approved
**Epic ref**: E38.79
**Sprint**: S51
**Estimate**: 2w

## Normative source, transcribed

### `docs/hld/26-differentiating-capabilities.md`, section 30

|  |
|----|
| **Bricks** are 128³, or 64³ for sixteen-bit data, addressed through a 3D indirection texture. The cache is ocelli-cache with a brick key — no second cache. |

### `docs/hld/11-decision-log.md`, D11

| # | Decision | Rejected | Why |
|---|----------|----------|-----|
| D11 | Chunked residency is the default path | Brick only above a size threshold | Bounded GPU memory becomes a claim, not a fallback |

Bricking is the default path, so a brick boundary is an artefact of storage and must not be visible in a rendered voxel.

### The current shader, `crates/ocelli-render/shaders/raycast.wgsl`

The file header says: "The normal is the central difference of stored samples. A missing neighbour contributes 0." `neighbour_stored` returns 0 for a neighbour outside the volume and for a neighbour outside the centre sample's own brick. `stored_difference` is `(plus - minus) / (2.0 * spacing)`. `shade_of` is `ambient + diffuse * max(0, dot(n, light))`, and ambient when the gradient length is 0.

### The reference, cornerstone3D 5.8.2 through vtk.js 36.4.1

Read from `tools/oracle/node_modules`. `vtkVolumeFS.glsl.js` `computeNormalForDensity` samples `getTextureValue` at `posIS` plus and minus `volume.inverseDimensions[axis]` on each axis, from one 3D texture. `Rendering/OpenGL/Texture.js` defaults `wrapS`, `wrapT` and `wrapR` to `Wrap.CLAMP_TO_EDGE`. So with no clip plane the reference reads the true neighbour everywhere inside the volume, and a neighbour past a face reads the edge voxel. With any clip plane `VolumeMapper.js` turns on the `#ifdef vtkClippingPlanesOn` branch of `computeNormalForDensity`, which reads 0 for a neighbour the plane clips. Ocelli's gradient ignores clip planes, as it did before this story under F-061 and F-255, so the two shade a clip face differently. This story does not change that. Review pass 1 D3 found the branch, and the difference is raised to the operator. The fixtures use a clip plane only to choose the first opaque voxel, so their expected values follow Ocelli's rule, not the reference's output with a clip plane.

### F-120 decision 3

A brick's selected region is exactly its cells because the shader reads no voxel outside the centre sample's own brick. A shader change that reads a neighbouring brick must widen the region by one cell in the same change, and F-120 AC3's margin row is the test that turns red.

## What the specification does not cover

1. **A neighbour inside the volume reads its own brick.** When the neighbour's brick coordinate differs from the centre's, the shader looks up that brick's slot with `slot_for` and loads the voxel there. The common case, a neighbour in the centre's own brick, keeps the existing single lookup, so the extra slot search runs only on a brick's outer layer of voxels.
2. **A neighbour past a volume face reads the clamped index**, `clamp(neighbour, 0, dims - 1)`, matching vtk.js `CLAMP_TO_EDGE`. For a face voxel that is the centre voxel itself.
3. **A neighbour whose brick is not bound reads the centre sample.** With diffuse above 0 this happens only while the progressive prefix is incomplete, which the page already reports as `Volume bricks n of m`, and once binding is complete decision 4 guarantees the neighbour is bound. At diffuse 0 the cell footprint leaves margin bricks unbound on a complete binding, and the neighbour cannot change the shade. Reading 0 instead is the defect this story removes.
4. **F-120's brick region widens by one cell when the gradient is read**, to `[o - 1.5, o + e + 0.5]` at its level, so every neighbour of a voxel a lit ray reaches is in a selected brick. `Volume::select_bricks` takes a `Footprint`: `Cells` for diffuse 0, where `shade_of` multiplies the facing term by 0 so a neighbour the shader loads cannot change a pixel, and `Gradient` for diffuse above 0. An unlit view therefore keeps F-120's capacity. Turning diffuse on or off rebinds the held camera to the new footprint before the change presents. Review pass 2 D1 found that an unconditional margin refused unlit views F-120 drew.
5. **The fixed-axis walk shares `neighbour_stored`**, so it gets the same rule.

## Problem and reproducer

Trigger: any volume wider than one brick on an axis, drawn with diffuse shading above 0. Expected: a linear ramp shades every voxel identically. Current: the voxels on each side of every brick boundary, and on every volume face, get a gradient computed against a neighbour of 0, so a grid of bright or dark seams follows the brick edges.

## Scope, API and compatibility

In scope: `raycast.wgsl` `neighbour_stored`, the file header comment, F-120's `select.rs` region and its fixtures, the worker's footprint choice and appearance rebind, the page's redraw after diffuse crosses 0, and the docs that describe the shading rule. Public Rust API: `ocelli_volume::Footprint { Cells, Gradient }`, and `Volume::select_bricks` gains a `footprint` argument after `level`. No new uniform. Non-goals: trilinear sampling, gradient-magnitude opacity, a different light model.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `camera_ray` and `fixed_ray` through `voxel_sample` | `neighbour_stored` | Every lit sample | Shade continuous across brick boundaries |
| Worker culled binding, F-120 | `Volume::select_bricks` with `Footprint::Gradient` when the cell's diffuse is above 0, `Footprint::Cells` otherwise | Camera change | A lit view binds one more brick where a reached voxel's neighbour lies. An unlit view binds no margin brick and spends no slot on it |
| Worker appearance change | The held camera rebound to the new footprint before the change presents | Diffuse crossing 0 | The margin bricks are bound, or unbound and settled, with the shade. A footprint that does not fit refuses `ray-capacity` and keeps the held appearance |
| Unlit rays, diffuse 0 | Unchanged arithmetic | `shade_of` returns ambient times one | Byte-identical frames and the F-120 brick count |

## State transitions and invariants

The shader is stateless. The worker's binding follows the cell's footprint, decision 4.

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Held ray, unlit | Appearance change to diffuse above 0 | Held camera rebound with `Gradient` before the change presents, held totals updated, page redraws for fresh facts | A capacity or staging refusal returns before the binding or a uniform changes, and settles any upload. A presentation refusal rebinds `Cells`, restores the uniforms and keeps the unlit appearance |
| Held ray, lit | Appearance change to diffuse 0 | Held camera rebound with `Cells`, unbound margin bricks settled | A capacity or staging refusal changes nothing and settles any upload. A presentation refusal rebinds `Gradient`, restores the uniforms and keeps the lit appearance |
| Any | Camera change | `stage_ray` selects with the cell's current footprint | F-120's refusal rules |

## Ownership, commit and recovery

The appearance rebind uploads margin bricks through `stage_ready_bricks` and settles textures with `settle_ray_bricks` after both outcomes, outside a ray frame. Brick ownership is otherwise F-120 decision 11's.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A U16 volume two bricks deep on z holding `v = a x - b z + c`, ambient 0 and diffuse 1, opacity 1 so the first voxel sets the colour. A one-pixel camera ray looking down z at the seam voxel `z = 63` shades `b / sqrt(a^2 + b^2)` times its colour, the same as an interior voxel | GPU fixture, hand-computed, `ocelli-render` `gpu` gate | Reading 0 across the seam, which tilts the normal towards z and shades near 1 | Implementation, equipped adapter |
| AC2 | The same volume's face voxel `z = 0` shades with the clamped one-sided z difference `-b / 2`, giving `(b / 2) / sqrt(a^2 + b^2 / 4)` | Same fixture | Reading 0 past the face | Implementation |
| AC3 | With diffuse 0 every frame is byte-identical to the frame before this story, and the selection spends no slot on the margin | Existing raycast GPU tests, unchanged, and `an_unlit_footprint_spends_no_slot_on_the_margin` | Touching unlit arithmetic. A margin that costs an unlit view capacity it had before | Implementation |
| AC4 | F-120 selection keeps the brick a quarter voxel beyond the hull and still excludes one a cell and a quarter beyond it | `crates/ocelli-volume/tests/select.rs` AC3 rows, re-derived | Forgetting the margin, so a neighbour reads the centre fallback on a complete binding | Implementation |
| AC5 | An x ramp `[130, 9, 9]` seen by a one-pixel camera panned to x = 63 binds exactly what `select_bricks` keeps. Brick 1 holds only the gradient neighbour of cell 63, and the pixel is the interior `0.35355`, against `0.44721` with the margin removed | `ray_gradient.rs` `culling_binds_the_gradient_neighbour_brick`, hand-computed | A culled neighbour brick | Implementation, equipped adapter |
| AC7 | Turning diffuse on for a held unlit view whose hull edge sits on the cell beside a brick rebinds that brick, so the view draws the same centre row as a fresh camera bound with the gradient footprint | `volume-ray.mjs` `raySeams`, and `diffuse_above_zero_reads_the_gradient` | An appearance change that keeps the cell footprint, so the edge cell's neighbour reads the centre sample | Integrated, equipped Mac, tier A |
| AC6 | The showcase 3D view of a three-brick ramp `2 x - 2 z - 60` with ambient 0 and diffuse 1 steps by the same small rise between every voxel plateau of its centre row, skipping two plateaus at each x face | `volume-ray.mjs` `raySeams` | A seam the native fixture missed in the built module | Integrated, equipped Mac, tier A |

## Approach

Change `neighbour_stored` to take the centre stored value, clamp the index, and look up the neighbour's brick when it differs. Widen `brick_box` by one cell for `Footprint::Gradient` and re-derive F-120's fixtures. Choose the footprint from the cell's diffuse weight in the worker, rebind on an appearance change that crosses 0, and redraw from the page so the facts follow. Add the GPU fixtures in `ray_gradient.rs`. Rejected: one large 3D texture (contradicts D11), sampling with hardware clamp per brick (clamps to the brick, which is the seam).

## Dependencies, write ownership and resources

Depends on F-255 (done) and F-120, which must be committed first because this story edits its selector and fixture. Serial. The GPU is exclusive.

## Verification and evidence reuse

`bin/ocelli.sh test ocelli-volume`, the `ocelli-render` ray_gradient, raycast and ray_selection GPU tests with `--include-ignored --test-threads=1`, `bin/ocelli.sh gate wasm`, and `volume-ray.mjs` on tier A. Mutations: restore the 0 for cross-brick neighbours (AC1 red), drop the clamp (AC2 red), drop the margin (AC4 and AC5 red). Performance: the `volume-ray.mjs --latency` median before and after on the same host, reported, with no worse than the run-to-run spread accepted.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The appearance rebind runs on an appearance change, not per frame. It selects into the worker's F-120 buffers, and `stage_ready_bricks` allocates its key lists as F-120's camera staging does
- unsafe: none
- Tier A (WebGPU): full
- Tier B (WebGL2): full, the same WGSL through the downlevel profile
- Tier C (CPU): n/a, tier C has no volume ray and reports it unavailable

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Seam and face shading from hand-computed normals, and the culled gradient neighbour | `crates/ocelli-render/tests/ray_gradient.rs` |
| fixture | Widened brick region keys | `crates/ocelli-volume/tests/select.rs` |
| golden | Culled equals full with shading | `crates/ocelli-render/tests/ray_selection.rs` |
| browser | No seam in the built viewer | `examples/folder-viewer/tests/browser/volume-ray.mjs` |

No DICOM section specifies shading. The fixture cites PS3.3 C.7.6.2.1.1 for the voxel basis and vtk.js `CLAMP_TO_EDGE` for the face rule.

## Parity surface covered

Appendix B Blend modes, Composite: the shaded composite now matches the reference's gradient rule at brick boundaries and faces.

## Deviations

None.

## LLD impact

`docs/lld/render-graph.md` shading paragraph, `docs/lld/volumes.md` selection section.

## User-facing documentation impact

`more.html` 3D section sentence on shading if it states the neighbour rule. README and `use.html` describe controls only, so no change unless the search in implement-feature section 7 finds a stale sentence.

## Implementation record

- AC1 and AC2: `shading_is_continuous_across_brick_seams_and_clamped_at_faces` covers z 40, 62, 63, 64, 65, 127, 128 and both faces 0 and 129 within 4 `f32` ULP. Semantic RED on the old shader: z 63 gave 0.49999 against 0.35355.
- AC4: `tests/select.rs` re-derived for `[o - 1.5, o + e + 0.5]`. The vertex-enumeration cases were recomputed with the one-cell margin and the guard band: the edge-edge rod is kept at d = 1.2 and separated only by `z x u` at d = 2.0, and the face cases move to 64.5625. Four fixtures were red before the margin landed.
- Review pass 1 D1: the margin had swallowed both guard-band regressions. The native guard row moved to `[128.53125, 150]` and the GPU near-miss camera to azimuth 180, pan 118.141971844 mm, found by emulating the uniform's `f32` rounding. Setting the guard to 0 turns each red.
- Review pass 3: the page redraws the held camera after diffuse crosses 0, so the chip reports the rebound set (D1). The browser case refuses a diffuse-off change at presentation and checks an opacity round trip redraws exactly the lit row, which needs the restore (S1).
- Review pass 2 D1: `Footprint` added. The browser case shows the appearance rebind is needed: with it disabled, the held view's centre row differs from a fresh draw at the same camera.
- AC5 moved from an extra camera in `ray_selection.rs`, which did not discriminate when the margin was removed, to the hand-computed `ray_gradient.rs` case. The `ray_selection.rs` negative control now drops the brick under the centre ray at the volume's depth, because a margin-only brick holds only face voxels the gradient reads.
- AC6: a ramp inside the file window. A first ramp saturated the window above stored 240, which hid both seams, and was replaced. With the old cross-brick rule the centre row read `37, 3, 2, 39` at the seam and the case failed.
- Mutations, each red then restored: margin 0 (AC4, AC5), a cross-brick neighbour read as 0 (AC1, AC5, AC6), no face clamp (AC2).
- Performance: `volume-ray.mjs --latency` on the equipped Mac, tier A, 100 orbit samples each, median 0.80 ms before and 0.80 ms after.
- User-facing documentation: no change. README, Use and More describe the shading controls and do not state the neighbour rule.

## Open questions

None. The operator directed this story on 2026-12-07. The face rule follows the reference renderer.
