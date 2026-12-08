# F-297, Clip-face shading gradient parity with the reference

**Status**: approved
**Epic ref**: E38.80
**Sprint**: S51
**Estimate**: 2w

## Normative source, transcribed

### CLAUDE.md and the cornerstone floor

cornerstone3D 5.8.2 is the reference oracle, D-11. A feature is at least what the reference does, and a departure needs a measured reason.

### The reference, read from `tools/oracle/node_modules`

vtk.js 36.4.1 under cornerstone3D 5.8.2. `Rendering/OpenGL/glsl/vtkVolumeFS.glsl.js`, `computeNormalForDensity`, quoted as data:

|  |
|----|
| `offsetedPosIS[axis] += volume.inverseDimensions[axis]; scalarInterp[0][axis] = getTextureValue(offsetedPosIS)[opacityComponent];` |
| `#ifdef vtkClippingPlanesOn if (isPointClipped(posIStoVC(offsetedPosIS))) { scalarInterp[0][axis] = 0.0; } #endif` |
| The same for the negative direction into `scalarInterp[1]`. |
| `result.xyz = (scalarInterp[0] - scalarInterp[1]) * volume.inverseSpacing;` then `normalize(vecISToVC(result.xyz))`. |

`Rendering/OpenGL/VolumeMapper.js`: when `numberOfClippingPlanes > 0` the fragment source gains `#define vtkClippingPlanesOn`.

`Rendering/OpenGL/Texture.js`, `updateVolumeInfoForGL`: `volumeInfo.offset[c] = 0` always, and `scale` is 1, 32767, 65535 or 255 by data type. So a texture value of 0 is the data value 0.

cornerstone3D volume scalars hold modality values, for CT Hounsfield units. So the reference computes the shading gradient in the modality domain and reads a clipped neighbour as modality 0.

### Ocelli today, `crates/ocelli-render/shaders/raycast.wgsl` after F-296

`neighbour_stored` returns the stored sample of a neighbour, clamped at faces, from its own brick, or the centre sample when that brick is unbound. `stored_difference` is `(plus - minus) / (2 * spacing)` over stored samples. Clip planes are tested only on the centre sample (`sample_kept(patient_point(voxel))`). `modality_stage_one` in `voi.wgsl` maps a stored sample to its modality value through the folded table `ocelli-pixel` builds, so the arithmetic stays in one place, HLD section 18.

## What the specification does not cover

1. **The gradient is taken over modality values.** Each neighbour goes through `modality_stage_one`. This matches the reference's domain. For a positive rescale slope the normal is unchanged. For a negative slope the stored-domain normal points the opposite way from the reference's, which this story also fixes.
2. **A neighbour whose patient point a clip plane removes reads modality 0**, the reference's `0.0`. The test is the existing `sample_kept` at the neighbour's own patient point, `dot(point - origin, normal) >= 0` keeps. The reference's `isPointClipped` keeps the same side under F-256's convention.
3. **F-296's rules stay**: a face clamps, a neighbour in another bound brick is read there, and an unbound brick falls back to the centre sample, now the centre's modality value.
4. **No selection change.** A clipped neighbour reads a constant, so no brick needs to be bound for it.

## Problem and reproducer

A CT volume clipped by a plane, drawn with diffuse shading above 0. The reference shades the clip face as a surface against HU 0. Ocelli shades it with the true neighbour across the plane, so the cut face is lit differently from the reference. With a negative rescale slope every lit voxel is lit as if its normal were reversed.

## Scope, API and compatibility

Shader only: `neighbour_stored` returns a modality value, `stored_difference` becomes `modality_difference`, `voxel_sample` passes the centre's modality value. No Rust API, uniform or binding changes. Unlit rays are unchanged because `shade_of` ignores the gradient at diffuse 0.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `camera_ray` and `fixed_ray` through `voxel_sample` | `neighbour_stored`, `modality_stage_one`, `sample_kept` | Every sample with diffuse above 0 | Clip faces shaded against modality 0, normals in the modality domain |
| Unlit rays | Unchanged | Diffuse 0 | Byte-identical frames |
| F-120 and F-296 selection | Unchanged | Footprint by diffuse | Same bricks |

