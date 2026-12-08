# F-297 review, pass 1

**Reviewed**: staged tree `404665a1486669bda7c8712048f28737058aec26` against HEAD `029a2fc4` (F-296). No unstaged paths at start or end.
**Author / reviewer**: author is the F-297 implementer. Reviewer is an independent Claude subagent that did not write or design F-297. The reviewer read the vtk.js and cornerstone3D sources itself and did not rely on the plan's transcription.
**Result**: 3 defects, 0 smells, 4 nitpicks

## Acceptance challenged

- **AC1**, clip face reads modality 0. Re-derived: `v(4, z) = 2016 - 4 z`, `m = v - 3000`, `m(4, 40) = -1144`, `m(4, 41) = -1148`. The -z neighbour `(4, 4, 39)` is at patient z 39, below the plane, so it reads 0. `gz = -1148 / 2 = -574`, `gx = (m(5, 40) - m(3, 40)) / 2 = 4`, `gy = 0`. `n . (0, 0, -1) = 574 / sqrt(329492) = 0.99997572`, pixel `0.49998786` (f64), `0.49998787` (f32). Ignoring the clip gives `gz = -4`, pixel `0.35355`. Reading stored 0 gives modality -3000, `gz = +926`, facing away, pixel 0. All three match the test and the author's mutation receipts.
- **AC2**, negative slope. Re-derived for the face voxel the test actually uses: `m = -v`, `m(4, 0) = -2016`, `m(4, 1) = -2012`, the -z neighbour clamps to itself, `gz = +2`, `gx = -4`, `n . (0, 0, -1) = -2 / sqrt 20`, pixel exactly 0 under Ocelli's one-sided `max(0, .)`. The stored-domain alternative gives `0.22361`. The arithmetic is right. The claim that 0 is the reference's value is not, see D1.
- **Threshold table**. LINEAR_EXACT width 256 centred on the tested voxel gives display `127.5`. `table_index` adds 0.5 and floors, index 128, opaque (entries 0 to 128). The voxel one step nearer the camera is 4 stored units brighter, display `(4 / 256 + 0.5) * 255 = 131.484`, index 131, clear. Nearer voxels are 8, 12 and more units brighter and also clear. Voxels behind are darker and opaque but occluded by the alpha 1 tested voxel. Checked for z 0, 40, 62 to 65, 127, 128 and 129 on the z ramp, and for `(63, 4, 4)` on the x ramp, whose camera also looks down +z with `v` falling in z. Mutating `first_opaque` to fully opaque turns both F-296 tests red (below), so the table is load-bearing.
- **F-256 rework**. `[1, 1, 3]` holding 100, 255, 0 with `exact_chain(127.5, 255)` makes display equal stored. Only index 255 is opaque, at 0.5, so the near and far voxels add nothing and stay unclipped, giving the centre `gz = (0 - 100) / 2 = -50`. Azimuth 0 lights it fully, pixel 0.5, azimuth 180 gives 0, alpha 0.5 throughout. The expected values are the same and still hand-derived. Flipping the camera light in `ray_camera.rs` turns it red, so it still tests what F-256 wrote it for. Replacing clip planes with an opacity table is legitimate: the clip planes were only a device to hide two voxels, and under the reference rule they would also change the gradient under test.
- **Composition**. The clip test runs before the unbound-brick fallback, so a clipped neighbour in an unbound brick reads 0 and no new brick is needed, matching plan item 4. `fixed_ray` reaches the same `voxel_sample`, so the fixed-axis path has the same rule. `voi_stages(modality_stage_one(x))` is textually the body of `lut_chain` in `voi.wgsl:174`, so the display value is unchanged. On `PreApplied` routes `modality_stage_one` is identity and the brick already holds modality values, so no neighbour is left in the stored domain on either route. The centre fallback is now the centre's modality value, consistent with the neighbours.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now | `404665a1...` |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | staged tree, real adapter tier A | now | exit 0, 4 passed |
| same, shader mutation: same-brick neighbour returns `load_brick` without `modality_stage_one` | `raycast.wgsl` mutated, restored, diff empty | now | exit 101. AC1 got 0, AC2 got `0.2236068`. Seam and culling tests pass (identity rescale) |
| same, test mutation: `first_opaque` takes 256 entries | `ray_gradient.rs` mutated, restored, diff empty | now | exit 101. Seam z 40 got `0.4472136`, culling got `0.25155768` |
| same, shader mutation: other-brick neighbour returns `centre` | `raycast.wgsl` mutated, restored, diff empty | now | exit 101. Seam z 63 got `0.2236068`, culling got `0.4472136` |
| `bin/ocelli.sh test ocelli-render --test raycast -- --include-ignored --test-threads=1 volume_camera_changes_diffuse_direction_at_fixed_alpha`, light sign flipped in `ray_camera.rs` | mutated, restored, diff empty | now | exit 101, the F-256 test fails |
| `bin/ocelli.sh test ocelli-render --test raycast -- --include-ignored --test-threads=1` | staged tree, restored after mutations | now | exit 0, 42 passed |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree | now | exit 0, 2 passed |
| `bin/ocelli.sh clippy ocelli-render` | staged tree | now | exit 0 |
| `bin/ocelli.sh gate gpu` | staged tree, includes both new F-297 tests | now | exit 0, ALL GREEN |
| `OCELLI_F255_TIER=A node examples/folder-viewer/tests/browser/volume-ray.mjs` | built viewer | prior receipt only, author reports exit 0 | not run by this pass |
| vtk.js 36.4.1 and cornerstone3D 5.8.2 source reads | `tools/oracle/node_modules`, GLSL extracted to reviewer scratch | now | see D1 and Verified clean |

