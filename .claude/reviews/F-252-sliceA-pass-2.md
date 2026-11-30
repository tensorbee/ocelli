F-252 slice A pass 2: 0 defects, 0 smells, 0 nitpicks.

Reviewed: `git diff HEAD^ HEAD` at `0aa41dfc`, the fix round over `crates/ocelli-volume/src/ortho.rs`, `crates/ocelli-volume/src/sync.rs` and `crates/ocelli-volume/tests/cursor.rs`, against pass 1 and the lead rulings after it in `.claude/plans/F-252-design.md`.

## Commands run

All cargo and `bin/ocelli.sh` runs used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f252` and `env -u NODE_OPTIONS`.

- `bin/ocelli.sh test ocelli-volume`: green, 0 failures, the four new or moved tests listed and passing.
- `cargo test -p ocelli-viewport`: green.
- `bin/ocelli.sh clippy ocelli-volume`: green.
- `bin/ocelli.sh fmt`: green.
- `python3 scripts/prose_check.py`: OK over 2158 files.
- No `target/` at the worktree root afterwards.

## S1 closed

`tests/cursor.rs` `named_hold_refuses_an_index_past_the_plane_extent`. By hand from V, dims (4, 4, 5): the sagittal still axis is x, extent `dims[0] = 4`, last index 3, so index 4 is `PlaneOutOfRange { axis: 0, index: 4.0 }`. The axial still axis is z, extent `dims[2] = 5`, so index 5 is `PlaneOutOfRange { axis: 2, index: 5.0 }` and index 4 is admitted with extent 5. Every asserted value agrees. Mutation: the `volume.in_range(...)` line in `named_hold` deleted, `cargo test -p ocelli-volume --tests --no-fail-fast` red on this test only. Restored with `git checkout` of `ortho.rs`.

## S2 closed

`tests/cursor.rs` `follow_refuses_unusable_geometry_as_unavailable`. Zero spacing, zero normal and a NaN point each reach the `offset_from_plane` refusal at `sync.rs:147`. The overflow row: anchor (0, 0, 0), normal (1, 0, 0), index 2, spacing `f64::MIN_POSITIVE`, so the plane origin x is `2 * MIN_POSITIVE` and the offset for x `1.0e300` is `1.0e300` to within rounding, far outside the 0.375 dead zone. `1.0e300 / 2.2e-308` is about `4.5e607`, past `f64::MAX`, so the quotient is `+inf`, `f` is not finite and `sync.rs:152` is the line that refuses it. Mutations, each restored with `git checkout` of `sync.rs`:

| Mutation | Result |
|----------|--------|
| `sync.rs:147` `map_err` to `FollowRefusal::Edge` | red, `follow_refuses_unusable_geometry_as_unavailable` at `cursor.rs:319` |
| `sync.rs:152` non-finite `f` to `FollowRefusal::Edge` | red, same test at `cursor.rs:346`, the overflow row |

## The moved unit rows

`nearest_index_unit_rows` and `the_page_pixel_conversion_keeps_one_centre_rule` were compared row by row against the removed copies in `tests/cursor.rs`. The seven `nearest_index` rows, the NaN and zero-extent rows, the five page conversion rows and the seven `page_inside` rows are present with identical inputs and expected values. Only comments were extended. No row lost, no expected value changed. Both run as `sync::tests::*` in the test output.

## N4 and the remaining nitpicks

`still_axis` returns `2_usize` for `Acquired` and otherwise `nearest_axis`, which iterates `0_usize..3` and starts `best` at 0, so `still` is always 0, 1 or 2 and the old `u8::try_from(still)` could not fail. The replacement `match` has no panicking arm and maps the same three values to the same three `u8`s, so the error path removed was unreachable and nothing panics in its place. N1 (header names V the volume fixture, PixelSpacing sentence gone), N2 (the `assert_ne` rows removed, observables kept in comments), N3 (comment sign matches `-0.375`) and N5 (unit rows in `sync.rs`) are each done as ruled. `HeldPlane` and `VolumeError` imports are used, and the `glam::DVec3::ZERO` path resolves through the crate's existing `glam` dependency.
