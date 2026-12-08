# F-297 review, pass 4

**Reviewed**: staged tree `a92aee95150a0a1aa8f9850450c0276d3656fdbf` against HEAD `029a2fc4` (F-296), whole diff `git diff --cached 029a2fc4`. No unstaged paths at start or end. The one mutated file was restored from a backup in the reviewer's scratch subdirectory and `git diff --exit-code` on it returned 0. `git write-tree` after restore is still `a92aee95`.
**Author / reviewer**: author is the F-297 implementer, including every remediation. Reviewer is an independent Claude subagent that wrote neither F-297, nor any remediation, nor passes 1 to 3.
**Result**: 0 defects, 0 smells, 1 nitpick

## Acceptance challenged

- **Pass 3 D1 fix.** `.claude/plans/F-297-design.md:129` now reads "the F-256 and F-061 two-sided tests failed". Pass 3's M2 failing list (`volume_camera_lights_diffuse_two_sided_at_fixed_alpha`, F-256, and `light_against_the_gradient_lights_two_sided`, F-061) matches. The next bullet's "F-061's" is consistent with it.
- **Pass 3 N2 fix, recomputed.** numpy f32: `0.5 * 926 / sqrt(16 + 926^2)` is `0.49999532`, f64 `0.4999953352`. `0.5 * 574 / sqrt(16 + 574^2)` is `0.49998787` in f32. Bit distance between the two f32 values is exactly 250. The plan row at line 73 and `ray_gradient.rs:576` both say `0.49999532` in f32 and "250 f32 units". The inputs hold: `m(4, 41) = 16 - 164 + 2000 - 3000 = -1148`, stored 0 maps to modality -3000, so `gz = (-1148 + 3000) / 2 = +926`.
- **Read-stored-0 mutation, executed now** (the plan claims it is red, pass 3 did not run it). `return 0.0;` in `neighbour_modality` replaced by `return modality_stage_one(0.0);`. ray_gradient exit 101, only `a_clip_face_reads_modality_zero_like_the_reference` failed: "got 0.49999535, expected 0.49998787". The adapter's value is 1 f32 ULP above the hand f32 value, consistent with GPU `sqrt` and divide rounding, and about 250 ULP outside the test's 4 ULP tolerance. Restored.
- **AC2 rederived.** Slope -1, `m(4, 0) = -2016`, `m(4, 1) = -2012`, the -z neighbour clamps to the voxel, `gz = +2`, `gx = (m(5, 0) - m(3, 0)) / 2 = -4`, light `(0, 0, -1)`, `n . light = -2 / sqrt 20`. Two-sided pixel `0.2236068` in f32. Matches the test's expected expression.
- **Browser comment, `volume-ray.mjs:1296` to `:1300`.** `signedSlice` places column 0 at patient x 0 with column spacing 1.2 (`PixelSpacing 0.8\1.2`), identity rescale, so x >= 72 mm keeps voxel 60 first and removes voxel 59. Holds, see N1 for its unit wording.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now, start and end | `a92aee95...` both times |
| `bin/ocelli.sh test ocelli-render --test raycast -- --include-ignored --test-threads=1` | staged tree, real adapter, no tier C message in the log | now | exit 0, 42 passed |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | staged tree, real adapter | now | exit 0, 4 passed |
| `bin/ocelli.sh gate prose` | staged tree | now | exit 0, ALL GREEN, 2372 files |
| M1, clipped neighbour reads `modality_stage_one(0.0)`, ray_gradient | shader mutated, restored, diff exit 0 | now | exit 101, AC1 only, got `0.49999535` |
| f32 arithmetic for AC1, its stored-0 alternative and AC2 | `.venv/bin/python` numpy | now | as stated above |
| `git grep` over `README.md`, `use.html`, `more.html` for one-sided wording | staged tree | now | no stale lighting claim |
| Pass 3 M1 to M3 (camera light pinned, one-sided diffuse, HEAD shader) | pass 3 tree `3fc9c8d8` | prior receipt | unchanged code since, not re-run |

## Defects

None.

## Smells

None.

## Nitpicks

- **N1**, `examples/folder-viewer/tests/browser/volume-ray.mjs:1298` to `:1299`: "its x difference becomes about `(m(61) - 0) / 2` instead of 2" states per-voxel differences, while the shader divides by `2 * spacing`, 2.4 mm here, so the shader's interior x difference is about 1.67 per mm. Both sides omit the spacing and the sentence says "about", so the comparison it draws is right. Not blocking.
- Carried, not counted: pass 3 N1 (`raycast.rs` side alpha within 2 ULP with zero margin on this adapter), pass 3 N3, pass 2 N2 and N3.

## Verified clean

- **Pass 3 D1 and N2 closed**, with the values recomputed independently above.
- **Shader** `raycast.wgsl`: header comment, `neighbour_modality` (clip test on the unclamped neighbour point before the `edge == 0` and brick lookups, returning 0), `modality_difference`, `shade_of` two-sided with `abs`, and `voxel_sample` computing `voi_stages(modality_stage_one(stored))` once and passing the centre modality as the unbound-brick fallback. The comment that `lut_chain` is `voi_stages(modality_stage_one(...))` agrees with the call it replaces. No new `as` cast, binding or uniform.
- **Tests**: `first_opaque` (128 opaque, the next voxel 131.48 maps to 131 clear), `RampRig`, `rescaled` (LINEAR_EXACT width 256), AC1 and AC2 expected values, the renamed F-256 and F-061 cases and their comments, the CPU two-sided assertion, and the shader text assertions in `a_volume_mip_is_not_the_composite_ray`, which match the shader lines verbatim.
- **LLD** `docs/lld/render-graph.md:343` to `:357` and the contributor list, against the shader.
- **Plan**: Reference, decisions 1 and 5, Problem, Scope, AC1 and AC2 rows, Approach, Verification, Testing table and Implementation record.
- **User docs**: `README.md`, `use.html`, `more.html` make no one-sided or gradient-domain claim the diff falsifies.
- **Boundary and tier**: shader and tests only, no `unsafe`, no `wasm-bindgen`, no new submit.

## Limitations and handoff

- Browser case `volume-ray.mjs` not run, by instruction, so AC5 rests on the implementer's receipt. Tier B not exercised.
- `--latency` and `gate gpu` not re-run this pass.
- The vtk.js two-sided default rests on pass 2's reading of the reference, not re-read here.
- This is a clean bounded review of the staged tree. It is not a verify receipt or sprint readiness.
