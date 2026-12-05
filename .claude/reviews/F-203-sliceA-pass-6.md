# F-203 slice A review, pass 6

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD ce265c2d (F-203, slice A pass 5 regressions, the frame of reference split, bytes per voxel and the empty input) against HEAD~1 e3daf4f4 for the S7, S8, N1 and N2 repairs, and the whole slice `git diff sprint/s49...HEAD` for the final read. `git write-tree` cdb7896b26f485bcea8e0d5be6b5d1145c4b1493 before and after the pass, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0). This record is the only new path and it is not staged.
**Author / reviewer**: the repairs were applied by the coordinator per the commit message, from the pass 5 reviewer repro `review_s7_s8.rs` plus a named empty-input row. Reviewer Claude Opus 5.5 as an independent subagent. It wrote neither the slice nor the repairs. The expected values below were recomputed from the specification here, not read from the test.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Disposition of pass 5

| Pass 5 | Status | Evidence |
|--------|--------|----------|
| S7, the Frame of Reference half of the split-set refusal is never executed | Closed | `group_planes_refuses_a_split_frame_of_reference` (plane_records.rs:452), red under M1 |
| S8, the residency size never multiplies by more than one byte per voxel | Closed | `group_planes_counts_two_bytes_per_sixteen_bit_voxel` (plane_records.rs:464), red under M2 and M4 |
| N1, "missing" survives in the `FrameAttributes` doc and the LLD | Closed | lib.rs:409 and docs/lld/volumes.md:252 now say "non-finite" only. The remaining "missing" hits (lib.rs:414-416, frames.rs:22-23, volumes.md:168 and :255) name the empty Frame of Reference UID and an absent pyramid level, both of which the inputs can carry, so each is true |
| N2, `group_planes` on no records is untested by name | Closed | `group_planes_refuses_no_records_as_too_few_slices` (plane_records.rs:499), red under M3 |

## Expected values recomputed from the specification

- **S7, PS3.3 C.7.4.1.1.1**: Image Position and Orientation are only comparable within one Frame of Reference, so three records with one IOP `1\0\0\0\1\0` and positions `(0, 0, 10k)` where record 1 carries `1.2.4` and the others `1.2.3` are two frames of reference and not one volume. Orientation agrees across all three, so the only refusal that can fire is the Frame of Reference half, which is exactly what M1 demonstrates. Expected `NotOneVolume`, as the `group_planes` doc and docs/lld/volumes.md:259-262 promise.
- **S8, PS3.3 C.7.6.3.1.1 and Table C.7-11a**: Bits Allocated 16, Bits Stored 12, High Bit 11 (High Bit is Bits Stored minus 1, so the triple is valid), Pixel Representation 0. Storage per sample is Bits Allocated, not Bits Stored, so one sample occupies 16 bits, which is 2 bytes. Samples per Pixel 1. `ImageDimensions::new(3, 4)` is rows then columns (image_plane.rs:111), so Rows 3, Columns 4. Three slices. Size is 3 * 4 * 3 * 2 = 72 bytes. The refusal condition is size strictly greater than budget, so budget 71 refuses with `ResidencyExceeded { bytes: 72, budget: 71 }` and budget 72 accepts. Dropping the factor gives 36, which passes at 71 (M2 red). A factor taken from Bits Stored would floor 12 / 8 to 1 and give 36 as well, so the row also separates Bits Allocated from Bits Stored. The `>=` boundary mutation M4 fails the Ok at 72. The inline comment "4 columns * 3 rows * 3 slices * 2 bytes = 72 bytes" agrees.
- **N2**: no records gives no spacing to derive, and the `# Errors` section and the LLD name `TooFewSlices`. Expected `TooFewSlices`.

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout. Logs in /private/tmp/claude-501/-Users-atulsharma-Documents-projects-tensorbee-ocelli/f638385a-d9ba-4cde-bc7c-e411a22f7014/scratchpad/rev-f203a6/. All executed in this pass.

