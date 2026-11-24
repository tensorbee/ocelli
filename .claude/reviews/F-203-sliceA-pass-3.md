# F-203 slice A review, pass 3

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD d0c5f0f4 (F-203, slice A fix round 2) against HEAD~1 9f4f42c5, `git write-tree` 4ad061d6955950dd671a48410270bba3ffa05eea, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0)
**Author / reviewer**: implementer GLM per the commit context (not independently established). Reviewer Claude Opus 5.5 as an independent subagent. It did not write the diff or the fix.
**Result**: 1 defect, 1 smell, 0 nitpicks

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout. Logs in this directory.

| Command | Exit and observation |
|---------|----------------------|
| `cargo test -p ocelli-volume` | 0, 146 passed, 0 failed (test.log) |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 (clippy.log) |
| `cargo check -p ocelli-volume --target wasm32-unknown-unknown` | 0 (wasm.log) |
| `rustfmt --check --edition 2024` over ortho.rs, mpr_planes.rs, coronal_acquisition.rs | 0 (fmt.log) |
| `bin/ocelli.sh gate docs` | 0 (gate-docs.log) |
| `bin/ocelli.sh gate nostd` | 0 (gate-nostd.log) |
| `bin/ocelli.sh gate prose` | 0 (gate-prose.log) |
| `mutate3.py`, 14 mutations on ortho.rs, each from a backup copy, restored and compared byte for byte | restored identical (mutations.txt) |
| reviewer repro `review_q8.rs`, appended to mpr_planes.rs, run, file restored from backup | 0 on HEAD, 101 under Q8 |
| `git diff --quiet HEAD` at the end | 0 |

## Hand recomputation, independent of the code

Fixture N: four columns, three rows, three slices, IOP `1\0\0\0\1\0`, IPP of slice k at (0, 0, 10k), PixelSpacing `0.8\1.6`. PS3.3 C.7.6.2.1-1 with Table C.7-10 (adjacent columns 1.6 mm apart along X, adjacent rows 0.8 mm apart along Y) puts voxel (i, j, k) at (1.6 i, 0.8 j, 10 k), value 100k + 10j + i.

- **Sagittal at index 2, the S4 row.** Still axis 0 at i = 2. Display row viewRight (0, 1, 0) is volume axis 1, unflipped. Display column -viewUp (0, 0, -1) is volume axis 2 with direction (0, 0, 1), dot -1, so it flips and `column` is (0, 0, -1). Origin is voxel (2, 0, 2) = (3.2, 0, 20). Pixel (1, 1) is origin + 1 * 0.8 * (0, 1, 0) + 1 * 10 * (0, 0, -1) = (3.2, 0.8, 10), which is voxel (2, 1, 1) = 112, the value the test already reads at that pixel. With the sign dropped the same sum is (3.2, 0.8, 30), outside the volume. The new assertion agrees.
- **Coronal at index 1, the second new row.** Still axis 1 at j = 1. Row axis 0, unflipped. Column axis 2, flipped, `column` (0, 0, -1). Origin voxel (0, 1, 2) = (0, 0.8, 20). Pixel (2, 1) is (0, 0.8, 20) + 2 * 1.6 * (1, 0, 0) + 10 * (0, 0, -1) = (3.2, 0.8, 10) = voxel (2, 1, 1). Agrees.
- **Coronal at index 0 and 2, reviewer repro for S5.** Pixel (c, r) is voxel (c, j, 2 - r). At j = 0 pixel (2, 1) is voxel (2, 0, 1) = 102 at (3.2, 0, 10). At j = 2 it is voxel (2, 2, 1) = 122. HEAD returns 102 and 122 and the equation names (3.2, 0, 10). Under Q8 the image reads 112 at index 0 while the origin still names j = 0.
- **Oblique non-finite angle.** NaN horizontal and +inf vertical on Fixture N both return `Err(ObliquePlane)` on HEAD.

## Disposition of pass 2

| Pass 2 | Status | Evidence |
|--------|--------|----------|
| S4, sign of `column` on a flipped axis untested | Closed | ac6 now asserts `column` = (0, 0, -1) and the equation point for sagittal index 2 and coronal index 1, recomputed above. P3 red on `ac6_named_planes_are_patient_space_planes_of_fixture_n`. Q1 (column sign driven by the row flag) and Q3 (origin ignores the column flip) also red there. |
| N4, oblique non-finite angle untested | Closed | `oblique_plane_refuses_a_non_finite_angle`. P10 (guard removed) and P10b (`||` to `&&`) both red on it. |
| N5, fractional still index accepted and unpinned | Closed | `index` is now `u32`, converted once by `f64_from_u32` for both the reslice and the origin. P8 in its original form is no longer expressible. Its two halves re-run as P8a (reslice half a slice off) and P8b (origin half a slice off), both red. The `PlaneOutOfRange` refusal tests for 3 and 4 still pass, the negative and NaN rows are removed because they are not representable. The prose this change made false is D2. |
| N6, comments describe a centre rounding | Closed | The four comments now say the still index is passed literally and the centre default belongs to slice B. The remaining "centre index 1" phrases name index 1 of a three-long axis, which is the centre, so they are true. |
| N7, plan body signatures | Carried, lead-owned | The plan at /Users/atulsharma/Documents/projects/tensorbee/ocelli/.claude/plans/F-203-design.md:650 now writes `index` untyped. See the handoff note on the `volume_plane` boundary type. |

