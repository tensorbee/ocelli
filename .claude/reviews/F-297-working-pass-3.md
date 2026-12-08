# F-297 review, pass 3

**Reviewed**: staged tree `3fc9c8d8efa641003af9b6bdc85f78bc9b8ed8fd` against HEAD `029a2fc4` (F-296). Changed material since pass 2 read from `git diff f162dac3 3fc9c8d8`: the plan, `ray_gradient.rs` and `raycast.rs`. No unstaged paths at start or end. Every mutated file was restored from a backup copy in the reviewer's scratch subdirectory and `git diff --exit-code` on it returned 0.
**Author / reviewer**: author is the F-297 implementer, including the pass 1 and pass 2 remediations. Reviewer is an independent Claude subagent that wrote neither F-297 nor any remediation, and did not write passes 1 or 2.
**Result**: 1 defect, 0 smells, 3 nitpicks

## Acceptance challenged

- **The azimuth 90 case (pass 2 D3)**, `volume_camera_lights_diffuse_two_sided_at_fixed_alpha`. Volume `[1, 1, 3]`, spacing 1, stored 100, 255, 0, identity rescale, LINEAR_EXACT centre 127.5 width 255, so the centre displays 1.0 at index 255 and is the only opaque voxel, at 0.5. Gradient: x and y neighbours clamp to the voxel itself, so `gx = gy = 0`, and `gz = (0 - 100) / 2 = -50`, so `n = (0, 0, -1)`.
  - **Colour 0.** At azimuth 90 `VolumeRayCamera::fit` takes the exact table branch `(sin, cos) = (1, 0)`, so `forward = (1, 0, 0)` and `light_in_volume = -forward = (-1, -0, -0)`. `dot(n, light) = 0 * -1 + 0 * -0 + -1 * -0 = +0`, `abs` keeps `+0`, ambient is 0 (`diffuse_only`), so shade and colour are exactly `+0`. A light pinned to `(0, 0, -1)` gives `|n . L| = 1` and colour equal to the alpha.
  - **Alpha 2 ULP below 0.5.** Diameter `sqrt 11`, radius `1.6583124`. The ray starts at `centre_index - radius * forward`, so `start.x = f32(-1.6583124)` and velocity is `(1, 0, 0)` exactly, with y and z velocity 0 and inside their slabs. The centre's chord is `(0.5 - start.x) - (-0.5 - start.x)` in f32: `2.1583123 - 1.1583124 = 0.9999999` (`1 - 2^-23`), because the two terms round at different exponents. That is not 1, so `voxel_sample` applies `1 - pow(1 - 0.5, 0.9999999)`. In f32 `pow(0.5, 1 - 2^-23)` rounds to `0.5 + 2^-24` and `1 -` that is `0.5 - 2^-24 = 0.49999994`, two f32 ULP below 0.5 in the lower binade (Python numpy f32, both the direct and `exp2(y log2 x)` forms). At azimuth 0 the same chord is `2.1583123 - 1.1583123`, exactly 1, because `start.z = f32(-0.6583124)` rounds differently, so `pow` is skipped and the alpha is exact, which is why the loop's `assert_ray` holds there. The adapter's observed alpha is `0.49999994` (the pinned-light mutation's failure message prints colour = alpha times 1). The comment's explanation holds.
  - **Mutation.** `ray_camera.rs:216` changed to `light_in_volume: [0.0, 0.0, -1.0]`: raycast exit 101, only `volume_camera_lights_diffuse_two_sided_at_fixed_alpha` failed, at `raycast.rs:834`, "side colour 0.49999994". Restored, diff empty. Pass 2's M4 found nothing red under this mutation, so D3 is closed.
  - **Restore to azimuth 0.** Required and present: the later unlit check uses `assert_ray`, which demands exact alpha, and azimuth 90's alpha is 2 ULP off.
- **AC2 on the F-296 shader (pass 2 D1)**. Swapped in `git show HEAD:crates/ocelli-render/shaders/raycast.wgsl`: `a_normal_facing_away_is_lit_two_sided` ok, AC1 failed with `0.35355338`, the seam and culling cases ok. The corrected sentence and the "Both passed on the F-296 shader" sentence both match.
- **One-sided diffuse**, `abs(dot(n, light))` to `max(dot(n, light), 0.0)`: ray_gradient exit 101 (`a_normal_facing_away_is_lit_two_sided`), raycast exit 101 (`a_volume_mip_is_not_the_composite_ray`, `light_against_the_gradient_lights_two_sided`, `volume_camera_lights_diffuse_two_sided_at_fixed_alpha`). This exposes D1 below.
- **AC1 alternative values (pass 2 D2)**. f32: expected `0.49998787`, stored-0 alternative `0.49999532`, 250 f32 units apart. f64: `0.49998786`, `0.4999953352`.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now | `3fc9c8d8...` |
| `bin/ocelli.sh test ocelli-render --test raycast -- --include-ignored --test-threads=1` | staged tree, real adapter (no tier C message) | now | exit 0, 42 passed |
| `bin/ocelli.sh test ocelli-render --test ray_gradient -- --include-ignored --test-threads=1` | staged tree | now | exit 0, 4 passed |
| `bin/ocelli.sh gate gpu` | staged tree | now | exit 0. Includes ray_gradient 4, ray_selection 1, raycast 24 passed |
| `bin/ocelli.sh clippy ocelli-render` | staged tree | now | exit 0 |
| `bin/ocelli.sh gate prose` | staged tree | now | exit 0, ALL GREEN, 2371 files |
| M1, camera light pinned `[0.0, 0.0, -1.0]`, raycast | `ray_camera.rs` mutated, restored, diff exit 0 | now | exit 101, the azimuth 90 assertion, side colour `0.49999994` |
| M2, one-sided `max(dot(n, light), 0.0)`, raycast and ray_gradient | shader mutated, restored, diff exit 0 | now | both exit 101, failing tests listed above |
| M3, HEAD shader, ray_gradient | shader swapped, restored, diff exit 0 | now | exit 101, only AC1, `0.35355338` |
| f32 arithmetic for the chord, alpha and AC1 values | `.venv/bin/python` numpy | now | as stated above |
| `git log -S` for the two renamed tests | history | now | `light_against_the_gradient_zeroes_the_colour` from `640f7b92` F-061, `volume_camera_changes_diffuse_direction_at_fixed_alpha` from `b0f97457` F-256 |