## Defects

### D1, AC2 asserts a value the reference does not produce

**Where**: `crates/ocelli-render/tests/ray_gradient.rs:574` to `:581` and `:596` to `:609`, `.claude/plans/F-297-design.md:37` and `:71`
**What**: AC2 says the negative-slope face voxel shades to 0 "as the reference's HU gradient gives", and plan item 1 says the stored-domain normal "points the opposite way from the reference's, which this story also fixes". The reference's diffuse term is two-sided, so it does not depend on the sign of the normal. For the AC2 fixture the reference gives `0.5 * 2 / sqrt 20 = 0.22361`, the value Ocelli produced before this story, and F-297 moves this fixture from the reference value to 0.
**Why it is wrong**: the path cornerstone3D 5.8.2 runs for a one-component volume is `getColorForDependentComponents`, which calls `applyAllLightning` (extracted `vtkVolumeFS.glsl` lines 1222 to 1272), not `applyLighting`, which only the independent-components path calls (line 1125). `VolumeProperty` defaults `volumetricScatteringBlending: 0` and `computeNormalFromOpacity: false` (`Rendering/Core/VolumeProperty.js:203` to `:204`), so `EnableSurfaceLighting` is defined (`OpenGL/VolumeMapper.js:198`, `:101`) and `applySurfaceShadowLighting` runs. That function does `if (ndotL < 0.0 && twoSidedLighting == 1) ndotL = -ndotL;`. `Rendering/Core/Renderer.js:392` defaults `twoSidedLighting: true`, `OpenGL/VolumeMapper.js:349` sets the uniform from it, and cornerstone3D creates its renderers with only `viewport` and `background` (`vtkOffscreenMultiRenderWindow.js:22`) and never calls `setTwoSidedLighting` (no match in `@cornerstonejs/core` or `tools`). The same shader text is in `tools/oracle/page/dist/volume.js`. So the reference diffuse is `|n . L|`. Even under the plan's own one-sided reading (`dot(n, direction of travel)`), AC2's normal `(-4, 0, 2) / sqrt 20` against travel `(0, 0, 1)` is +0.447, lit, so 0 is the reference value under neither reading.
**Evidence**: source reads above. The mutation receipt shows the stored-domain gradient gives `0.2236068` on this fixture, the reference's two-sided value. Not reproduced against a rendered cornerstone frame, which needs a shaded volume reference the oracle does not produce.
**Scope and regression**: positive-slope data, which is nearly all CT, is unaffected, so AC1 and the F-296 fixtures are unaffected. A negative-slope volume with diffuse above 0 now lights the opposite half of its surfaces from F-296, and neither half-lit result is the reference's. The modality domain is still required for AC1's "reads 0" rule. Reaching parity on AC2 needs two-sided diffuse (`abs` of the facing term), which is a lead decision: take it into F-297, or keep F-297's code and rewrite AC2 and plan item 1 so they no longer claim reference agreement. The smallest meaningful regression is AC2 asserting the reference's `0.22361`, which fails today.

