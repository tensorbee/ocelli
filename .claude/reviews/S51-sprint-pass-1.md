# S51 review, sprint pass 1

**Reviewed**: staged tree `e53a650d7dcda0e217fb1c01d2b83d88b32c4191`, HEAD `bf66921f` plus the staged receipt verifier fix. Sprint diff `git diff --cached 7fea75e6`. No unstaged paths. Working tree matched the index before and after every mutation.
**Author / reviewer**: authors are the S51 implementers named in the per-story reviews. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the sprint's code, plans or per-story reviews.
**Result**: 1 defect, 2 smells, 3 nitpicks

## Acceptance challenged

- **F-296 x F-297, the seam neighbour domain.** The F-296 rule reads a neighbour from another bound brick. The F-297 rule says every neighbour is a modality value. Independently derived case: a CT ramp with intercept -1024 has stored minus modality equal to 1024 at every voxel. A neighbour read as stored across a seam gives a z difference about 512 too large at every seam voxel, which is the seam artefact F-296 removed. Mutating only the other-brick branch to return the stored sample left every GPU suite and the browser seam case green. This is D1.
- **F-296 unbound neighbour fallback.** F-296 decision 3 says reading 0 for an unbound neighbour is the defect the story removes. Mutating the fallback from the centre value to 0 left all three GPU suites green. This is S1.
- **F-120 selection with the F-296 margin under a lit oblique view.** `culled_binding_draws_the_same_frame_as_the_full_binding` uses diffuse 0.4, a rotated volume and a pan on the widened face. It passed on the adapter. Halving the depth half extent of `view_box` turned it and the hull test red.
- **F-297 clip rule against an unselected brick.** In `neighbour_modality` the clip test runs before any brick lookup, so a clipped neighbour reads 0 whether or not its brick is bound. Selection never depends on the clip planes. There is no composition hazard.
- **LOD readout with a lit view.** `prepare_ray` passes the cell's footprint to both `level_readout` and `stage_ray`, so the readout counts the level k bricks with a margin of one level k cell. That is the margin F-121 needs when it draws that level.
- **Settle after a footprint change.** The appearance path in `ray.rs` rebinds the held camera with the new footprint. It settles on refusal and after a successful rebind. A presentation refusal restores the previous footprint's binding before the settle runs. The browser case `raySeams` passed on tier A for the refused diffuse change and for the rebind matching a fresh draw.
- **Receipt verifier against the worker.** The verifier's three new rejection rows and the F-120 positive row all ran. Each of the three relaxations below turned the node test red.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, all suites pass including `select` |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, real adapter | now | 0, 2 passed |
| same, `--test ray_gradient` | staged tree, real adapter | now | 0, 4 passed |
| same, `--test raycast` | staged tree, real adapter | now | 0, 42 passed |
| `node --test .../volume-ray-case-receipts.test.mjs` | staged tree | now | 0, 14 pass |
| `bin/ocelli.sh gate prose` | staged tree | now | 0, 2373 files clean |
| `OCELLI_F255_TIER=A node examples/folder-viewer/tests/browser/volume-ray.mjs` | staged tree, existing build | now | 0. 384-brick source refused at zoom 8 without upload. 64-brick source opened at zoom 2 with 38 in view under 46 slots. Ramp with no seam. Diffuse rebind 1 to 2 bricks matched a fresh draw |
| Mutation `NEIGHBOUR_CELLS` 1.0 to 0.0 | `select.rs:45` | now | 101, `culling_binds_the_gradient_neighbour_brick` red, restored |
| Mutation `F32_GUARD_VOXELS` to 0.0 | `select.rs:63` | now | 101, `axis_aligned_keys_and_touching_faces` red, restored |
| Mutation `<=` to `<` in `select_level` | `select.rs:181` | now | 101, two level tests red, restored |
| Mutation depth half extent `* 0.5` to `* 0.25` | `ray_camera.rs` `view_box` | now | 101, both `ray_selection` tests red, restored |
| Mutation `abs(dot)` to `max(0, dot)` | `raycast.wgsl` `shade_of` | now | 101, two-sided test red, restored |
| Mutation clipped neighbour returns centre | `raycast.wgsl:192` area | now | 101, clip face test red, restored |
| Mutation unbound neighbour returns 0.0 | `raycast.wgsl:210` | now | **0** across ray_gradient, raycast and ray_selection, restored |
| Mutation other-brick neighbour returns stored | `raycast.wgsl:213` | now | **0** across ray_gradient, raycast and ray_selection, restored |
| Receipt verifier, three relaxations (upper bound 3, drop completeness, drop fitted check) | `volume-ray-case-receipts.mjs` | now | 1 each, restored, `git show :path` equal |
| `gate --sprint`, 37 gates, compare gate over 74 views | e53a650d | prior receipt | passed, bench and quirk-mutations after a disk-full rerun |

