# F-203 slice A review, pass 4

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD 65017a04 (F-203, slice A pass 3 fixes, the coronal still-index regression and the LLD index sentence) against HEAD~1 d0c5f0f4, `git write-tree` 0f78de2b0fac4204defb32a1072b87ddf51430a5, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0)
**Author / reviewer**: fix by the coordinator per the brief (not independently established). Reviewer Claude Opus 5.5 as an independent subagent. It did not write the diff or the fix.
**Result**: 0 defects, 1 smell, 0 nitpicks

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout. Logs in this directory.

| Command | Exit and observation |
|---------|----------------------|
| `cargo test -p ocelli-volume` | 0, 147 passed, 0 failed (test.log) |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 (clippy.log) |
| `rustfmt --check --edition 2024 crates/ocelli-volume/tests/mpr_planes.rs` | 0 (fmt.log). The only changed Rust file |
| `bin/ocelli.sh gate docs` | 0 (gate-docs.log) |
| `bin/ocelli.sh gate prose` | 0 (gate-prose.log) |
| mutations on ortho.rs, each applied from `ortho.rs.bak` and restored, `cmp` identical after each | logs Q8.log, Q7.log, Q8b.log, Q8c.log, Q7c1.log, Q7c2.log, Q9a.log, Q9b.log |
| reviewer repro `review_s6.rs`, appended to mpr_planes.rs, run, file restored from `mpr_planes.rs.bak` | 0 on HEAD, 101 under Q7, 101 under Q9a (repro-*.log) |
| `git diff --quiet HEAD` at the end | 0 |

## Hand recomputation of the new test, independent of the code

Fixture N: four columns, three rows, three slices, IOP `1\0\0\0\1\0`, IPP of slice k at (0, 0, 10k), PixelSpacing `0.8\1.6`. PS3.3 C.7.6.2.1-1 with Table C.7-10 (adjacent columns 1.6 mm apart along X, adjacent rows 0.8 mm apart along Y) puts voxel (i, j, k) at (1.6 i, 0.8 j, 10 k), value 100k + 10j + i.

- **Coronal at index 0.** Still axis 1 at j = 0. Row axis 0 unflipped, `column_mm` 1.6. Column axis 2 flipped against -viewUp (0, 0, -1), `column` (0, 0, -1), `row_mm` 10. Pixel (c, r) is voxel (c, 0, 2 - r), so pixel (2, 1) is voxel (2, 0, 1) = 102. Origin is voxel (0, 0, 2) = (0, 0, 20). Pixel (2, 1) is (0, 0, 20) + 2 * 1.6 * (1, 0, 0) + 1 * 10 * (0, 0, -1) = (3.2, 0, 10), which is voxel (2, 0, 1). The test asserts 102 and (3.2, 0.0, 10.0). Agrees.
- **Coronal at index 2.** Pixel (2, 1) is voxel (2, 2, 1) = 122. The test asserts 122. Agrees.

The expected point is a literal, not read back from the plane under test.

## Disposition of pass 3

| Pass 3 | Status | Evidence |
|--------|--------|----------|
| D2, LLD said a non-finite named-plane index is refused | Closed | docs/lld/volumes.md:306-309 now says an index outside the resolved still axis, or a zero dimension there, is `PlaneOutOfRange`, and that a `u32` index cannot be negative, fractional or non-finite. Checked against the code: `named_plane` takes `index: u32` (ortho.rs:382) and reaches `in_range` (ortho.rs:225-226) through `reslice`, which refuses `dim == 0` and `index > dim - 1`. The ortho.rs doc comment at :374-378 now agrees with the LLD. The f64 non-finite refusal at volumes.md:197 belongs to `reslice` and is still true |
| S5, coronal-branch reslice ignores the still index | Closed | `the_coronal_plane_steps_with_the_still_index`. Q8 (constant 1.0) red on it, and two further forms Q8b (clamp up to 1) and Q8c (clamp down to 1) also red on it alone |

## Defects

None.

## Smells

### S6, Smell. The sagittal and axial branches still ignore the still index and the suite passes

- **Where**: crates/ocelli-volume/src/ortho.rs:405-413, the `0 =>` arm `column: f64_from_u32(index)` and the `_ =>` arm `slice: f64_from_u32(index)`.
- **What**: Q7 (sagittal arm clamped up to 1, `index.max(1)`) and Q9a (axial arm clamped up to 1) both survive all 147 tests. Every in-range sagittal call passes index 2 and every in-range axial and acquired call passes index 1 (grep over crates/ocelli-volume/tests). Q7c2 (sagittal arm constant 2.0) and Q9b (axial arm clamped down to 1) are red only through `named_plane_refuses_an_out_of_range_still_index`, so on both arms no in-range test compares two different still indices. The origin loop still follows `index`, so under Q9a Fixture N axial at index 0 shows 112 at pixel (2, 1) while the plane equation names (3.2, 0.8, 0), the location of 12.
- **Why it matters**: this is the S5 class on the two arms S5's regression does not reach. The axial arm serves `Axial` and `Acquired` on every axial stack, which is the primary scroll, and the sagittal arm serves every sagittal plane of one. Pass 3 recorded Q7 as surviving and not raised separately, and the brief asks for Q7 red, which it is not.
- **Smallest regression**, hand-computed from the recomputation above. Sagittal pixel (c, r) is voxel (index, c, 2 - r): at index 0 pixel (1, 1) is voxel (0, 1, 1) = 110 at (0, 0.8, 10), at index 3 it is voxel (3, 1, 1) = 113. Axial pixel (c, r) is voxel (c, r, index): at index 0 pixel (2, 1) is voxel (2, 1, 0) = 12 at (3.2, 0.8, 0), at index 2 it is 212. review_s6.rs in this directory asserts those six values, green on HEAD, red under Q7 and red under Q9a.

## Nitpicks

None.

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| Q8 | coronal arm reslice index fixed at 1.0 | red | the_coronal_plane_steps_with_the_still_index |
| Q8b | coronal arm clamped up to 1 | red | the_coronal_plane_steps_with_the_still_index |
| Q8c | coronal arm clamped down to 1 | red | the_coronal_plane_steps_with_the_still_index |
| Q7 | sagittal arm clamped up to 1 | SURVIVED | none, S6 |
| Q7c1 | sagittal arm fixed at 1.0 | red | ac6, out-of-range, sagittal acquisition, coronal acquisition tests |
| Q7c2 | sagittal arm fixed at 2.0 | red | named_plane_refuses_an_out_of_range_still_index only |
| Q9a | axial arm clamped up to 1 | SURVIVED | none, S6 |
| Q9b | axial arm clamped down to 1 | red | named_plane_refuses_an_out_of_range_still_index only |

## Verified clean

- The new test adds no `as` cast, `unsafe`, `#[allow]` or rounding decision, and its expected values are literals checked by hand above.
- The new comment carries no em-dash and no prose semicolon, and gate prose passes.
- No change to ortho.rs in this diff, so the pass 3 verified-clean items on the source stand.

## Limitations and handoff

Slice B is outside this diff. The `f64` boundary index of `volume_plane` and its refusal remain slice B's, as pass 3 recorded. No GPU evidence.

## Counts

F-203 slice A, pass 4: 0 defects, 1 smell, 0 nitpicks.

## Verdict

Not clean. S6 blocks.
