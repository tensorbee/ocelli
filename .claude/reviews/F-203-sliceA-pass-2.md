# F-203 slice A review, pass 2

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD 9f4f42c5 (F-203, slice A fix round 1) against HEAD~1 ce119820, `git write-tree` 164a2ac98bfb27aab978c7a4a0dbf9b25df4082d, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0)
**Author / reviewer**: implementer GLM per the commit context (not independently established). Reviewer Claude Opus 5.5 as an independent subagent. It did not write the diff or the fix.
**Result**: 0 defects, 1 smell, 4 nitpicks

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout. Logs in this directory.

| Command | Exit and observation |
|---------|----------------------|
| `cargo test -p ocelli-volume` | 0, 145 passed, 0 failed (test.log) |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 (clippy.log) |
| `cargo check -p ocelli-volume --target wasm32-unknown-unknown` | 0 (wasm.log) |
| `rustfmt --check --edition 2024` over the five .rs files changed by HEAD | 0 (fmt.log) |
| `bin/ocelli.sh gate docs` | 0 (gate-docs.log) |
| `bin/ocelli.sh gate nostd` | 0 (gate-nostd.log) |
| `bin/ocelli.sh gate prose` | 0 (gate-prose.log) |
| reviewer repro `review_pass2.rs`, copied into tests, run, removed | 0, 4 passed |
| reviewer repro `review_p3.rs` on HEAD, then under mutation P3 | 0 on HEAD, 101 under P3 |
| `mutate2.py`, 13 mutations, each on a backup copy, restored and `cmp`'d | 0 (mutations.txt) |
| `git diff --quiet HEAD` at the end | 0 |

## Hand recomputation, independent of the code

- **D1 repro, Fixture N rotated 20 degrees about z.** PS3.3 C.7.6.2.1-1 with PixelSpacing `0.8\1.6` (Table C.7-10, adjacent columns 1.6 mm apart): P = IPP + i * 1.6 * X + j * 0.8 * Y. X = (cos 20, sin 20, 0) = (0.9396926, 0.3420201, 0). Image pixel (3, 0) of slice 1 is voxel (3, 0, 1), value 100 + 0 + 3 = 103, at (0, 0, 10) + 4.8 * X = (4.5105246, 1.6416967, 10.0). The axial plane equation now names (4.5105, 1.6417, 10.0000). Agrees.
- **Reviewer case, Fixture X: Fixture N rotated 30 degrees about x, coronal.** X = (1, 0, 0), Y = (0, cos 30, sin 30) = (0, 0.866025, 0.5), normal X cross Y = (0, -0.5, 0.866025), slice k at 10k times the normal. Coronal camera normal viewRight cross viewUp = (1,0,0) x (0,0,1) = (0, -1, 0). Its absolute dots with the volume axes are 0, 0.866 and 0.5, so the still axis is volume axis 1 (the in-plane row direction), not the slice axis. Row axis nearest (1,0,0) is axis 0, unflipped. Column axis 2 against -viewUp (0,0,-1) dots to -0.866, so it flips and `column` must be -(0, -0.5, 0.866025) = (0, 0.5, -0.866025). At index 1: pixel (c, r) is voxel (c, 1, 2 - r). Pixel (3, 0) is voxel (3, 1, 2) = 213 at IPP_2 + 4.8 X + 0.8 Y = (0, -10, 17.320508) + (4.8, 0, 0) + (0, 0.692820, 0.4) = (4.8, -9.307180, 17.720508). Pixel (1, 2) is voxel (1, 1, 0) = 11 at (1.6, 0.692820, 0.4). The plane equation printed exactly these two points, pixel (1, 1) reads 111 and `sample_world` at its equation point returns Present(111.0). The camera-vector equation pass 1 found would have named (1.6, -9.307180, -2.279492) for pixel (1, 2), outside the volume. The plane's equation names the sampled location.
- **Fixture S, the S1 fixture.** IOP `0\1\0\0\0\-1`, normal (-1, 0, 0). Patient axial camera normal (1,0,0) x (0,-1,0) = (0, 0, -1), nearest volume axis 1. Row axis nearest (1,0,0) excluding 1 is axis 2, direction (-1,0,0), so it flips. Pixel (c, r) is voxel (r, 1, 2 - c), pixel (0, 0) = 210, pixel (2, 0) = 10. Agrees with the new test.
- **Still index step.** Fixture N axial at indices 0, 1, 2: every sample Present, pixel (2, 1) reads 12, 112, 212, origin delta (0, 0, 10) per step, projected on the plane normal row cross column 10.0, the projected IPP gap. Fixture X coronal at 0, 1, 2: every sample Present, origin delta (0, 0.692820, 0.4) = 0.8 * Y per step, projected on the plane normal 0.8, the PixelSpacing row step of the still axis. Fixture N sagittal at 0 and at the last index 3 accepted with origin x 0 and 4.8. Refused with `PlaneOutOfRange`: sagittal 3.0000001 and -1e-9 (axis 0), axial +inf (axis 2), acquired 3.0 (axis 2), Fixture X coronal 3.0 (axis 1).