## Defects

### D1, the Implementation record calls an F-061 test an F-256 test

**Where**: `.claude/plans/F-297-design.md:129`
**What**: "one-sided diffuse `max(dot(n, light), 0.0)` (AC2 read 0, and both F-256 two-sided tests failed)". Under that mutation exactly two lighting tests in `raycast.rs` fail besides the text assertion: `volume_camera_lights_diffuse_two_sided_at_fixed_alpha`, from F-256, and `light_against_the_gradient_lights_two_sided`, from F-061. The very next bullet at line 130 names the second one "F-061's". There is one F-256 two-sided test, not two.
**Why it is wrong**: microscope section 3, a checkable sentence the tree contradicts, and the record contradicts itself one line later.
**Evidence**: M2 failing-test list, and `git log -S` attributing each test.
**Scope and regression**: prose only, present in pass 2's tree too and missed there. Write "the F-256 and F-061 two-sided tests failed", or drop the label.

## Smells

None.

## Nitpicks

- **N1**, `crates/ocelli-render/tests/raycast.rs:838` to `:842`: the side alpha check has zero margin on this adapter, observed exactly 2 ULP below 0.5. WGSL's `pow` accuracy is inherited from `exp2(y * log2(x))`, so another backend may round `pow(0.5, 1 - 2^-23)` one ULP the other way, landing at 4 ULP and failing a correct shader. The alpha is incidental to what the case proves, the colour is the discriminating check. A looser alpha bound would keep the case portable. Unconfirmed on another adapter.
- **N2**, `.claude/plans/F-297-design.md:73` and `crates/ocelli-render/tests/ray_gradient.rs:576`: `0.49999533` is the f64 value `0.4999953352` truncated. Rounded it is `0.49999534`, and the f32 value is `0.49999532`. The neighbouring expected value `0.49998787` is the f32 one. The "250 f32 units" figure is right.
- **N3**, `crates/ocelli-render/tests/raycast.rs:1512` to `:1515`: `x * |-1| == x` holds for every finite x, so it documents the rule and cannot fail. It was pass 2's suggested remedy and reads correctly, so this is noted, not raised.
- Carried, not counted: pass 2 N2 (`ray_selection.rs:422` "so"), pass 2 N3 (no fixture separates the neighbour's unclamped and clamped clip point).

## Verified clean

- **Pass 2 D1 closed.** The record no longer claims AC2 is red on the F-296 shader, and M3 confirms what it now says.
- **Pass 2 D2 closed.** The plan row and the test comment give `0.49999533` and "about 250 f32 units", matching the f32 computation within N2's rounding.
- **Pass 2 D3 closed.** The azimuth 90 case goes red when the light ignores the camera (M1). The colour 0 and the 2 ULP alpha are both derived by hand above from `fit` and the shader's chord and opacity correction, and match the adapter.
- **Pass 2 D4 closed.** The CPU comment and assertion at `raycast.rs:1511` state the two-sided rule, and `git grep "Dot -1 contributes"` finds nothing.
- **Pass 2 N1 closed.** `ray_gradient.rs:15` says modality samples equal to stored under identity rescale.
- **New prose in the remediation.** The azimuth 90 comment (`raycast.rs:824` to `:827`), the plan's added azimuth 90 sentence at line 130 and the corrected AC2 sentence at line 129 were each executed and hold.
- **Unchanged-since-pass-2 prose re-read.** The plan's decision 1 and 5, Problem, Scope, Approach, Verification and Testing rows, the AC1 and AC2 derivations, the `first_opaque` doc comment (table index adds 0.5 and floors, so 127.5 gives 128 and 131.48 gives 131), the ray_gradient header, the F-256 test's opacity-table comment (stored 100 displays at index 100, stored 0 at 0, both clear), and the LLD shading paragraph at `docs/lld/render-graph.md:343` to `:357`. No other doc or source under `docs` (excluding `docs/hld`), `README.md`, `examples/folder-viewer/src` or `crates/ocelli-render` states the one-sided rule (`git grep` for `max(0`, `one-sided`, `zeroes the colour`).
- **Boundary and tier.** No change since pass 2 outside tests and the plan. No `unsafe`, no wasm-bindgen, no binding or uniform change.

## Limitations and handoff

- Browser case `volume-ray.mjs` not run, by instruction. Tier B not exercised, which is where N1 would show if anywhere.
- `--latency` not run.
- The two-sided rule rests on pass 2's reading of the vtk.js source. This pass did not re-read the reference.
- Next owner: the implementer fixes D1, a one-word prose edit, then a fresh independent pass reviews that change. The nitpicks do not block.
