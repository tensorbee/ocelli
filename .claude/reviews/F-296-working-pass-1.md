# F-296 review, pass 1

**Reviewed**: staged tree `caf81063345bc153d9ef750ef86f02ea39f580b3` (confirmed with `git write-tree` before and after the pass) against HEAD `ee974a20` (F-120). No unstaged paths at start or end.
**Author / reviewer**: author is the implementing agent of F-296. Reviewer is an independent subagent that did not write or design the change. It did read the approved plan, which is the author's prose.
**Result**: 3 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **AC1 and AC2, shading arithmetic.** Re-derived by hand from `v = 4 x - 4 z + 2000` at 1 mm. Central difference inside is `(4, 0, -4)`, light is `-forward = (0, 0, -1)`, LINEAR_EXACT (PS3.3 C.11.2.1.3.2) centred on the voxel's own stored value gives display 127.5 of 0 to 255, so grey 0.5, pixel `0.5 * 4 / sqrt 32 = 0.35355`. At the face `z = 0` the clamped minus neighbour is the voxel itself, z difference `(v1 - v0) / 2 = -2`, pixel `0.5 * 2 / sqrt 20 = 0.22361`. The face case also rejects a wrong light axis, since a light along +x gives 0.35355 inside but 0.44721 at the face. Fixture setup checked: clip plane at the voxel centre, normal +z, keeps `pz >= z` so the camera walking +z discards every earlier voxel and keeps the tested one first. Opacity 1 makes `accum.a = 1` after it, so later samples add `remaining = 0`.
- **AC5.** Pan -1.5 mm moves the one-pixel ray from index 64.5 to 63. Brick 1 cells start at 63.5, widened to 62.4375 with margin and guard, so it is kept. Without the margin it starts at 63.4375, a 0.4375 gap, so it is culled and the `+x` neighbour falls back to the centre, `gx = 2`, pixel `0.5 * 4 / sqrt 20 = 0.44721`. Both observed on the GPU (see Evidence).
- **AC4, selection region.** Independent vertex-enumeration SAT in Python (`scratchpad/review-f296-p1/sat.py`), not reading the selector: rod d 1.2 kept with no separating axis, d 2.0 separated only by `u x z` (gap 0.21456). Oblique view separated from brick `[0,0,0]` only by `v` (gap 0.3) and the other seven kept. Oblique brick separated only by brick axis `v` (gap 0.18453). Axis-aligned rows and the coarse-level rows match the fixture keys. Coarse arithmetic re-derived: level 1 brick 1 `[62.5, 65.5]` maps to `[125.5, 131.5]`, guarded `[125.4375, 131.5625]`, brick 0 to `[-2.5625, 129.5625]`, tempting mapping `[124.9375, 131.0625]`. Correct.
- **Margin size.** One cell at the brick's own level is sufficient: the gradient reads only the six axis neighbours, a reached cell `c` reads `c + 1`, and brick `o`'s widened lower edge `o - 1.5` is cell `o - 1`'s lower face. At coarse level `k` the shader walks level `k` index, and `level_centre` is affine, so widening before mapping is right. The face clamp lands in the centre's own brick and needs no margin.
- **AC3.** With diffuse 0 `shade_of` returns ambient regardless of the gradient, and the gradient is always finite, so no NaN path. The 42 raycast GPU tests pass unchanged.
- **Composition.** `fixed_ray` reaches the same `voxel_sample`, so it shares the rule. Progressive prefix: the unbound-neighbour fallback is exercised by the margin-0 mutation of AC5 (0.44721). AC10 identity with diffuse on passes. Clip planes: see D3.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | tree caf81063 | now | 0, all green |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | tree caf81063, real adapter | now | 0, 2 passed |
| same for `ray_selection` | tree caf81063 | now | 0, 2 passed |
| same for `raycast` | tree caf81063 | now | 0, 42 passed |
| `bin/ocelli.sh gate gpu` | tree caf81063 | now | 0, 193 passed, ALL GREEN |
| `bin/ocelli.sh clippy ocelli-volume`, `ocelli-render` | tree caf81063 | now | 0, 0 |
| `bin/ocelli.sh viewer-browser-prepare` then `OCELLI_F255_TIER=A node .../volume-ray.mjs` | tree caf81063, equipped Mac | now | 0, "Shaded a three-brick ramp at 648 pixels over 64 voxel columns with no seam" |
| Mutation: `let other = -1;` in `neighbour_stored` (cross-brick reads the centre) | raycast.wgsl | now | ray_gradient red: z 63 got 0.2236068 (one-sided, matches hand value), AC5 got 0.4472136 |
| Mutation: `NEIGHBOUR_CELLS = 0.0` | select.rs | now | select tests red (4), AC5 GPU red, got 0.4472136 |
| Mutation: `F32_GUARD_VOXELS = 0.0` | select.rs | now | select tests 14 passed, ray_selection and ray_gradient GPU green. **Same mutation at HEAD's select.rs and fixtures: red** at `tests/select.rs:199`. See D1 |
| Mutation: separating test `>` to `>=` | select.rs | now, staged and HEAD | green both. Pre-existing, Nitpick N3 |
| Instrumented AC10 negative control (eprintln, restored) | ray_selection.rs | now | control runs at 3 of 5 cameras, skipped at the 1-brick camera and at pan `[-117.24198, 0]` |
| naga 30.0.2 WGSL to GLSL ES 300 (scratch crate, module dumped from `ray_module_for(4, signed)` by a temporary test, restored) | both signed variants | now | translates. `clamp` becomes `min(max(ivec3))`, `uvec3 /` and `%`, all ES 3.00. Workspace pins naga 30.0.1, so this is close but not the exact backend |
| Latency 0.80 ms before and after | plan record | prior receipt | not re-measured |
| Tier B browser run | plan record | not run | blocked by a pre-existing failure the plan records |