## Disposition of pass 1

| Pass 1 | Status | Evidence |
|--------|--------|----------|
| D1, camera axes in the plane equation | Closed | ortho.rs:426-428 and :491-492 return the signed volume axes. Recomputed above, plus Fixture X. Mutation P1 (revert to the camera vectors) is red on `the_named_plane_equation_names_the_sampled_point_on_a_rotated_acquisition`. The column half of the fix is not guarded, see S4. |
| S1, row flip unexecuted | Closed | M7 red on `patient_axial_and_coronal_planes_flip_the_row_axis_of_a_sagittal_acquisition`, values recomputed above. |
| S2, intercept agreement unguarded | Closed | M23 red on `group_planes_refuses_an_intercept_disagreement`. |
| S3, no still index | Closed | `named_plane(volume, name, index)` at ortho.rs:377, `oblique_plane` without an index, per the lead ruling. Out-of-range refusal at both ends is tested, P5 and P6 red. The ruling did not answer whether a step counts in volume index order or display order. The code and its doc choose volume index order, which slice B must state for its step control (not a finding here). |
| N1, ModalityDisagreement doc | Closed | lib.rs variant doc now names slope and intercept only. |
| N2, identity arrival order | Closed | M28 now red on `plane_only_assembly_matches_the_decoded_path` itself. |
| N3, "missing" in frame_plane doc | Closed | frames.rs doc now says non-finite. |

## Defects

None.

## Smells

### S4, Smell. The sign of `NamedPlane::column` on a flipped column axis passes both ways

- **Where**: crates/ocelli-volume/src/ortho.rs:427-428, `column_direction = volume.direction.col(column_axis) * (if flip_along_column { -1.0 } else { 1.0 })`.
- **What**: mutation P3, dropping that sign, survives the whole suite. No test asserts `column` or evaluates the plane equation at a row r > 0 on a plane whose column axis is flipped. The D1 regression test evaluates its first point at r = 0 (the `0.0 * axial.image.row_mm` term) and its interior point on Fixture R, whose column axis is not flipped. Fixture S's flipped axis is the row axis.
- **Why it matters**: this is the sprint's defect class, and the flipped column is the common case. Every sagittal and coronal plane of an ordinary axial stack flips volume axis 2 to put superior at the top. Under P3, Fixture N sagittal at index 2 still shows voxel (2, 1, 1) = 112 at pixel (1, 1), but the equation names (3.2, 0.8, 30.0) instead of (3.2, 0.8, 10.0), outside the volume (review_p3.rs, red under P3). Slice B's probe (AC8) and edge letters (AC6) read exactly this vector.
- **Smallest regression**: on Fixture N sagittal at index 2, assert `column` = (0, 0, -1) and that the equation at pixel (1, 1) equals `voxel_world([2, 1, 1])` = (3.2, 0.8, 10.0). Fixture X coronal above is a second, oblique, row.

## Nitpicks

### N4, Nitpick. oblique_plane's non-finite angle refusal is untested

- ortho.rs:542. Mutation P10 (guard removed) survives. Without it `f64::max` drops the NaN projections, so the grid is 1 by 1 with a NaN origin and `oblique_plane` returns Ok, contradicting its doc. `reslice_oblique` refuses the NaN origin downstream with the same `ObliquePlane` name, so no consumer sees a different result today. One `oblique_plane(&volume, Axial, f64::NAN, 0.0)` assertion closes it.

