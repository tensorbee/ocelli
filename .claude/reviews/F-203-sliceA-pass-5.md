# F-203 slice A review, pass 5

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD e3daf4f4 (F-203, slice A pass 4 regression, sagittal and axial step with the still index) for the S6 repair against HEAD~1 65017a04, and the whole slice `git diff ce119820~1 HEAD -- crates/ocelli-volume docs/lld/volumes.md` for the final read. `git write-tree` 9f75509a2ae5d5cc4cfb29f85fc836f2dd1d6a7e before and after the pass, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0). This record is the only new path and it is not staged.
**Author / reviewer**: the S6 regression is by the coordinator per the brief, not independently established. The slice is by the implementer per the earlier records. Reviewer Claude Opus 5.5 as an independent subagent. It wrote neither the slice nor the regression. The regression reproduces the pass 4 reviewer repro `review_s6.rs`, so the six expected values were derived by a previous pass of this review loop and recomputed independently here.
**Result**: 0 defects, 2 smells, 2 nitpicks

## Disposition of pass 4

| Pass 4 | Status | Evidence |
|--------|--------|----------|
| S6, the sagittal and axial arms of `named_plane` ignore the still index in every test | Closed | `the_sagittal_and_axial_planes_step_with_the_still_index` (mpr_planes.rs:752). Q7, Q9a, Q7c2 and Q9b all red on it, see the mutation table |

Recomputed for the new test, PS3.3 C.7.6.2.1-1 with Table C.7-10 over Fixture N (IOP `1\0\0\0\1\0`, IPP `(0, 0, 10k)`, PixelSpacing `0.8\1.6`), voxel (i, j, k) at (1.6 i, 0.8 j, 10 k) with value 100k + 10j + i. Camera values checked against `tools/oracle/node_modules/@cornerstonejs/core/dist/esm/constants/mprCameraValues.js`, which match ortho.rs:348-353.

- Sagittal. View right x view up = (0, 1, 0) x (0, 0, 1) = (1, 0, 0), still axis 0. Row axis 1 against view right (0, 1, 0), dot +1, unflipped. Column axis 2 against -viewUp (0, 0, -1), dot -1, flipped. Pixel (c, r) is voxel (index, c, 2 - r). Index 0, pixel (1, 1) is voxel (0, 1, 1) = 110 at (0, 0.8, 10). Index 3 is voxel (3, 1, 1) = 113.
- Axial. (1, 0, 0) x (0, -1, 0) = (0, 0, -1), still axis 2. Row axis 0 unflipped, column axis 1 against (0, 1, 0) unflipped. Pixel (c, r) is voxel (c, r, index). Index 0, pixel (2, 1) is voxel (2, 1, 0) = 12 at (3.2, 0.8, 0). Index 2 is 212.

The test asserts all six and the two points are literals, not read back from the plane under test.

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout. Logs in /private/tmp/claude-501/-Users-atulsharma-Documents-projects-tensorbee-ocelli/f638385a-d9ba-4cde-bc7c-e411a22f7014/scratchpad/rev-f203a5/. All executed in this pass.

