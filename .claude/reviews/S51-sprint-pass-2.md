# S51 review, sprint pass 2

**Reviewed**: staged tree `ed2cd2f8ac2199289ef250564c80ea4f9d4bbc8e`, HEAD `bf66921f` plus staged changes. Sprint diff `git diff --cached 7fea75e6`. Remediation `git diff --cached HEAD`. `git write-tree` gave the same hash before and after the pass. No unstaged paths before or after. This report is the only file the pass wrote.
**Author / reviewer**: authors are the S51 implementers and the pass 1 remediator. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the sprint's code, plans, per-story reviews, pass 1 or its remediation.
**Result**: 2 defects, 1 smell, 4 nitpicks

## Acceptance challenged

- **Pass 1 D1, a seam neighbour read as modality.** With `m = 2 v - 3000`, `v(4, z) = 2016 - 4 z`. That gives m(63) = 528, m(64) = 520, m(127) = 16 and m(128) = 8. The central differences are `(8, 0, -8)`, `n . light = 8 / sqrt 128 = 0.70711` and the pixel is 0.35355 at all four voxels, which matches the test. Replacing `modality_stage_one(load_brick(u32(other), local))` with `load_brick(u32(other), local)` turns the new test red at z 63, with 0.4999573 against 0.35355338. **Closed.**
- **Pass 1 S1, the unbound-neighbour fallback.** The centre is v(63, 4) = 2236. Reading the centre for x 64 gives an x difference of (2236 - 2232) / 2 = 2 and a z difference of -4, so the pixel is `0.5 * 4 / sqrt 20 = 0.44721`, which matches the test. With the fallback returning 0.0 the test goes red: 0.0017921032 against 0.4472136. **Closed.** The comment above the test predicts this mutant wrongly, see D1 below.
- **Pass 1 S2, frame allocation while waiting on budget.** `ensure_pyramid` (`lod.rs:158`) now reads `PyramidState::Pending(_, Option<u64>)` and compares integers. `resident_bytes` is a fold. `level_readout`'s `select_level`, `brick_grid_at` and `select_bricks` (`select.rs:167`, `:200`) write into the caller buffer and allocate nothing. `prepare_ray` reserves `ray_keys` to the level 0 grid, which does nothing once the buffer is sized. **Closed** for the steady path and the budget-waiting path.
- **Can the cached byte count go stale?** `pyramid_bytes` depends only on `level(0).dims` and `voxel` (`levels.rs:225`). `PyramidState::new` runs at `volume.rs:2581`, after every slice is placed. Nothing writes `Residency::volume` after construction except `generate_pyramid` (`lod.rs:176`), and that call moves the state out of `Pending`. The only `get_mut` on `residencies` is `release`, which touches holds and cells. **It cannot go stale.** The `None => Refused` mapping is the same as before the change.
- **Cross-story check, F-296 x F-297 on the unbound branch.** Pass 1's D1 regression covered the other-brick branch only. I passed the stored centre instead of the modality centre to the three `modality_difference` calls, which changes only the unbound and `edge == 0` fallbacks. All three GPU suites stayed green. This is S1 below.
- **Earlier receipt verifier fix.** Removing `raw.residentBricks === raw.totalBricks` turned 1 of the 14 node tests red. I restored the file and confirmed it is byte-identical to the index.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | ed2cd2f8, real adapter | now | 0, 6 passed |
| same, `--test raycast` | ed2cd2f8, real adapter | now | 0, 42 passed |
| same, `--test ray_selection` | ed2cd2f8, real adapter | now | 0, 2 passed |
| `cargo test -p ocelli-wasm --features volume-worker --lib volume::` | ed2cd2f8 | now | 0, 183 passed, 21 ignored (GPU, D-04), includes `the_ray_readout_waits_for_budget` |
| `bin/ocelli.sh test ocelli-volume` | ed2cd2f8 | now | 0, 204 passed |
| `node --test .../volume-ray-case-receipts.test.mjs` | ed2cd2f8 | now | 0, 14 pass |
| `bin/ocelli.sh gate prose` | ed2cd2f8 | now | 0, 2374 files clean |
| Mutation: other-brick neighbour read as stored, `raycast.wgsl` `neighbour_modality` | now | now | 101, `a_neighbour_across_a_seam_is_read_as_modality` red, restored, `cmp` with `git show :path` equal |
| Mutation: unbound neighbour returns 0.0 | now | now | 101, `an_unbound_neighbour_reads_the_centre_sample` red, got 0.0017921, restored, equal |
| Mutation: stored centre passed to the three `modality_difference` calls | now | now | **0** on ray_gradient (6), raycast (42) and ray_selection (2), restored, equal |
| Mutation: receipt completeness check dropped | `volume-ray-case-receipts.mjs` | now | 1, 13 pass 1 fail, restored, equal |
| `gate --sprint` with 37 gates, and `compare gate` over 74 views | ed2cd2f8 | prior receipt, not mine | viewer-browser passed on rerun after an S50 MPEG-2 race, compare green |