## State transitions and invariants

Not applicable. The shader is stateless.

## Ownership, commit and recovery

Not applicable. No resource changes.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `[9, 9, 130]` U16 ramp `v = 4 x - 4 z + 2000`, rescale slope 1 intercept -3000 so `m = v - 3000`. Clip keeps z >= 40. Camera at zero angles, light `(0, 0, -1)`, voxel `(4, 4, 40)` the first kept, window centred on `m(4, 40) = -1144`. The -z neighbour is clipped and reads 0: `gz = (m(4, 41) - 0) / 2 = -574`, `gx = 4`, `n . light = 574 / sqrt(16 + 574^2) = 0.9999757`, pixel `0.49998788` | `ray_gradient.rs` GPU fixture, hand-computed | Ignoring the clip, `0.35355`. Reading stored 0, `gz = 926`, pixel 0 | Implementation, equipped adapter |
| AC2 | Slope -1, intercept 0, no clip, interior voxel. Modality `gz = +4` faces away from the light, pixel 0, as the reference's HU gradient does | Same file | The stored-domain gradient, `0.35355` | Implementation, equipped adapter |
| AC3 | F-296's seam and face cases and the culled neighbour case still hold with identity rescale | Existing `ray_gradient.rs` cases | A modality change that breaks the seam rule | Implementation |
| AC4 | With diffuse 0 every frame is unchanged | Existing raycast GPU tests | Touching unlit arithmetic | Implementation |
| AC5 | The showcase 3D view with a clip plane and diffuse shading darkens or lightens the cut face as the reference rule gives, observed on the seam ramp | `volume-ray.mjs` clip case comparing the cut-face row with the hand rule | A clip rule the native fixture missed in the built module | Integrated, equipped Mac, tier A |

## Approach

Edit `neighbour_stored` to test `sample_kept(patient_point(neighbour))` and return 0 when clipped, else `modality_stage_one` of the sample. Rename `stored_difference` to `modality_difference`. Fixtures first in `ray_gradient.rs`.

## Dependencies, write ownership and resources

Depends on F-296, committed first, and F-256 (clip planes, done). Serial. GPU exclusive.

## Verification and evidence reuse

`bin/ocelli.sh gate gpu`, `ocelli-render` `ray_gradient` and raycast tests, the wasm gate, `volume-ray.mjs` on tier A, and `--latency` before and after on the same host. Mutations: ignore the clip on neighbours (AC1 red), read stored 0 (AC1 red), stored-domain difference (AC2 red).

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, shader only
- unsafe: none
- Tier A (WebGPU): full
- Tier B (WebGL2): full, the same WGSL through naga. The browser case is blocked by the pre-existing `appearancePeerRollback` failure
- Tier C (CPU): n/a, no volume ray

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Clip-face and negative-slope normals, hand-computed | `crates/ocelli-render/tests/ray_gradient.rs` |
| browser | Cut-face shading in the built viewer | `examples/folder-viewer/tests/browser/volume-ray.mjs` |

The fixture cites PS3.3 C.11.1 for the rescale and C.7.6.2.1.1 for the voxel basis, and the vtk.js source above for the clip rule.

## Parity surface covered

Appendix B Blend modes, Composite, with clipping: the cut face is shaded by the reference's rule.

## Deviations

None.

## LLD impact

`docs/lld/render-graph.md` shading paragraph.

## User-facing documentation impact

The Use book's 3D appearance paragraph if it describes how clipped faces shade. Otherwise no change, to be confirmed by the search in implement-feature section 7.

## Open questions

None. The operator directed this story on 2026-12-08: match the reference.
