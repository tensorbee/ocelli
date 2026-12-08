# F-296 review, pass 2

**Reviewed**: staged tree `8da5b1d057e661cc2f9a017998de1e006a694718` (confirmed with `git write-tree` before and after the pass) against HEAD `ee974a20` (F-120). Remediation range `git diff caf81063345bc153d9ef750ef86f02ea39f580b3 8da5b1d057e661cc2f9a017998de1e006a694718`. No unstaged paths at start or end.
**Author / reviewer**: author is the implementing agent of F-296. Reviewer is an independent subagent that wrote none of the change, its design or its pass 1 remediation. It read the approved plan and the pass 1 review, both authored by others.
**Result**: 1 defect, 0 smells, 2 nitpicks

## Acceptance challenged

- **Pass 1 D1, the guard band.** Recomputed `VolumeRayCamera::fit` for `[130, 130, 64]` at `[0.9, 0.9, 1.7]`, extent `[48, 40]`, azimuth 180, pan `[118.141971844, 0]`, zoom 1, in a Python emulation of the same operation order (`scratchpad/review-f296-p2/fit.py`). At azimuth 180 `right = [-1, 0, 0]`, so `column_step.x = -4.9507 / 0.9` is negative and pixel 0 holds the hull's largest x index. `first.x = 62.4999990447219` in `f64`. `f32_from_f64` rounds it to exactly 62.5, because the `f32` ULP at 62.5 is 3.8e-6. The shader's `floor(62.5 + 0.5)` starts in cell 63, whose `+x` neighbour 64 is brick column 1, while the `f64` hull stops short of brick 1's widened face at `64 - 1.5 = 62.5`. Neighbouring pans show the window is narrow: 118.14198 gives `f32` 62.49999 and cell 62 on both sides, so the camera is genuinely a near-miss and not a coincidence of any pan. Light is `-forward = (0, 0, 1)` and the stored gradient's z component is positive, so `n . light = g_z / |g|` depends on `g_x`, which is why azimuth 0 (light `(0, 0, -1)`, diffuse clamped to 0) could not see a gradient error. Every clause of the new comment at `ray_selection.rs:422-428` is confirmed.
- **Guard-0 mutation, run now.** `F32_GUARD_VOXELS = 0.0`: native `select` red at `tests/select.rs:207` (the moved `guarded` row). GPU `ray_selection` red with "culled frame differs at camera 180 0 [118.141971844, 0.0] 1", that exact camera and no other. `ray_gradient` stays green, as expected since it has no near-miss case. Restored.
- **Native guard row.** Centre 139.265625, half 10.734375 is x in `[128.53125, 150]`. Brick 1's widened end is `127.5 + 1 = 128.5`, guarded 128.5625. Kept with the guard, culled without it. Matches the observed red.
- **Pass 1 N2.** Instrumented (eprintln, restored): the control ran at 3 of 5 cameras, skipped at the 1-brick camera and at the azimuth 180 camera, whose centre ray falls outside the volume. Forcing the control off (`largest.filter(|_| false)`, restored) turns the test red at `ray_selection.rs:514` "no camera ran the negative control". The new assert is live.
- **Composition challenge, slot capacity.** Independently derived: a `[256, 256, 64]` U16 volume at 1 mm is a `[4, 4, 1]` grid of 16 bricks. A level 0 hull covering every x and y in `[0, 191]` reaches cell 191, whose `+y` neighbour 192 is brick row 3. Through the real `select_bricks` in a scratch crate (`scratchpad/review-f296-p2/cap`), the staged selector keeps 16 bricks and the same selector with `NEIGHBOUR_CELLS = 0.0` keeps 12. `plan_binding` refuses `visible > slots`. On the fourteen-slot tier A and B floor the camera drew before F-296 and is refused now, including with diffuse 0, where no neighbour read can change a pixel. See D1.
- **Unchanged consumers of the changed provider.** `select_bricks` has two production callers, `ocelli-wasm/src/volume/ray.rs:697` (binding) and `ocelli-wasm/src/volume/lod.rs:206` (the level readout's visible count). Both now count margin bricks. `bin/ocelli.sh test ocelli-wasm` is green (110 passed).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | tree 8da5b1d0 | now | 0, all green, `select` 14 passed |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | tree 8da5b1d0, real adapter | now | 0, 2 passed |
| same for `ray_selection` | tree 8da5b1d0, real adapter | now | 0, 2 passed |
| same for `raycast` | tree 8da5b1d0, real adapter | now | 0, 42 passed |
| `bin/ocelli.sh gate gpu` | tree 8da5b1d0 | now | 0, ALL GREEN |
| `bin/ocelli.sh clippy ocelli-volume`, `ocelli-render` | tree 8da5b1d0 | now | 0, 0 |
| `bin/ocelli.sh test ocelli-wasm` | tree 8da5b1d0 | now | 0, 110 passed |
| Mutation `F32_GUARD_VOXELS = 0.0` | select.rs | now | `select` red at `tests/select.rs:207`, `ray_selection` GPU red at the azimuth 180 camera, `ray_gradient` green |
| Instrumented control count | ray_selection.rs | now | `CONTROLS 3`, skipped at `[-40, -40]` zoom 4 (1 brick) and azimuth 180 (`largest None`) |
| Mutation control forced off | ray_selection.rs | now | red at `:514` "no camera ran the negative control" |
| `fit.py` f32 emulation | `VolumeRayCamera::fit` order of operations | now | `62.4999990447219` to `f32` 62.5, cells 62 (f64) and 63 (f32) |
| Capacity probe, scratch crate on the real `select_bricks` | staged, then `NEIGHBOUR_CELLS = 0.0` | now | 16 bricks against 12 for y in `[0, 191]`, 12 against 12 for y in `[0, 190.4]` |
| vtk.js 36.4.1 `VolumeMapper.js:132-170`, `glsl/vtkVolumeFS.glsl.js` `computeNormalForDensity` | `tools/oracle/node_modules/@kitware/vtk.js` | now, read | branch confirmed, see Verified clean |
| Browser `volume-ray.mjs` tier A | tree caf81063 | prior receipt, pass 1 | not re-run, the remediation touches no shader, selector or browser file |

Every mutated tracked file had an empty `git diff` before mutation and after `git checkout --`.

## Defects

### D1, the one-cell margin spends brick slots on unlit views, so a default camera that drew before is now refused, and AC3 claims otherwise

**Where**: `crates/ocelli-volume/src/select.rs:41` and `:255-261` (the unconditional `NEIGHBOUR_CELLS`), consumed by `crates/ocelli-wasm/src/volume/ray.rs:789-795` and `crates/ocelli-wasm/src/volume/lod.rs:45`. Claims at `.claude/plans/F-296-design.md:58` and `:74`.
**What**: the margin is added to every brick region whatever the shade weights. Diffuse 0 is the host default (`raycast.wgsl` header, `render-graph.md`), and with diffuse 0 `shade_of` returns ambient, so the margin bricks are never needed for a pixel. They still count as visible, and `plan_binding` refuses `visible > slots` with `RayCapacity`. A hull near a brick face therefore needs up to a whole extra row or column of bricks. In the probe above, a view that needed 12 of 14 floor slots at HEAD needs 16 now and is refused, and the viewer keeps the acquired image instead of drawing the 3D view. The plan says "Unlit rays, diffuse 0, Unchanged arithmetic, Byte-identical frames" and AC3 "With diffuse 0 every frame is byte-identical to the frame before this story". For this camera there is no frame to compare, so the claim is false. The level readout's visible count also changes for the same views.
**Why it is wrong**: a false claim in prose (microscope severity table), and a capacity regression on the default appearance with no record. The operator's floor rule is that a departure from prior behaviour must be measurably better, and the refused unlit view gains nothing from the margin. F-120's `rayAdmission` browser case shows the capacity refusal is reachable in the showcase at zoom 8.
**Evidence**: scratch crate on the real selector, 16 bricks staged against 12 with the margin set to 0 (restored). `plan_binding` at `lod.rs:45` refuses `16 > 14`. The end-to-end refusal in a browser was not observed, it is derived from that line and the selector output.
**Scope and regression**: staged tree only, introduced by F-296. Affects every 3D view whose hull lies within one cell of a brick face and whose visible count is near the slot limit, lit or not. Two remediations, for the lead to choose: apply the margin only when diffuse is above 0, which couples binding to appearance and needs a rebind on a shade change plus a test that a diffuse 0 near-face view keeps the HEAD count and a diffuse change rebinds, or keep the margin unconditional and correct AC3 and the consumer map to state the capacity cost, with a native row pinning a hull that crosses the slot limit only because of the margin. Either way the plan must stop claiming unchanged behaviour for unlit rays.

## Smells

None.

## Nitpicks

- **N1** (carried from pass 1, not remediated, does not block) `examples/folder-viewer/tests/browser/volume-ray.mjs:1174-1221`. The comment still speaks of both seams although about 64 of 129 columns are on screen, `slice(2, -2)` drops plateau x = 127, and one comment line runs past the file's width.
- **N4** `.claude/plans/F-296-design.md:30`. "the difference is raised to the operator" names no artefact. Nothing in `docs/hld/DEVIATIONS.md`, `docs/sprints/BACKLOG.md` or `CURRENT_SPRINT.md` records the clip-face gradient divergence. The completing handoff should carry it so the claim is checkable.

## Closure of pass 1

| Pass 1 finding | Status | Evidence |
|----------------|--------|----------|
| D1 guard-band tests swallowed by the margin | Closed | guard 0 red at `tests/select.rs:207` and at the azimuth 180 GPU camera, f32 rounding recomputed |
| D2 wrong test file in the plan | Closed | Tests table names `ray_gradient.rs`, Verification line lists ray_gradient |
| D3 reference clipping branch omitted | Closed | plan:30 names `#ifdef vtkClippingPlanesOn`, `VolumeMapper.js` define and pre-existing out-of-scope status, each confirmed in vtk.js 36.4.1 |
| N1 browser seam comment and slicing | Open, nitpick | unchanged in the remediation |
| N2 negative control could silently not run | Closed | `controls > 0` assert, live by mutation, control runs 3 times |
| N3 `>` against `>=` undistinguished | Open, pre-existing F-120, out of scope | not in the remediation |

## Verified clean

- The remediation range touches only the plan, the pass 1 review, `ray_selection.rs` and `tests/select.rs`. No shader, selector or doc change, so the pass 1 browser receipt still describes the same shader and selector.
- vtk.js: `VolumeMapper.js:134-141` substitutes `#define vtkClippingPlanesOn` when `numberOfClippingPlanes > 0`, and `shaders.Fragment` is reassigned after that substitution at `:169`, so the define reaches the shader. `computeNormalForDensity` sets a clipped plus or minus neighbour to 0 under that define. F-061 is "Lighting, shading and gradient opacity" and F-255 is the 3D volume viewport in `BACKLOG.md`, so "as it did before this story under F-061 and F-255" is correct. `raycast.wgsl` `voxel_sample` tests `sample_kept` on the centre only, so the gradient ignores clip planes, as the plan says. The plan's "fixtures use a clip plane only to choose the first opaque voxel" matches `ray_gradient.rs:283-293` and `:401-404`.
- `ray_gradient.rs` re-read whole: hand values `0.5 * 4 / sqrt 32` and `0.5 * 2 / sqrt 20` re-derived, the "near -880" figure is `(0 - 1768) / 2 = -884`, the AC5 hull at x = 63 keeps brick 1 through `62.4375` and culls brick 2 at `126.4375`.
- The new `tests/select.rs` comment, the plan implementation-record line on D1, and the `ray_selection.rs` comment each checked against execution above. No em-dash or prose semicolon in the added prose.
- Shader diff re-read: clamp before the `u32` cast, `slot_for` only on a differing brick, centre fallback on an unbound brick, `fixed_ray` and `camera_ray` share `voxel_sample`. Boundary and tier: no wasm-bindgen, no pixels across the boundary, no allocation, no `unsafe`, tier C still has no volume ray.

## Limitations and handoff

- The D1 refusal was derived from the selector output and `plan_binding`, not observed in a browser. Tier B was not exercised. The browser AC6 case and latency were not re-run, so they stand as prior receipts against tree caf81063, which has the same shader and selector.
- The "drop the clamp" and cross-brick mutations were not re-run in this pass, pass 1 and the author's record cover them.
- Next owner: implementation remediates D1 after the lead chooses a remedy. A fresh independent pass then reviews the changed material. The clip-face divergence from pass 1 D3 still needs a lead decision outside F-296 (N4).