## Defects

### D1, the new test comments carry wrong hand-derived values

**Where**: `crates/ocelli-render/tests/ray_gradient.rs:343-344` and `:649-651`.
**What**: The comment at :343 says that reading the unbound neighbour as 0 "gives an x difference near -880 and a pixel near 0.5". On the x ramp the -x neighbour is v(62, 4) = 2232. The x difference is therefore (0 - 2232) / 2 = -1116. The light is along z, so `|n . light| = 4 / sqrt(1116^2 + 16)` and the pixel is 0.0017921, close to 0, not 0.5. The mutation run printed `got 0.0017921032`. The -880 and 0.5 were copied from the z-ramp header at :21-22, where they are correct. The comment at :649 says the voxel in front is at "index 136". LINEAR_EXACT gives `(8 / 256 + 0.5) * 255 = 135.47`, and `table_index` rounds half up (`graph.rs:1041`) to 135. The comment at :650-651 says the z difference is "near -620" from a neighbour of "about 1760, against a centre near 520". A central difference does not read the centre. At z 64 the mutant gives (512 - 1764) / 2 = -626. At z 63, the voxel where the test failed, it gives (1760 - 536) / 2 = +612.
**Why it is wrong**: HLD 27.2 and CLAUDE.md treat hand-computed values as the independent evidence for pixel arithmetic. Microscope section 3 counts a false claim in prose as a defect. The next reader who checks the fixture against this comment will be checking against wrong numbers.
**Evidence**: the S1 mutation output above, and the arithmetic in this finding.
**Scope and regression**: the defect is in comments only. Both tests still assert the correct values and both turn red under their mutants. To fix it, change :343-344 to "an x difference of -1116 and a pixel near 0.0018", :649 to "index 135", and state the mutant's difference for one named voxel.

### D2, the F-120 plan still says selection runs on camera change

**Where**: `.claude/plans/F-120-design.md:103`, decision 7, "This story calls it on camera change."
**What**: The remediation corrected `:256` to say "selection runs on every ray request into it", which matches `prepare_ray` (`ray.rs:399`): it calls `level_readout` and `visible_keys` on every request, including steady repeats and progressive ticks. The plan now contradicts itself. Decision 7 still makes the claim that pass 1 S2 identified as false.
**Why it is wrong**: microscope section 3. A plan that contradicts itself is still wrong in one of the two places.
**Scope and regression**: prose only. Replace the sentence with "This story calls it on every ray request".

## Smells

### S1, the unbound fallback's modality domain has no test

**Where**: `crates/ocelli-render/shaders/raycast.wgsl` `voxel_sample`, where `modality` is passed as `centre` into the three `modality_difference` calls. The rule is in `neighbour_modality` (`if (other < 0) { return centre; }`).
**What**: If the stored sample is passed as the centre instead of the modality sample, all three GPU suites still pass. The new `an_unbound_neighbour_reads_the_centre_sample` uses `chain`, which has identity rescale, where stored equals modality. Pass 1's D1 was the same identity-only gap on the other-brick branch. This is that gap on the branch next to it.
**Failure mechanism**: on a CT with intercept -1024, a neighbour in an unbound brick would read a value 1024 too high. That produces a gradient spike of about 512 per mm at every edge of the bound prefix while progressive reveal is incomplete. F-297 decision 1 forbids this: one modality stage for every neighbour, PS3.3 C.11.1.
**Regression**: run the unbound case through `rescaled(m_centre, 2.0, -3000.0)` and assert the same 0.44721.