## Defects

### D1, the cross-brick gradient neighbour's modality domain is unguarded

**Where**: `crates/ocelli-render/shaders/raycast.wgsl:213`. Fixtures in `crates/ocelli-render/tests/ray_gradient.rs:74` (`chain`, slope 1 intercept 0), `ray_selection.rs:158`, `raycast.rs:283` and `examples/folder-viewer/tests/browser/volume-ray.mjs:338` (`signedSlice` writes intercept 0 and slope 1).
**What**: every fixture that crosses a brick seam uses identity rescale, where stored equals modality. Replacing `modality_stage_one(load_brick(u32(other), local))` with `load_brick(u32(other), local)` passes every GPU suite. The F-297 AC1 and AC2 voxels have both z neighbours in the home brick, so the rescaled tests never reach this branch.
**Why it is wrong**: F-297 decision 1 and HLD section 18 require one modality stage for every neighbour, PS3.3 C.11.1. `.claude/plans/F-297-design.md:75` AC3 names "a modality change that breaks the seam rule" as the wrong implementation it rejects, but identity rescale cannot reject it. A test that passes both ways is a defect under microscope section 2.
**Evidence**: mutation `m_otherstored` and `m_otherstored2`, exit 0 on ray_gradient (4 passed), raycast (42) and ray_selection (2), file restored and equal to the index.
**Scope and regression**: present on the reviewed tree. Every CT with a nonzero intercept would regress to a seam gradient of about `|intercept| / (2 * spacing)` at every seam voxel, which is the quietly wrong pixel F-296 fixed. The smallest regression test is the existing seam case at z 63 and 64 with `rescaled(centre, 1.0, -3000.0)` and a window recentred on the modality value. Its expected value stays `0.5 * 4 / sqrt 32`, and the mutation would move it.

## Smells

### S1, the unbound-neighbour centre fallback has no test

**Where**: `crates/ocelli-render/shaders/raycast.wgsl:210`. Stated in `docs/lld/render-graph.md:348` and F-296 decision 3.
**What**: returning 0.0 instead of the centre's modality value for a neighbour in an unbound brick passes all three GPU suites. F-296 decision 3 calls reading 0 "the defect this story removes". The comment above `culling_binds_the_gradient_neighbour_brick` derives the culled value 0.44721, but the test only asserts the bound case.
**Failure mechanism**: the fallback drives lit pixels during every incomplete progressive prefix, and on any future path that binds fewer than the gradient footprint. A later shader edit can change it unseen.
**Regression**: bind brick 0 only in the `culling_binds_the_gradient_neighbour_brick` rig and assert 0.44721.

### S2, ray frames allocate while the pyramid waits for budget, and the plan's frame claim is false

**Where**: `crates/ocelli-wasm/src/volume/lod.rs:153` calls `Volume::pyramid_bytes`, which builds a `Vec` in `pyramid_shapes`, `crates/ocelli-volume/src/levels.rs:363`. The claim is in `.claude/plans/F-120-design.md:256`.
**What**: `prepare_ray` calls `level_readout`, then `ensure_pyramid`, for every ray request. In the `Budget` state the residency stays `Pending`, so every frame recomputes `pyramid_bytes` and allocates. The first frame also runs `generate_pyramid` inside `volume_draw_rays`. The plan's boundary line says "none in the frame" and "selection runs on camera change, not per tick". Selection actually runs on every ray request, progressive advance ticks included. The selection buffers themselves do not reallocate.
**Why it matters**: HLD section 20 says "No allocation in the render loop". A residency held at budget allocates on every frame for its lifetime.
**Regression**: cache the byte count in `PyramidState::Pending`, or compute it without a `Vec`. Correct the plan sentence.