## Defects

### D2, Defect. docs/lld/volumes.md still says a non-finite named-plane index is refused

- **Where**: docs/lld/volumes.md:306-308, "An `index` outside the resolved still axis, a non-finite `index`, or a zero dimension there is `VolumeError::PlaneOutOfRange`."
- **What**: the fix changed `named_plane` to take `index: u32` (ortho.rs:382). A `u32` cannot be non-finite, so the sentence describes a refusal that no longer exists, and the ortho.rs doc comment at :374-378 now says the opposite (a non-finite index is not representable). The LLD was not touched by the diff, so the per-diff gates pass while the two documents disagree.
- **Why it matters**: a false claim in prose is a defect under the microscope severity table. Slice B's author will read the LLD to learn how the boundary's `f64` index is checked and will find a refusal the core does not perform.
- **Smallest fix**: delete "a non-finite `index`," from that sentence, and state that `index` is a `u32` slice count.

## Smells

### S5, Smell. The coronal-branch reslice ignores the still index and the suite passes

- **Where**: crates/ocelli-volume/src/ortho.rs:408-410, `1 => OrthoPlane::Coronal { row: f64_from_u32(index) }`.
- **What**: mutation Q8 replaces the reslice index on that branch with the constant 1.0 and all 146 tests pass. Every test reaching the still-axis-1 branch (Fixture N coronal, Fixture P axial, Fixture S axial) passes index 1, and no out-of-range row resolves to axis 1 (the refusal rows hit axes 2 and 0, which is why Q9 on the axial branch is red only through the refusal test). The origin loop still follows `index`, so under Q8 the image and the plane equation disagree by one slice at any other index: Fixture N coronal at index 0 shows 112 at pixel (2, 1) while the equation names (3.2, 0, 10), the location of 102.
- **Why it matters**: this is the image-against-origin disagreement N5 was raised for, now on the branch that serves every coronal plane of an axial stack. Slice B's step control drives exactly this index.
- **Smallest regression**: on Fixture N coronal at index 0, assert pixel (2, 1) = 102 and the equation point (3.2, 0, 10), and at index 2 pixel (2, 1) = 122, all hand-computed above. review_q8.rs in this directory is that test, red under Q8 and green on HEAD.

## Nitpicks

None new.

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| P3 | column direction drops the flip sign | red | ac6_named_planes_are_patient_space_planes_of_fixture_n |
| P8a | axial-branch reslice at index + 0.5, origin unchanged | red | coronal acquisition, ac6, rotated acquisition, out-of-range tests |
| P8b | origin at index + 0.5, reslice unchanged | red | coronal acquisition, ac6, sagittal acquisition, rotated acquisition tests |
| P10 | oblique non-finite angle guard removed | red | oblique_plane_refuses_a_non_finite_angle |
| P10b | oblique guard `||` to `&&` | red | oblique_plane_refuses_a_non_finite_angle |
| Q1 | column sign driven by the row flip flag | red | ac6, sagittal acquisition |
| Q2 | row sign driven by the column flip flag | red | sagittal acquisition, ac6 |
| Q3 | origin ignores the column flip | red | ac6 |
| Q4 | row_mm read from the row axis spacing | red | four named-plane tests |
| Q5 | column flip test `< 0.0` to `<= 0.0` | survived, equivalent | an exact zero dot means the column axis is perpendicular to the display column and either orientation is defensible. Not raised |
| Q6 | Acquired view up sign dropped | red | patient_names_serve_patient_planes_of_the_coronal_acquisition |
| Q7 | sagittal-branch reslice index clamped up to 1 | survived | none. Same class as Q8, closed by the same kind of row if slice B wants it. Not raised separately |
| Q8 | coronal-branch reslice index fixed at 1.0 | SURVIVED | none, S5 |
| Q9 | axial-branch reslice index clamped down to 1 | red | named_plane_refuses_an_out_of_range_still_index only |

## Verified clean

- `index` reaches both the reslice and the origin through the one `f64_from_u32` conversion, so the two cannot disagree by rounding. The helper is pre-existing and exact for every `u32`.
- No new `as` cast, `unsafe`, `#[allow]` or rounding decision in the fix.
- The new assertions compute their expected points from `volume.voxel_world` at the voxel the pixel shows, cross-checked above against the PS3.3 C.7.6.2.1-1 arithmetic by hand, not from the plane under test.
- No caller of `named_plane` outside crates/ocelli-volume/tests exists yet, so the signature change breaks nothing in the workspace.

## Limitations and handoff

Slice B is outside this diff. The plan's boundary signature `volume_plane(handle, viewport, mode, index: f64, ...)` (F-203-design.md:509) still takes an `f64` index, so slice B owns the conversion to the core's `u32` and must refuse a negative, fractional or non-finite boundary value by name rather than truncating it. The step order question from pass 2 (volume index order against display order) remains slice B's. No GPU evidence.

## Counts

F-203 slice A, pass 3: 1 defect, 1 smell, 0 nitpicks.

## Verdict

Not clean. D2 and S5 block.