### N5, Nitpick. A fractional still index is accepted and unpinned

- ortho.rs:377-405. `index: f64` accepts 1.5, giving a trilinear plane between slices, and nothing pins that the image and the origin use the same value. Mutation P8 (reslice at the rounded index, origin at the raw one) survives, and it would put the equation half a slice from the pixels. Every caller steps integers. Either take an integral index or add one fractional row.

### N6, Nitpick. Test comments describe a centre rounding slice A no longer performs

- mpr_planes.rs:298 and :597, coronal_acquisition.rs:157 and :176 say "the centre index" and "the half-up rounding of 1.5" while the tests now pass 2.0 and 1.0 literally. The centre default and its rounding move to slice B's caller, which needs its own rounding fixture, since pass 1's M10 no longer has a target in this crate.

### N7, Nitpick. The plan body still states the superseded signatures

- /Users/atulsharma/Documents/projects/tensorbee/ocelli/.claude/plans/F-203-design.md:650 (`named_plane(volume, name)`), :689 (`oblique_plane` with `index`), and the AC2 row at :1092 and fixture at :1441 (the base k = 0 row, now removed from the test). The final ruling supersedes them but is not carried into the body. Lead-owned, outside this diff.

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| M7 | named plane row flip dropped | red | patient_axial_and_coronal_planes_flip_the_row_axis_of_a_sagittal_acquisition |
| M23 | intercept agreement dropped | red | group_planes_refuses_an_intercept_disagreement |
| M28 | plane-only path skips the sort | red | plane_only_assembly_matches_the_decoded_path and 7 others |
| P1 | D1 reverted, camera vectors returned | red | the_named_plane_equation_names_the_sampled_point_on_a_rotated_acquisition |
| P2 | row direction drops the flip sign | red | patient_axial_and_coronal_planes_flip_the_row_axis_of_a_sagittal_acquisition |
| P3 | column direction drops the flip sign | SURVIVED | none, S4 |
| P4 | column direction built from row cross still | red | the rotated-acquisition and sagittal-acquisition tests |
| P5 | in_range refuses the last slice | red | ortho_planes_follow_the_volume_axes and 3 others |
| P6 | in_range refuses index 0 | red | named_planes_stay_ortho and 7 others |
| P7 | origin ignores the still index | red | ac6, coronal acquisition, rotated and sagittal acquisition tests |
| P8 | reslice at the rounded index, origin at the raw one | SURVIVED | none, N5 |
| P9 | still index counted from the far end | red | ac6, coronal acquisition, sagittal acquisition, named_plane_refuses_an_out_of_range_still_index |
| P10 | oblique non-finite angle guard removed | SURVIVED | none, N4 |

## Verified clean

- The fix uses `volume.direction` columns, which are orthonormal because `Volume::construct` refuses shear (`ShearedVolume`), so one output step along `row` moves exactly `column_mm` in patient space.
- The still index reaches `Volume::reslice` unchanged, so the out-of-range refusal is the existing `in_range` (inclusive at both ends, non-finite refused) and the `PlaneOutOfRange` axis is the resolved volume axis.
- The inner `let index` in the sample loop shadows the parameter only inside the loop block, and the origin loop after it reads the parameter.
- No new `as` cast, `unsafe` or `#[allow]` in the fix. No rounding decision was added. The one removed (centre index) is noted in N6.
- docs/lld/volumes.md "Named planes" and "The user oblique" checked sentence by sentence against ortho.rs. True.
- The three named-plane test fixtures cite PS3.3 C.7.6.2.1-1 and Table C.7-10 and every expected value recomputed above from the standard, not from output.

## Limitations and handoff

Slice B (worker, probe, edge letters, every tier draw, the browser rows) is outside this diff. No GPU evidence. The step order question (volume index order against display order) is open for slice B.

## Counts

F-203 slice A, pass 2: 0 defects, 1 smell, 4 nitpicks.

## Verdict

Not clean. S4 blocks. The nitpicks do not.