| Command | Exit and observation |
|---------|----------------------|
| `cargo test -p ocelli-volume` | 0, 151 passed, 0 failed (test.log), three more than pass 5's 148 |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 (clippy.log) |
| `rustfmt --check --edition 2024` on frames.rs, lib.rs, ortho.rs, coronal_acquisition.rs, mpr_planes.rs, plane_records.rs | 0 (fmt.log) |
| `python3 scripts/prose_check.py` | 0, "voice rules clean over 2035 file(s)" (prose.log) |
| `bin/ocelli.sh gate docs` | 0, ALL GREEN (gate-docs.log) |
| mutations M1 to M4 on lib.rs with `--no-fail-fast`, each restored with `git checkout -- crates/ocelli-volume/src/lib.rs` and `git diff --quiet` after each | M1.log to M4.log |
| `git diff --quiet HEAD`, `git status --short` and `git write-tree` at the end | 0, empty apart from this record, cdb7896b26f485bcea8e0d5be6b5d1145c4b1493 |

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| M1 | `group_planes` split-set check drops `record.frame_of_reference != first.frame_of_reference ||` (lib.rs:246) | red | group_planes_refuses_a_split_frame_of_reference |
| M2 | residency product drops the `.saturating_mul(...bytes_per_voxel()...)` factor (lib.rs:269) | red | group_planes_counts_two_bytes_per_sixteen_bit_voxel |
| M3 | empty input returns `NotOneVolume` instead of `TooFewSlices` (lib.rs:241) | red | group_planes_refuses_no_records_as_too_few_slices |
| M4 | `bytes > budget_bytes` becomes `bytes >= budget_bytes` | red | group_planes_counts_two_bytes_per_sixteen_bit_voxel, group_planes_refuses_over_residency_before_any_decode |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- **The three new tests build their inputs from literals**, not from the code under test. The split Frame of Reference row overwrites the record's UID only and leaves the plane built with `1.2.3`, which is consistent because `frame_plane` checks the string for emptiness and stores nothing from it. The 16-bit row rebuilds each plane through `frame_plane` with the new description, so the Rows and Columns agreement check in `frame_plane` is satisfied rather than bypassed.
- **Doc sentences in the newest commit**: the `FrameAttributes` doc (lib.rs:408-411) and docs/lld/volumes.md:252-254 now list only what a fixed-array input can carry, a non-finite value or a zero spacing on a non-singleton dimension. No other doc sentence changed. The `group_planes` doc and the LLD's `group_planes` paragraph, which pass 5 tied to S7 and S8, are now each backed by a row that goes red without the code they describe.
- **Prose rules**: no em-dash and no prose semicolon in the new comment or the edited sentences, and `prose_check.py` is clean.
- **Arithmetic**: no `as` cast added. `u32::try_from(k).unwrap_or(0)` in the test is a checked conversion of an index below 3. The residency product still saturates.
- **Slice as a whole**: pass 5's whole-slice findings (fixtures recomputed from PS3.3 C.7.6.2.1-1 and Table C.7-10, the camera values against the pinned oracle, the refusal coverage, no `wasm-bindgen`, no `unsafe`) are unaffected, because ce265c2d touches only one doc comment in lib.rs, one LLD sentence and appends tests.

## Limitations and handoff

- The wasm32 check and the nostd gate were not rerun in this pass. The newest commit changes no non-test code apart from one doc comment, so pass 5's green runs still describe the compiled surface.
- Slice B (the worker extraction, the `f64` boundary index, the browser rows) is outside this diff. README.md, use.html and more.html are not touched by the slice and were not re-read.
- No GPU path is in this slice and none was exercised.
- Next owner: the coordinator. Slice A has a clean pass and may proceed per the review loop.

## Counts

F-203 slice A, pass 6: 0 defects, 0 smells, 0 nitpicks.

## Verdict

S7, S8, N1 and N2 closed. Clean. Slice A passes review.
