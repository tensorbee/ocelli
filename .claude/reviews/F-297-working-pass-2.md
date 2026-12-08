# F-297 review, pass 2

**Reviewed**: staged tree `f162dac312416b685a9fc2acd0a906f03fde8fca` against HEAD `029a2fc4` (F-296). No unstaged paths at start or end. The working copy of `raycast.wgsl` matched `git show :crates/ocelli-render/shaders/raycast.wgsl` after every mutation.
**Author / reviewer**: author is the F-297 implementer, including the pass 1 remediation. Reviewer is an independent Claude subagent that wrote neither F-297 nor pass 1. The reviewer read the vtk.js and cornerstone3D sources itself.
**Result**: 4 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **AC2, two-sided diffuse**. Re-derived: `v(4, z) = 2016 - 4 z`, slope -1 so `m = -v`. `m(4, 0) = -2016`, `m(4, 1) = -2012`, the -z neighbour clamps to the voxel, `gz = (-2012 + 2016) / 2 = +2`. `gx = (m(5, 0) - m(3, 0)) / 2 = (-2020 + 2012) / 2 = -4`. `n . (0, 0, -1) = -2 / sqrt 20 = -0.44721`, `|.| * 0.5 = 0.22361`. The face voxel is the first the ray meets, LINEAR_EXACT width 256 centred on -2016 gives display 127.5, index 128, opaque under `first_opaque`. Voxels behind are brighter and clear. Matches the test. One-sided gives 0 and was observed red (Evidence). The F-296 shader also gives `0.22361` on this fixture, because the stored-domain normal is reversed and one-sided lighting then lights it, so AC2 passes on HEAD (D1).
- **AC1 under two-sided**. `n . light = +574 / sqrt(16 + 574^2)`, positive, so `abs` does not change it: `0.49998786` f64, `0.49998787` f32. Ignoring the clip gives `0.35355`. Reading stored 0 (modality -3000) gives `gz = +926`, and under two-sided lighting that is no longer pixel 0 but `0.49999533` f64, `0.49999532` f32, 250 f32 units from the expected value. Observed `0.49999535`, red at the 4 ULP tolerance (Evidence). Still discriminating, but the written figures are wrong (D2).
- **F-256 camera light**. Under two-sided diffuse the sign of the light is invisible, which is correct against the reference. But azimuth 0 and 180 put the light on the same axis, so the renamed test no longer proves the light follows the camera. A light pinned to `(0, 0, -1)` passes every render GPU suite (D3).
- **Reference rule**. `applySurfaceShadowLighting` (extracted `vtkVolumeFS.glsl` lines 825 to 880) computes `ndotL = dot(normalVC, vertLightDirection)`, negates it when `ndotL < 0.0 && twoSidedLighting == 1`, then adds `ndotL * attenuation * color` only when `ndotL > 0.0`. The return is `tColor * (diffuse * volume.diffuse + volume.ambient * laoFactor) + specular * volume.specular`. For a directional headlight attenuation is 1, and LAO is off by default, so with no specular the reference is `colour * (ambient + diffuse * |n . L|)`, which is Ocelli's new `shade_of`. Reached through `getColorForDependentComponents` (line 1217) and `applyAllLightning` (line 903) under `EnableSurfaceLighting`, as pass 1 traced.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now | `f162dac3...` |
| `grep -rln woSidedLighting tools/oracle/node_modules/@cornerstonejs` | `@cornerstonejs/core` 5.8.2 and siblings | now | exit 1, no match, so cornerstone never sets it |
| `grep twoSidedLighting` in vtk.js 36.4.1 | `Renderer.js:392` default `true`, `OpenGL/VolumeMapper.js:349` sets the uniform, `vtkVolumeFS.glsl.js` declares and reads it | now | as cited |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | staged tree, real adapter (no tier C message) | now | exit 0, 4 passed |
| `bin/ocelli.sh test ocelli-render --test raycast -- --include-ignored --test-threads=1` | staged tree | now | exit 0, 42 passed |
| M1, `shade_of` `abs(dot(n, light))` to `max(dot(n, light), 0.0)`, both suites | shader mutated, restored from backup, `git diff --exit-code` 0 | now | ray_gradient exit 101, AC2 got 0. raycast exit 101, `a_volume_mip_is_not_the_composite_ray`, `light_against_the_gradient_lights_two_sided` and `volume_camera_lights_diffuse_two_sided_at_fixed_alpha` failed |
| M2, clipped neighbour returns `modality_stage_one(0.0)` (stored 0), ray_gradient | mutated, restored, diff empty | now | exit 101, AC1 got `0.49999535`, expected `0.49998787` |
| M3, whole HEAD shader (`git show HEAD:...`), ray_gradient | swapped, restored, diff empty | now | exit 101. AC1 failed with `0.35355338`. **AC2 passed** |
| M4, `ray_camera.rs:216` light pinned to `[0.0, 0.0, -1.0]`, raycast, ray_gradient, ray_selection | mutated, restored, diff empty | now | all three exit 0 (42, 4, 2 passed) |
| `bin/ocelli.sh gate prose` | working copy equal to index | now | exit 0, ALL GREEN |
| `volume-ray.mjs` browser case | built viewer | prior receipt only | not run by this pass, by instruction |