| Command | Exit and observation |
|---------|----------------------|
| `cargo test -p ocelli-volume` | 0, 148 passed, 0 failed (test.log) |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 (clippy.log) |
| `cargo check -p ocelli-volume --target wasm32-unknown-unknown` | 0 (wasm.log) |
| `rustfmt --check --edition 2024` on frames.rs, lib.rs, ortho.rs, coronal_acquisition.rs, mpr_planes.rs, plane_records.rs | 0 (fmt.log) |
| `bin/ocelli.sh gate docs` | 0, ALL GREEN (gate-docs.log) |
| `bin/ocelli.sh gate nostd` | 0, ALL GREEN (gate-nostd.log) |
| `bin/ocelli.sh gate prose` | 0, ALL GREEN (gate-prose.log) |
| mutations Q7, Q9a, Q7c2, Q9b on ortho.rs, each from `ortho.rs.bak`, `cmp` identical after each | Q7.log, Q9a.log, Q7c2.log, Q9b.log |
| mutations R1 to R5 on lib.rs and ortho.rs with `--no-fail-fast`, each from its `.bak`, `cmp` identical after each | R1.log to R5.log |
| reviewer repro `review_s7_s8.rs`, appended to plane_records.rs, run, file restored from `plane_records.rs.bak` | 0 on HEAD (repro-head.log), 101 under R1 (repro-R1.log), 101 under R2 (repro-R2.log) |
| `git diff --quiet HEAD` and `git write-tree` at the end | 0, 9f75509a2ae5d5cc4cfb29f85fc836f2dd1d6a7e |

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| Q7 | sagittal arm `column: f64_from_u32(index.max(1))` | red | the_sagittal_and_axial_planes_step_with_the_still_index |
| Q9a | axial arm `slice: f64_from_u32(index.max(1))` | red | the_sagittal_and_axial_planes_step_with_the_still_index |
| Q7c2 | sagittal arm `column: 2.0` | red | the_sagittal_and_axial_planes_step_with_the_still_index, named_plane_refuses_an_out_of_range_still_index |
| Q9b | axial arm `slice: f64_from_u32(index.min(1))` | red | the_sagittal_and_axial_planes_step_with_the_still_index, named_plane_refuses_an_out_of_range_still_index |
| R1 | `group_planes` drops the Frame of Reference half of the split-set check | SURVIVED | none, S7 |
| R2 | `group_planes` residency size drops the `bytes_per_voxel` factor | SURVIVED | none, S8 |
| R3 | `group_planes` on no records returns `NotOneVolume` instead of `TooFewSlices` | SURVIVED | none, N2 |
| R4 | `group_planes` refuses an unnameable kind itself instead of skipping the size check | survived, not raised | the refusal moves from `assemble_planes` to `group_planes` under the same `describe` error, so the worker sees the same name either way |
| R5 | `oblique_plane` drops the zero-dimension and `spacing[0]` guards | survived, not raised | a constructed `Volume` has no zero dimension, and a zero `spacing[0]` set through the public field is still refused by `odd_sample_count` as a non-finite count |

## Defects

None.

## Smells

### S7, Smell. The Frame of Reference half of the split-set refusal is never executed

- **Where**: crates/ocelli-volume/src/lib.rs:246, `record.frame_of_reference != first.frame_of_reference ||`.
- **What**: R1 deletes the Frame of Reference comparison and all 148 tests stay green. The only split-set test, `group_planes_refuses_a_two_orientation_set` (plane_records.rs:322), splits on orientation, and `fixture_record` hardcodes `"1.2.3"`, so no test offers two frames of reference.
- **Why it matters**: the doc comment at lib.rs:218-220 and docs/lld/volumes.md:259-262 promise `NotOneVolume` for a split Frame of Reference, and nothing downstream rechecks it, because `prepare` reads only the planes and descriptions (`SliceInput`). Two series with one IOP and different Frames of Reference, for example two acquisitions of the same orientation in one study folder, would then group and assemble as one volume whose slices come from unrelated patient coordinate systems. PS3.3 C.7.4.1.1.1: positions are only comparable within one Frame of Reference. That is a quietly wrong voxel, the defect class this repository names.
- **Smallest regression**: three axial records with the second record's `frame_of_reference` set to `"1.2.4"`, expecting `Err(VolumeError::NotOneVolume)`. `review_group_planes_refuses_a_split_frame_of_reference` in review_s7_s8.rs in the scratch directory is that row, green on HEAD and red under R1.

### S8, Smell. The residency size never multiplies by more than one byte per voxel in any test

- **Where**: crates/ocelli-volume/src/lib.rs:269, `.saturating_mul(u64::try_from(kind.bytes_per_voxel()).unwrap_or(u64::MAX))`.
- **What**: R2 removes the bytes-per-voxel factor and all 148 tests stay green. `group_planes_refuses_over_residency_before_any_decode` (plane_records.rs:342) uses the 8-bit fixture description, so the factor is 1 and multiplying by it or not gives 36 either way.
- **Why it matters**: the doc comment at lib.rs:223-225 and docs/lld/volumes.md:266-268 state the size as Rows * Columns * slice count * bytes per voxel. Every CT and most MR series are 16-bit, two bytes per voxel. A regression that drops or mistypes the factor halves the size for them, so a series up to twice the budget passes the check that the plan places before any decode and only the later allocation or cache sees the true size.
- **Smallest regression**: the three axial records with a 16-bit stored description (BitsAllocated 16, BitsStored 12, HighBit 11, unsigned), expecting `ResidencyExceeded { bytes: 72, budget: 71 }` at budget 71 and Ok at 72, 4 * 3 * 3 * 2 = 72. `review_group_planes_counts_two_bytes_per_sixteen_bit_voxel` in review_s7_s8.rs is that row, green on HEAD and red under R2.

## Nitpicks

### N1, Nitpick. "missing" survives in two of the three places pass 1 N3 named

