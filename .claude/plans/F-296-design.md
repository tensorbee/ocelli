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

Read from `tools/oracle/node_modules`. `vtkVolumeFS.glsl.js` `computeNormalForDensity` samples `getTextureValue` at `posIS` plus and minus `volume.inverseDimensions[axis]` on each axis, from one 3D texture. `Rendering/OpenGL/Texture.js` defaults `wrapS`, `wrapT` and `wrapR` to `Wrap.CLAMP_TO_EDGE`. So the reference reads the true neighbour everywhere inside the volume, and a neighbour past a face reads the edge voxel.

### F-120 decision 3

A brick's selected region is exactly its cells because the shader reads no voxel outside the centre sample's own brick. A shader change that reads a neighbouring brick must widen the region by one cell in the same change, and F-120 AC3's margin row is the test that turns red.

## What the specification does not cover

1. **A neighbour inside the volume reads its own brick.** When the neighbour's brick coordinate differs from the centre's, the shader looks up that brick's slot with `slot_for` and loads the voxel there. The common case, a neighbour in the centre's own brick, keeps the existing single lookup, so the extra slot search runs only on a brick's outer layer of voxels.
2. **A neighbour past a volume face reads the clamped index**, `clamp(neighbour, 0, dims - 1)`, matching vtk.js `CLAMP_TO_EDGE`. For a face voxel that is the centre voxel itself.
3. **A neighbour whose brick is not bound reads the centre sample.** This happens only while the progressive prefix is incomplete, which the page already reports as `Volume bricks n of m`. Once binding is complete, decision 4 guarantees the neighbour is bound. Reading 0 instead is the defect this story removes.
4. **F-120's brick region widens by one cell**, to `[o - 1.5, o + e + 0.5]` at its level, so every neighbour of a voxel a ray reaches is in a selected brick.
5. **The fixed-axis walk shares `neighbour_stored`**, so it gets the same rule.

## Problem and reproducer

Trigger: any volume wider than one brick on an axis, drawn with diffuse shading above 0. Expected: a linear ramp shades every voxel identically. Current: the voxels on each side of every brick boundary, and on every volume face, get a gradient computed against a neighbour of 0, so a grid of bright or dark seams follows the brick edges.

## Scope, API and compatibility

In scope: `raycast.wgsl` `neighbour_stored`, the file header comment, F-120's `select.rs` region and its AC3 fixture, and the docs that describe the shading rule. No Rust API changes. No new uniform. Non-goals: trilinear sampling, gradient-magnitude opacity, a different light model.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `camera_ray` and `fixed_ray` through `voxel_sample` | `neighbour_stored` | Every lit sample | Shade continuous across brick boundaries |
| Worker culled binding, F-120 | `Volume::select_bricks` | Camera change | One more brick ring where a reached voxel's neighbour lies |
| Unlit rays, diffuse 0 | Unchanged arithmetic | `shade_of` returns ambient times one | Byte-identical frames |

## State transitions and invariants

Not applicable. The shader is stateless and the worker's binding states are F-120's.

## Ownership, commit and recovery

Not applicable. No resource is created or released.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A U16 volume two bricks deep on z holding `v = a x - b z + c`, ambient 0 and diffuse 1, opacity 1 so the first voxel sets the colour. A one-pixel camera ray looking down z at the seam voxel `z = 63` shades `b / sqrt(a^2 + b^2)` times its colour, the same as an interior voxel | GPU fixture, hand-computed, `ocelli-render` `gpu` gate | Reading 0 across the seam, which tilts the normal towards z and shades near 1 | Implementation, equipped adapter |
| AC2 | The same volume's face voxel `z = 0` shades with the clamped one-sided z difference `-b / 2`, giving `(b / 2) / sqrt(a^2 + b^2 / 4)` | Same fixture | Reading 0 past the face | Implementation |
| AC3 | With diffuse 0 every frame is byte-identical to the frame before this story | Existing raycast GPU tests, unchanged | Touching unlit arithmetic | Implementation |
| AC4 | F-120 selection keeps the brick a quarter voxel beyond the hull and still excludes one a cell and a quarter beyond it | `crates/ocelli-volume/tests/select.rs` AC3 rows, re-derived | Forgetting the margin, so a neighbour reads the centre fallback on a complete binding | Implementation |
| AC5 | F-120's culled-versus-full identity holds with diffuse shading on and a camera whose hull edge sits one voxel from a brick boundary | `ray_selection.rs` AC10 with that camera added | A culled neighbour brick | Implementation, equipped adapter |
| AC6 | The showcase 3D view with diffuse shading shows no seam on a multi-brick volume | `volume-ray.mjs` diffuse case on the existing multi-brick fixture, pixel rows across the seam compared with their neighbours | A seam the native fixture missed in the built module | Integrated, equipped Mac |

## Approach

Change `neighbour_stored` to take the centre stored value, clamp the index, and look up the neighbour's brick when it differs. Widen `brick_box` by one cell and re-derive F-120's AC3 numbers. Add the GPU fixture beside `ray_selection.rs`. Rejected: one large 3D texture (contradicts D11), sampling with hardware clamp per brick (clamps to the brick, which is the seam).

## Dependencies, write ownership and resources

Depends on F-255 (done) and F-120, which must be committed first because this story edits its selector and fixture. Serial. The GPU is exclusive.

## Verification and evidence reuse

`bin/ocelli.sh test ocelli-volume`, the `ocelli-render` raycast and ray_selection GPU tests with `--include-ignored --test-threads=1`, `bin/ocelli.sh gate wasm`, and `volume-ray.mjs` on tier A. Mutations: restore the 0 for cross-brick neighbours (AC1 red), drop the clamp (AC2 red), drop the margin (AC4 and AC5 red). Performance: the `volume-ray.mjs --latency` median before and after on the same host, reported, with no worse than the run-to-run spread accepted.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, shader only
- unsafe: none
- Tier A (WebGPU): full
- Tier B (WebGL2): full, the same WGSL through the downlevel profile
- Tier C (CPU): n/a, tier C has no volume ray and reports it unavailable

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Seam and face shading from hand-computed normals | `crates/ocelli-render/tests/ray_selection.rs` |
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

## Open questions

None. The operator directed this story on 2026-12-07. The face rule follows the reference renderer.