## Defects

### D1, the Implementation record claims a semantic RED for AC2 that does not happen

**Where**: `.claude/plans/F-297-design.md:129`
**What**: "Semantic RED on the F-296 shader: the clip face read `0.35355`, and the face-away voxel read 0." On the F-296 shader AC2 passes. The stored-domain gradient is `(+4, 0, -2)`, `n . (0, 0, -1) = +2 / sqrt 20`, which the one-sided rule lights to `0.22361`, exactly AC2's expectation.
**Why it is wrong**: microscope section 3, a checkable claim the tree contradicts. It also overstates what AC2 proves: AC2 rejects one-sided lighting in the modality domain, not the F-296 shader.
**Evidence**: M3 above, AC2 `ok` against the HEAD shader. Pass 1 recorded the same value, `0.2236068`, for the stored-domain mutation.
**Scope and regression**: prose only. The test is still a valid regression for one-sided diffuse (M1). Restate the record as "AC1 read `0.35355` on the F-296 shader. AC2 passes there, since the reversed stored normal is lit by the one-sided rule, and goes red only under one-sided diffuse", or delete the AC2 half.

### D2, the AC1 stored-0 alternative is mis-stated in two places

**Where**: `.claude/plans/F-297-design.md:73` (AC1 row, wrong-implementation column) and `crates/ocelli-render/tests/ray_gradient.rs:575`
**What**: the plan says reading stored 0 gives "pixel 0". Under the two-sided rule this pass introduced it gives `0.49999533`. The test comment gives that value but says it is "about 125 f32 units away". It is 250 units between the f32 values `0.49998787` and `0.49999532`, and 251 to the observed `0.49999535`.
**Why it is wrong**: microscope section 3. The plan row was true under one-sided lighting and went stale in the remediation. The ULP figure matters because the tolerance is 4 ULP and the reader uses the gap to judge how robust the rejection is.
**Evidence**: Python f32 computation, and M2's observed `0.49999535`.
**Scope and regression**: prose only, the test still rejects the mutation. Write `pixel 0.49999533, 250 f32 units away` in both places.

### D3, no test now checks that the camera light follows the camera

**Where**: `crates/ocelli-render/tests/raycast.rs:816`, `volume_camera_lights_diffuse_two_sided_at_fixed_alpha`
**What**: the F-256 test was the GPU proof of its AC2's "camera light facing the wrong direction" (`.claude/plans/F-256-design.md:252`). It now expects 0.5 at azimuth 0 and 180. Both put the light on the z axis, so under `|n . L|` a light that ignores the camera gives the same pixels. Light sign is legitimately invisible now, but light axis is not, and nothing tests it.
**Why it is wrong**: microscope section 2, a test that passes with the code wrong. Pass 1 recorded that flipping the light in `ray_camera.rs` turned this test red, and that protection is gone.
**Evidence**: M4, light pinned to `(0, 0, -1)` in `VolumeRayCamera::fit`, every case in `raycast`, `ray_gradient` and `ray_selection` passes.
**Scope and regression**: any orbit that is not 0 or 180 degrees about the volume would light from the wrong axis undetected. Smallest regression, unverified by this pass: add an azimuth 90 case to the same loop. The camera then looks along x, the centre's gradient is along z (`-50` per mm, x and y neighbours clamp to give 0), so `n . L = 0`, ambient 0, colour 0 and alpha 0.5, while a pinned light gives 0.5. The implementer should check the 1 by 1 by 3 volume's fitted ray at azimuth 90 still meets the centre voxel before relying on that value.