### D2, the Implementation record misstates the reference's lighting

**Where**: `.claude/plans/F-297-design.md:130`
**What**: "vtk.js lights with `dot(gradient, light direction of travel)`, so a headlight brightens a dense object's camera-facing surface". The direction of travel part is right: `Light.getDirection` is `focalPoint - position` (`Rendering/Core/Light.js:23` to `:29`), a headlight copies the camera's position and focal point (`Renderer.js:38` to `:40`), and the uniform is that vector through the normal matrix (`OpenGL/VolumeMapper.js:369` to `:371`). The conclusion is wrong for the path cornerstone runs, which is two-sided as D1 shows, so the reference brightens camera-facing and away-facing surfaces alike. The quoted function is `applyLighting`, which cornerstone's one-component volumes never reach.
**Why it is wrong**: microscope section 3, a false factual sentence in the staged diff. A follow-up built from it would flip Ocelli's light sign and still disagree with the reference on half of all surfaces.
**Evidence**: as D1. "Filed separately" was also not confirmed: no matching row in `docs/sprints/BACKLOG.md` at this tree.
**Scope and regression**: prose only. Restate it as "the reference's surface diffuse is two-sided, `|n . L|`, Ocelli's is `max(0, n . L)`" with the file and line citations, or delete it.

### D3, the AC2 row does not describe the AC2 test

**Where**: `.claude/plans/F-297-design.md:71`
**What**: the row says "interior voxel. Modality `gz = +4`", with the wrong implementation giving `0.35355`. The test uses the face voxel `(4, 4, 0)`, `gz = +2`, and the wrong implementation gives `0.22361`. With a negative slope and `first_opaque` an interior voxel would be hidden by darker opaque voxels in front, which is presumably why the test moved to the face. The Implementation record does not record the departure.
**Why it is wrong**: microscope section 3, the acceptance inventory makes a checkable claim the test contradicts.
**Evidence**: re-derivation above, and the mutation receipt `0.2236068`.
**Scope and regression**: prose only, and D1's remediation rewrites this row anyway.

## Smells

None.

## Nitpicks

- **N1**, `.claude/plans/F-297-design.md:70` and `crates/ocelli-render/tests/ray_gradient.rs:571`: the AC1 pixel is written `0.49998788`. It is `0.49998786` in f64 and `0.49998787` in f32. The test computes its expectation in code, so nothing depends on the written digits.
- **N2**, `crates/ocelli-render/tests/ray_gradient.rs:192`: "Every voxel the ray meets before it is 4 stored units brighter" is true only of the adjacent voxel. The others are 8, 12 and more units brighter. "At least 4 stored units brighter" is the true statement and is what the clear table needs.
- **N3**, `crates/ocelli-render/tests/ray_gradient.rs:604`: AC2 expects exactly 0 and reads only red, so a regression that made the face voxel clear would also pass. Asserting alpha 1 alongside red would pin it. D1's remediation may change the expectation anyway.
- **N4**, `crates/ocelli-render/shaders/raycast.wgsl:196`: the clip test at the neighbour's unclamped point matches vtk.js, which tests `posIStoVC(offsetedPosIS)` before any clamp (extracted `vtkVolumeFS.glsl` lines 422 to 440). No fixture tells it apart from testing the clamped point. That needs a plane just outside a face, for example keeping z >= -0.5 with the face voxel z 0, whose -z neighbour then reads 0 in the reference.

## Verified clean