## Nitpicks

- **N1.** `docs/sprints/AS_BUILT.md:7813-7815`, the F-296 note says "vtk.js reads 0 for a clipped gradient neighbour and Ocelli does not ... raised to the operator". F-297 closed that later in S51. This is the same class as pass 1 N1, which the remediation fixed for the F-120 entry only.
- **N2.** `crates/ocelli-wasm/src/volume/lod.rs:199-200`, the `level_readout` doc says the pre-sized buffer means "no frame allocates". On the first ray, this same function generates the pyramid. The plan's `:256` states that correctly.
- **N3, a per-frame allocation the caller asked about.** Every frame that rebinds allocates `bricks` (`ray.rs:818`) and `flags` (`ray.rs:825`, `dims[2]` words) in `stage_ready_bricks`, and `bind_volume_ray` builds a new bind group. Before S51 only progressive advance ticks rebound. Since F-120 a camera request that changes the visible set also rebinds, so an orbit or pan drag over a culled volume allocates on most frames. The plan's "none in a steady frame" excludes these frames, so the plan is accurate. It is still a narrower rule than HLD section 20's "no allocation in the render loop". `flags` is always zeros and could be pre-sized with the selection buffers. This is left to the operator. I did not find any other per-frame allocation on the steady or budget-waiting ray path.
- **N4.** Pass 1 N3 is unchanged by design. A diffuse change on a volume opened by the capacity retry can refuse `ray-capacity` without an `lod` in the reply.

## Verified clean

- The arithmetic in both new tests' asserted values, derived above, and their window and opacity setup. `first_opaque` is opaque up to index 128, and the front neighbour's index 135 is clear.
- `PyramidState::new` and the `ensure_pyramid` match: the budget test `the_ray_readout_waits_for_budget` still covers the refusal and the later success. The selection test checks that the byte growth of 264 is applied once.
- The amended plan `:256` and `docs/lld/volumes.md:202-205` now match the code.
- The `ray.rs:779` comment (pass 1 N2) is true. `visible_keys` is on the frame path, and `construct` completes every residency.
- The AS_BUILT F-120 note (pass 1 N1) is corrected.
- The receipt verifier: completeness on every frame, both bricks on the fitted and reset frames, and three new rejection rows plus one acceptance row. The completeness mutation went red.
- Fresh sweep of cross-story composition. `RayAppearance::footprint` uses `Gradient` exactly when diffuse is above 0. With diffuse 0, `shade_of` returns the ambient term alone and never reads the neighbours' gradient. The render-graph LLD sentence "only while the progressive prefix is incomplete" holds, because the margin selection binds every neighbour of a reached voxel and the prefix is the only truncation. The clip test runs before the brick lookup, so a clipped neighbour reads 0 whether or not its brick is bound, as pass 1 found.
- README, use.html, more.html, CHANGELOG S51 lines and LLD render-graph, volumes and cache S51 lines, re-read against the code. I found nothing false beyond the findings above. The browser-observed claims (retry at zoom 2, 4 and 8, chip text, refusal at zoom 8) rest on pass 1's live run and the prior gate receipt.

## Limitations and handoff

- No browser case was rerun in this pass. Tier B was not exercised. Its browser case remains blocked by the pre-existing `appearancePeerRollback`.
- `gate --sprint` and `gate --all` were not run, as the brief's disk constraints require. Those results are the prior receipts named above.
- The adjacent case of an other-brick neighbour read from the home slot was not mutated.
- Next: the implementer fixes D1, D2 and S1, then optionally N1 to N3. A fresh independent pass 3 reviews the new staged tree.