- crates/ocelli-volume/src/lib.rs:409, the `FrameAttributes` doc ("a missing or non-finite Image Position"), and docs/lld/volumes.md:252 ("A missing or non-finite position, orientation or spacing"). Pass 2 closed N3 in frames.rs only. `frame_plane` takes fixed arrays, so a missing value cannot reach it and the refusal of a missing attribute belongs to the worker that extracts it. Same severity as pass 1 gave it. Deleting "missing or" in both places is the whole fix.

### N2, Nitpick. `group_planes` on no records is untested by name

- crates/ocelli-volume/src/lib.rs:241. R3 changes the empty-input refusal to `NotOneVolume` and nothing goes red, while the `# Errors` section and the LLD name `TooFewSlices`. Not a smell, because both names refuse and a one-record set is already pinned through `assemble_planes`. One `assert_eq!(group_planes(Vec::new(), 1), Err(VolumeError::TooFewSlices))` closes it.

## Verified clean

- **Fixtures recomputed by hand from PS3.3 C.7.6.2.1-1 and Table C.7-10**, independent of the comments and the code: Fixture N in ac1 (spacing, `voxel_world([2, 1, 1])`, axial pixel value 112), ac2 (102, the 100.5 trilinear blend at index (0.5, 0, 1), the absent fifth column), ac3, ac4, ac5 (lateral (0.3, 0, 0), cosine 10 / sqrt(100.09)), ac6 (sagittal origin (3.2, 0, 20), 112 and 212, signed column (0, 0, -1), coronal 213 and 112, axial 112, acquired 112), the 30 and 30 oblique (rotated view up (0, -0.866025, -0.5), display row (0.866025, -0.25, 0.433013) by Rodrigues, half extents 6.6086 and 5.6928, 19 by 17, the three points and the values 111.5, 112.8971, 124.1603), Fixture P (normal (0, 1, 0), every named-plane value and the transposed 122 on the volume-axis plane), Fixture R (103 at (4.5105246, 1.6416967, 10.0), 111 at the interior point), Fixture S (normal (-1, 0, 0), axial 210, 10, 112 and origin (-20, 0, -0.8), coronal 202, 2 and origin (-20, 3.2, 0)), the out-of-range refusals, and both still-index tests. Every one agrees.
- **Arithmetic**: no `as` cast in the slice. The one `#[allow]` is `clippy::too_many_arguments` on `frame_plane`, justified at the site and the signature is the plan's. `PixelSpacing::new(spacing[0], spacing[1])` is row then column, image_plane.rs:82, and M1 from pass 1 still guards it. `voxel_of` (ortho.rs:696-703) agrees with `image_x_axis` for all three still axes. The residency product saturates rather than wraps.
- **Refusals**: `MissingFrameOfReference`, `DescriptionMismatch`, `FrameAttributes` (position and spacing), `NotOneVolume` (orientation half), `ModalityLutSequence`, `ModalityDisagreement` (slope and intercept), `ResidencyExceeded` (8-bit), `TooFewSlices` and `ShearedVolume` through `assemble_planes`, `PlaneOutOfRange` on two still axes, `ObliquePlane` for a non-finite angle. Each has a test that goes red without it per this or an earlier pass. The exceptions are S7, S8 and N2.
- **Doc sentences checked against the tree**: `place` and `order` are public (lib.rs:817, :660), `assemble_planes` runs the same `prepare` as `assemble` and `construct`, `VolumeCandidate` and the `Volume` struct are unchanged apart from `from_prepared`, the cornerstone camera values match the pinned oracle's file, `named_plane`'s `u32` index makes the LLD's non-representable sentence true, the oblique `# Errors` and LLD list are true. The only false word found is N1.
- **Boundary and structure**: no `wasm-bindgen`, no `unsafe`, no allocation in a render loop. `SliceInput` is private with two implementers. wasm32 check and nostd gate pass.

## Limitations and handoff

- Slice B (the worker extraction, the `f64` boundary index, the browser rows) is outside this diff. `frame_plane`'s IOP refusal is reached only through `ImageOrientationPatient::new`, whose own tests own it, and was not mutated here.
- README.md, use.html and more.html are not touched by this diff and describe the viewer that slice B wires, so they were not re-read in this pass.
- No GPU path is in this slice and none was exercised.
- Next owner: implementation adds the S7 and S8 rows (the scratch repro is a ready extract) and optionally the N1 and N2 one-liners, then a fresh pass reviews that change.

## Counts

F-203 slice A, pass 5: 0 defects, 2 smells, 2 nitpicks.

## Verdict

S6 closed. Not clean. S7 and S8 block.