- **Reference transcription**. `computeNormalForDensity` (extracted lines 416 to 451) reads 0 for a clipped offset neighbour under `vtkClippingPlanesOn`, and `OpenGL/VolumeMapper.js:134` to `:141` defines it whenever the mapper has clipping planes. `isPointClipped` (lines 369 to 378) clips when `dot(origin - pos, normal) > 0`, so it keeps `dot(pos - origin, normal) >= 0`, the same side as Ocelli's `sample_kept`. vtk's difference is not halved, `(s+ - s-) * inverseSpacing`, which scales all three axes equally and leaves the normal unchanged.
- **Texture value 0 is data value 0**. `OpenGL/Texture.js:815` to `:840` sets every offset to 0 and every scale to 1, 32767, 65535 or 255, all positive. cornerstone's `vtkStreamingOpenGLTexture.js:29` to `:34` keeps the base result and sets `dataComputedOffset` to 0. A positive scale leaves both the normal and the "reads 0" rule unchanged.
- **cornerstone volume scalars are modality values**. `BaseStreamingImageVolume.js:197` to `:243` requests `preScale.enabled` with the series' slope and intercept, and `dicom-image-loader` `shared/scaling/scaleArray.js` writes `v * slope + intercept`. Two exceptions, neither affecting F-297's fixtures: PT with SUV multiplies by a positive `suvbw`, which preserves direction and 0, and `isPreScaled` is false when float scaling is needed but float textures are unavailable. Modality LUT Sequence volumes are not prescaled by that path, while Ocelli's folded table applies the LUT. Not exercised.
- **Shader**. The clip test precedes the edge check, the clamp and the unbound fallback. Both bound-brick branches pass through `modality_stage_one`. `modality_difference` keeps the spacing guard. The fixed-axis and camera paths share `voxel_sample`. `voi_stages(modality_stage_one(x))` equals `lut_chain(x)` by definition. On tier B `modality_stage_one` is the same `textureLoad` of the folded table that `lut_chain` already used, so no new binding or tier-B-illegal construct is introduced.
- **Tests fail when the code is wrong**. Four mutations, all red, all restored with empty diffs (Evidence table). The author's three mutation receipts are consistent with the values re-derived here.
- **Browser case logic**, read not run. `raySeams` writes `v = 2 x - 2 index - 60` at 1.2 mm columns, intercept 0 slope 1. A plane at patient x 72 keeps voxel 60 and removes 59, so the cut face's -x neighbour reads 0 and columns well inside keep their neighbours. The comment's "(m(61) - 0) / 2 instead of 2" mixes per-index figures, harmless.
- **Prose**. The shader header, the `neighbour_modality` comment and the LLD paragraph describe the code as written. README, `use.html` and `more.html` make no claim about clip-face shading, so none is stale.
- **Boundary and tier**. No wasm-bindgen, no pixels crossing, no allocation, no `unsafe`, one pass unchanged. Tier C is not applicable, as declared.

## Lighting-direction claim, context

The author's observation that vtk.js uses the light's direction of travel is right, and Ocelli's `ray_camera.rs:216` light is `-forward`, toward the camera, with `max(0, dot(n, light))` at `raycast.wgsl:235` to `:244`. The conclusion is wrong for cornerstone's path: that path is two-sided (D1), so the real divergence is one-sided against two-sided diffuse, not light sign. A sign flip alone would keep half of all surfaces dark where the reference lights them. F-297's AC2 depends on this, which is why it appears as D1 and D2.

## Limitations and handoff

- The browser case was not run this pass. The author's exit 0 is a prior receipt only.
- Tier B is not exercised. No native test compiles the ray module to GLSL, and the plan reports the tier B browser case blocked by `appearancePeerRollback`.
- D1 is established from source, not from a rendered cornerstone frame with shading on. The oracle does not produce one today.
- No `--latency` re-measurement.
- Next owner: the lead decides D1's remedy (two-sided diffuse in scope, or rewrite AC2 and plan item 1 without the parity claim). Then the implementer fixes D1 to D3, and a fresh independent pass reviews the changed material.