Every mutated file had an empty `git diff` before mutation and after `git checkout --`.

## Defects

### D1, the margin silently removed the only test of the f32 guard band

**Where**: `crates/ocelli-volume/tests/select.rs:197-206`, `crates/ocelli-render/tests/ray_selection.rs:420-423`
**What**: F-120 decision 16's guard band (`F32_GUARD_VOXELS`) was proved by the `guarded` row, x in `[127.53125, 150]`, 1/32 voxel past brick 1's cell face. With the new one-cell margin that row is 0.97 voxel inside the region, so it is kept whatever the guard is. The GPU camera at pan `[-117.24198, 0]` likewise sits at the old cell face, now inside the margin. Setting the guard to 0 leaves every native and GPU test green, while the same mutation at HEAD is red. The comments still credit the guard: "inside the 1/16 voxel guard band ... so it is kept" and "Without the guard band the culled column is read", which are now false.
**Why it is wrong**: the guard is still needed, at the margin edge now: a ray whose `f64` position is 62.49999 stops short of brick 1's widened face at 62.5 and is culled, while the shader's `f32` 62.5 starts in cell 63 and reads cell 64 in brick 1. That brick is unbound, so the neighbour quietly falls back to the centre and gives the wrong shade, which is the defect this story exists to remove. Microscope section 2: a test that passes both ways is a defect.
**Evidence**: `F32_GUARD_VOXELS = 0.0` on the staged tree gave `cargo test -p ocelli-volume --test select` 14 passed, and `ray_selection` plus `ray_gradient` with `--include-ignored` green. On HEAD's select.rs and fixtures it fails at `tests/select.rs:199`.
**Scope and regression**: only the staged tree. Smallest regression: move the guarded row to the widened face, x in `[128.53125, 150]` (centre 139.265625, half 10.734375). The independent SAT gives `[1,0,0],[2,0,0]` with the guard and `[2,0,0]` without it. Then fix or remove the two comments. Re-deriving the GPU camera one voxel over is optional once the native row discriminates.

### D2, the plan's Tests and Verification sections name the wrong file

**Where**: `.claude/plans/F-296-design.md:105`, `:89`
**What**: the Tests table puts "Seam and face shading from hand-computed normals" in `crates/ocelli-render/tests/ray_selection.rs`. It lives in the new `ray_gradient.rs`. The Verification paragraph lists "the raycast and ray_selection GPU tests" and leaves out `ray_gradient`, which holds AC1, AC2 and AC5.
**Why it is wrong**: a false claim in prose (microscope severity table). A later verifier following the plan's Verification line would skip the story's own fixture.
**Evidence**: `grep -n shading_is_continuous crates/ocelli-render/tests/*.rs` finds it only in `ray_gradient.rs`.
**Scope and regression**: plan prose only. Fix both lines.

### D3, the plan's transcription of the reference omits vtk.js's clipping branch