### D4, a CPU test still asserts the one-sided rule in its comment

**Where**: `crates/ocelli-render/tests/raycast.rs:1485`, `centre_gradient_of_100_200_300_is_one_hundred_per_millimetre`
**What**: "Dot -1 contributes 0. The colour is 0. Alpha is the flat 0.5." followed by `(one_step_colour(0.5) * 0.0)`. Under F-297, dot -1 contributes `|-1| = 1` and the colour is the one-step product, which the renamed `light_against_the_gradient_lights_two_sided` now expects. The doc comment on the neighbouring `unlit_weights_keep_the_flat_product` (line 1452) was updated, this one was not.
**Why it is wrong**: microscope section 3, a false behaviour sentence left stale by the diff. The assertion is `x * 0 == 0` and tests nothing about the shader, so it reads as coverage of a rule the shader no longer has.
**Evidence**: `git grep -n "Dot -1"`, and M1 shows the shader now lights dot -1.
**Scope and regression**: test prose only. Change the comment and the assertion to the two-sided product `one_step_colour(0.5) * 1.0`, or delete those two lines.

## Smells

None.

## Nitpicks

- **N1**, `crates/ocelli-render/tests/ray_gradient.rs:15`: "The central difference over stored samples" is still true for the F-296 fixtures, which use identity rescale, but the shader now differences modality values. "over modality values, equal to stored here" would match the code.
- **N2**, `crates/ocelli-render/tests/ray_selection.rs:422` to `:424`: "Seen from azimuth 180 the light faces the stored values' +z gradient, so diffuse shade depends on the x difference". The x dependence comes from normalisation and now holds at either azimuth. Still true, the "so" no longer carries weight. Outside the diff.
- **N3**, carried from pass 1 N4: no fixture distinguishes testing the clip at the neighbour's unclamped point from the clamped one.

## Verified clean

- **Pass 1 findings**. D1 closed: AC2 now asserts the reference's two-sided `0.22361` and the shader implements `abs`. D2 closed: the "direction of travel" sentence and "filed separately" are gone (`grep` exit 1). D3 closed: the AC2 row now names the face voxel `(4, 4, 0)`, `gz = +2`, `gx = -4`. N1 closed (`0.49998787`), N2 closed ("at least 4"), N3 closed by the non-zero expectation.
- **Reference**. vtk.js 36.4.1 and cornerstone3D 5.8.2 versions confirmed from `package.json`. `twoSidedLighting` defaults true and cornerstone3D never names it. The two-sided flip also feeds vtk's specular term, which Ocelli does not have, and F-297 claims nothing about specular. Light sign is the only other divergence in the formula (Ocelli `-forward`, vtk direction of travel), and `abs` makes it invisible to diffuse. vtk adds only when `ndotL > 0` after the flip, so `ndotL = 0` gives 0, the same as `abs`.
- **Shader**. `shade_of` is the only lighting site, shared by the camera and fixed-axis paths. Zero gradient still returns ambient alone. Unlit (diffuse 0) output is unchanged, the raycast suite's unlit cases pass.
- **Tests fail when the code is wrong**. M1 turns AC2, both renamed tests and the text assertion red. M2 turns AC1 red.
- **Prose**. Shader header, `neighbour_modality` and `shade_of` comments, the LLD paragraph at `docs/lld/render-graph.md:343` to `:356`, plan items 1 and 5, Scope, Approach, Verification and Testing rows describe the code as staged. Plan item 1's "two-sided lighting makes [the reversed stored normal] invisible to the diffuse term" holds, since `m = s v + b` scales the gradient by `s`. README, `use.html` and `more.html` mention ambient and diffuse shading but state no lighting rule, so none is stale. `bin/ocelli.sh gate prose` exit 0.
- **Boundary and tier**. No binding, uniform or API change. No `unsafe`, no wasm-bindgen. Tier C not applicable, as declared.

## Limitations and handoff

- Browser case `volume-ray.mjs` not run (shared GPU, by instruction). Its clip assertions are `notEqual` and interior equality, so two-sided lighting does not change their logic, read not run.
- Tier B not exercised. No `gate gpu`, clippy or `--latency` run this pass.
- The two-sided rule is established from source, not from a shaded cornerstone frame, which the oracle does not produce.
- D3's azimuth 90 expectation is derived, not executed.
- Next owner: the implementer fixes D1 to D4, then a fresh independent pass reviews the changed material.