## Nitpicks

- **N1.** `docs/sprints/AS_BUILT.md:7762` says, in the F-120 entry, that F-296 "must widen the brick region". F-296 did that later in the same sprint. It now reads as pending work.
- **N2.** `crates/ocelli-wasm/src/volume/ray.rs:779` says a partial volume builds the ready list "off the frame path". `visible_keys` runs on the frame path. A worker residency is complete at construct, so the branch is unreachable today.
- **N3.** On a volume opened by the capacity retry, turning diffuse on can refuse `ray-capacity` because the gradient margin adds bricks. The appearance reply carries no `lod`, so the page shows only the generic refusal sentence. `use.html` does not mention this case. Its general sentence about refused edits still holds.

## Verified clean

- `select.rs`: the fifteen-axis test with an unnormalised cross axis is scale-invariant. `PARALLEL` only skips an axis, so it can only keep a brick. `brick_box` maps `[o - 0.5 - m, o + e - 0.5 + m]` through `level_centre` and then applies the guard in level 0 voxels. One sixteenth of a voxel at index 4096 is 128 `f32` ULP, checked. There is no `as` cast in any new Rust. The new WGSL casts are bounded: `i32(dim)` is below the texture limit, `vec3<u32>(clamp(...))` is non-negative, and `u32(other)` is guarded by `other >= 0`.
- `view_box`: the half extents `(n - 1) * mm / 2` match `column_offset = (1 - width) / 2` in `fit`. The depth half extent is the radius about `centre_world`, and the march runs from `-radius` for one diameter, `camera.first.w`.
- `select_level`: `<=`, lower index on a tie, refusal on non-finite spacing.
- `plan_binding`, readout words, `ensure_pyramid`: a budget refusal stays `Pending` and is rechecked. Generation and descriptor refusals are kept.
- Settle: runs after all of a frame's rows, after a reshow, and on both appearance outcomes. `remove_ray_row(release=false)` applies only inside a frame.
- The reply layout of 108 bytes with `LOD_AT = 92` matches `RAY_RECORD_BYTES` and `RAY_LOD_AT` in `volume-worker.js`. The state order matches `LodReadout::words`.
- Boundary: no new `wasm_bindgen` outside `ocelli-wasm`, no pixels cross, no `unsafe`, one tick per frame. Tier A was observed on GPU and browser. Tier B shares the WGSL and slot rule, and its browser case is blocked by the pre-existing `appearancePeerRollback`. Tier C keeps the 3D refusal with no readout.
- The F-297 reference rule was read in vtk.js 36.4.1 (`tools/oracle/node_modules`): `computeNormalForDensity` sets a clipped neighbour to 0.0, and `twoSidedLighting` negates a negative `n . L`. `updateVolumeInfoForGL` always sets the offset to 0, so texture 0 is data 0.
- S50 CI fix `07319b2a`: it only reorders `workflow-gate.sh` so the build runs before the receipt tests.
- Prose: the README, Use, More, CHANGELOG S51 lines, LLD volumes, render-graph and cache, AS_BUILT S51 and CURRENT_SPRINT claims about culling, the retry at zoom 2, 4 and 8, the refusal at zoom 8, the chip text, the clamp, the clip 0 and two-sided lighting all match the code and the browser run. The exceptions are N1 and S2's plan line.

## Limitations and handoff

- `verifyRayWitness` runs against a live witness only under the workflow gate observer. My direct `volume-ray.mjs` run did not create one, so its use of the staged verifier rests on the prior `gate --sprint` receipt for this tree.
- Tier B was not exercised. The vitest page tests and `ocelli-wasm` unit tests were not rerun. They rest on the prior receipt.
- Whether cornerstone3D 5.8.2 selects a norm16 or half-float texture for a given CT was not traced. The F-297 domain argument holds for the offset 0 shown above.
- Next: the implementer fixes D1, S1 and S2. A fresh independent pass then reviews the changed material and the new staged tree.
