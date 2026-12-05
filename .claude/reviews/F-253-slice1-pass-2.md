F-253 slice 1 pass 2: 0 defects, 1 smell, 1 nitpick.

Commit reviewed: e4cdd0bd, `git diff HEAD^ HEAD` in `crates/ocelli-volume`.
Governing text: pass 1 (`.claude/reviews/F-253-slice1-pass-1.md`) and "Lead
rulings after slice 1 review pass 1, 2026-11-29" in
`.claude/plans/F-253-design.md`.

## Verification run

- `bin/ocelli.sh test ocelli-volume`: green, every file. `slab_frame.rs`
  now holds 9 tests.
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`:
  green, 157 passed and 8 ignored in the main suite.
- `bin/ocelli.sh clippy ocelli-volume`, `bin/ocelli.sh fmt` and
  `python3 scripts/prose_check.py`: all exit 0.
- No `as` cast and no `unsafe` in the added lines. `plane_axis_byte` maps
  `usize` to `u8` by `match`, not by cast.
- No existing expected value changed. The removed test lines are the AC6
  `2.0` thickness and its `>= 1` count, which the S1 ruling replaces, and the
  AC13 expression, which is replaced by a literal with the same bits
  (`6.0 * 0.8` is `4.800000000000001` in f64).
- No `target/` at the worktree root. The tree is clean after every mutation
  was restored.

## Closure of pass 1

- **S1, closed.** AC6 takes `reach` from `named_slab_reach` at index 1 and
  asserts it is 1 on every plane. Hand check on dims `[4, 3, 5]` with the
  still axes k, i and j: `min(1, 5 - 2) = 1`, `min(1, 4 - 2) = 1`,
  `min(1, 3 - 2) = 1`. Under `from_rotation_z(30 deg)` the column lengths are
  1.0 in f64, so the steps are 10.0, 1.6 and 0.8 and the thicknesses
  `2 * step` are 20.0, 3.2 and 1.6. Half of each is the step itself, so one
  step is included and the count is `2 * 1 + 1 = 3`, which the test asserts.
  The sagittal slots `i = 0, 1, 2` all sit inside an extent of 4.
- **S2, closed.** PS3.3 C.7.6.2.1.1 places index `M^-1 (p - origin)`. With
  origin `(10, 20, 30)`, plane origin `(12, 24, 36)` and spacing 2 that is
  `(2, 4, 6) / 2 = [1, 2, 3]`, the value the row asserts. The brief's
  `[6, 12, 18]` is `(12, 24, 36) / 2`, which is exactly what the mutant with
  the subtraction dropped produces, so the test asserting `[1, 2, 3]` is
  right and `[6, 12, 18]` is the red value.
- **S3, closed.** `1.0000005^2` rounds to `1.0000010000002502` and its square
  root returns `1.0000005` exactly, so the exact branch step is
  `10.0 * 1.0000005 = 10.000005000000002`, confirmed in Python. `2.000001` is
  `2 * 1.0000005` bit for bit, scaling by a power of 2 commuting with
  rounding, so the parallel normal is not bit-equal to the column and takes
  the general branch. Its pinned difference of 0.0 is a measurement and is
  green.
- **N1, closed.** AC13 pins `4.800000000000001_f64`.
- **N2, closed for the row axis only**, see S1 below. With
  `direction.y_axis = (0, -1, 0)` the sagittal row axis j has
  `(0, -1, 0) . (0, 1, 0) < 0`, so `flip_along_row` is on and `width` is
  `dims[1] = 0`. Both `named_slab_frame` and `named_plane` refuse
  `PlaneOutOfRange { axis: 1, index: 0.0 }`, as asserted.
- **N3** is deferred to slice 6 by the ruling and is not in this diff.

## Mutations

Each was applied with `perl`, run, then restored with `git checkout` of that
file only.

| Mutation | Result |
|---|---|
| Remove the exact branch in `step_along` | red: AC2, AC5, AC6, and AC6 fails with `Sagittal absent` |
| Drop `- volume_origin` in `oblique_slab_frame` | red: `ac8_oblique_frame_subtracts_the_volume_origin` |
| Drop `* length` in `exact_axis_step` | red: `s3_exact_branch_step_carries_the_direction_length` |
| Remove the `width == 0` guard in `named_origin_index` | red: the zero-extent row, by underflow panic |
| Remove the `height == 0` guard in `named_origin_index` | **survives**, every `ocelli-volume` test green, S1 |

Both of pass 1's surviving mutations now go red.

## Smells

### S1. The column-axis zero-extent guard has no row

`crates/ocelli-volume/src/ortho.rs:559`. The N2 ruling added two guards and
one row. The row reaches only the `flip_along_row && width == 0` guard at
line 553. Deleting the `flip_along_column && height == 0` guard leaves the
whole `ocelli-volume` suite green.

The guard is reachable. The sagittal and coronal column axis is k, and
`flip_along_column` is on for an identity direction because
`(0, 0, 1) . (0, 0, -1) < 0`. I probed a temporary test, since removed, on
dims `[4, 3, 0]`, identity direction, sagittal index 2. With the guard both
`named_slab_frame` and `named_plane` refuse
`PlaneOutOfRange { axis: 2, index: 0.0 }`. Without it the debug build panics
at `ortho.rs:571` on `axes.height - 1`, and a build without overflow checks
would wrap to `u32::MAX` and place the origin far outside the volume, an
all-absent plane rather than a named refusal.

Failure scenario: a later edit drops or miswrites the column guard, for
example testing `width` twice, and nothing goes red.

Fix: add a second row beside
`a_flipped_display_axis_with_no_extent_refuses_before_the_subtraction`
(`crates/ocelli-volume/tests/slab_frame.rs:419`) with
`grid_volume([4, 3, 0], [1.6, 0.8, 10.0], ...)` and the identity direction,
asserting `PlaneOutOfRange { axis: 2, index: 0.0 }` from both
`named_slab_frame(&volume, PlaneName::Sagittal, 2)` and `named_plane` at the
same index.

## Nitpicks

### N1. S3 derives its expected step from a product expression

`crates/ocelli-volume/tests/slab_frame.rs:343` asserts
`(10.0_f64 * 1.0000005_f64).to_bits()`, the same form the implementation
evaluates, while the comment above states the hand value
`10.000005000000002`. The expression does have that value and the mutation
goes red, so this is consistency with the N1 ruling on AC13 and not a
weakness. Pin `10.000005000000002_f64.to_bits()`.