**Where**: `.claude/plans/F-296-design.md:30`
**What**: "So the reference reads the true neighbour everywhere inside the volume." In vtk.js 36.4.1 `computeNormalForDensity`, under `#ifdef vtkClippingPlanesOn`, a neighbour for which `isPointClipped(posIStoVC(offsetedPosIS))` is true reads 0. `Rendering/OpenGL/VolumeMapper.js:133-141` defines `vtkClippingPlanesOn` whenever `numberOfClippingPlanes > 0`. The plan's reading of `CLAMP_TO_EDGE` (`Texture.js:1059-1061`) and of the plus and minus sampling is otherwise confirmed.
**Why it is wrong**: a false statement in the normative-source section, which the shader comment and LLD lean on ("the reference renderer's rule"). With any crop plane, Ocelli reads the true stored neighbour across the clip face and the reference reads 0. So the two shade a clip face differently, which is the quietly-wrong-pixel class. This divergence is **pre-existing** (F-061, F-255), not introduced here. The story's own fixture uses a clip plane, and under the reference's rule its tested voxel would shade near 0.5, not 0.35355. The fixture is still a valid test of the seam rule in isolation, but it is not a reference value in that configuration.
**Evidence**: source read in `tools/oracle/node_modules/@kitware/vtk.js` (version 36.4.1 from its package.json).
**Scope and regression**: correct the sentence to state the clipping branch, and say in the plan, or in the ray_gradient header, that the clip plane is a test instrument and that clip-face gradient parity is out of scope. The lead should file the behavioural divergence as its own story or deviation rather than fold it into F-296.

## Smells

None.

## Nitpicks

- **N1** `examples/folder-viewer/tests/browser/volume-ray.mjs:1174-1221`. The comment speaks of both seams, 63|64 and 127|128, but the run reports 64 inner plateaus for a 129-column ramp, so about half the columns are on screen. Separately, `slice(2, -2)` drops plateau x = 127, whose `+x` read crosses the second seam. Only one face plateau per end needs skipping. The case discriminates the 63|64 seam, which the plan's red record (`37, 3, 2, 39`) also shows. The native fixture covers a partial-brick seam (z 127|128). The log's "voxel columns" counts plateaus. Also one comment line runs well past the file's width.
- **N2** `crates/ocelli-render/tests/ray_selection.rs:486`. The rewritten negative control is skipped silently when the centre ray's brick is not found. It runs at 3 of 5 cameras today, but nothing asserts that it ran at least once, the way `culled_any` does for culling. The `0..dim` `min_by` scan to turn a brick column into `u32` is an unusual idiom for a test.
- **N3**, pre-existing from F-120, out of F-296's diff. No select fixture distinguishes `>` from `>=` in the separating test, at HEAD or now, because every "touching" row is offset by the guard band. `tests/select.rs:207` "touches row 0's face" and the `touching` row no longer touch any region boundary.

## Verified clean

- `neighbour_stored`: the integer clamp to `[0, dims - 1]` happens before the `u32` conversion, so no negative value reaches `vec3<u32>`. `i32(ray.dim_*)` is safe for any real volume. `upper = -1` is unreachable, because `fs_main` returns early on `edge == 0` and `voxel_sample` only runs for in-volume voxels. `local` is computed from the clamped index for both the home and the other brick. `slot_for` runs only when the neighbour's brick differs, so only on a brick's outer layer. Interior samples do the same divide, modulo and compare work as before, with the early-return bounds tests replaced by a clamp, so no added per-sample lookup. That fits the reported unchanged 0.80 ms median.
- `voxel_sample` passes the already-loaded centre `stored` as the fallback, with no extra load. `stored_difference` keeps its `spacing > 0` guard. The `fixed_ray` and `camera_ray` paths share it.
- The WGSL translates to GLSL ES 300 through naga with only ES 3.00 integer-vector operations (see Evidence).
- `brick_box`: the margin is added in the level `k` index before `level_centre`, and the guard after it, in level 0 voxels, which matches decision 16's units. The extent clipping for a partial last brick is unchanged.
- The select.rs rustdoc, the `NEIGHBOUR_CELLS` doc, and the `tests/select.rs` header match the code. The `docs/lld/volumes.md` and `docs/lld/render-graph.md` paragraphs match the shader and selector. No other tracked text still says "no margin" or "a missing neighbour contributes 0" (searched crates, docs/lld, the viewer sources and README). README, `use.html` and `more.html` do not state the neighbour rule, so they need no change.
- Plan implementation-record claims checked by execution: four select fixtures red at margin 0 (reproduced, 4 failed). A cross-brick mutation is red on AC1 and AC5 (reproduced with a centre-fallback variant). The old-shader 0.49999 matches the hand value of about 0.5 for a zero neighbour.
- Boundary and tier: no wasm-bindgen, no pixels across the boundary, no allocation added, no `unsafe`. Tier C has no volume ray and still reports it unavailable.

## Limitations and handoff

- Tier B was not exercised in a browser (pre-existing failure recorded in the plan). The GLSL translation check used naga 30.0.2, not the workspace's pinned 30.0.1.
- Latency was not re-measured. The author's receipt stands as a prior receipt.
- The "drop the clamp" mutation (AC2) was not re-run by this reviewer. The face hand value and the light-axis argument above give independent support.
- Next owner: implementation remediates D1 to D3. A fresh independent pass then reviews the changed material. The clip-plane gradient divergence in D3 needs a lead decision (story or deviation) outside F-296.
