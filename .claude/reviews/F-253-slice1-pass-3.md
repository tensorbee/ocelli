F-253 slice 1 pass 3: 0 defects, 0 smells, 0 nitpicks.

Commit reviewed: 1ac30467, `git diff HEAD^ HEAD -- crates`, test-only, in
`crates/ocelli-volume/tests/slab_frame.rs`. It answers pass 2's S1 and N1.

## Closure of pass 2

- **S1, closed.** The new row
  `a_flipped_display_column_with_no_extent_refuses_before_the_subtraction`
  is hand-correct from the code's own axis conventions. Sagittal view right
  is `(0, 1, 0)` and view up `(0, 0, 1)`, so the normal is `(1, 0, 0)` and
  the still axis is i. Index 2 is inside `dims[0] = 4`, so
  `named_index_in_range` passes. The row axis is j, and
  `(0, 1, 0) . (0, 1, 0) = 1` leaves `flip_along_row` off. The column axis
  is k, and `(0, 0, 1) . (0, 0, -1) = -1` turns `flip_along_column` on, with
  `height = dims[2] = 0`. The row guard does not fire and the column guard
  refuses `PlaneOutOfRange { axis: 2, index: 0.0 }`, which is what the row
  asserts.
- **N1, closed.** `10.000_005_000_000_002_f64` has the same bits as
  `10.0 * 1.0000005` in f64, confirmed in Python
  (`10 * 1.0000005 == 10.000005000000002` is `True`).

## Mutations

Each applied with `perl`, run, then restored with `git checkout` of that
file only.

| Mutation | Result |
|---|---|
| Remove the `flip_along_column && height == 0` guard in `named_origin_index` | red: the new row, by underflow panic at `ortho.rs:571` |
| Drop `* length` in `exact_axis_step` | red: `s3_exact_branch_step_carries_the_direction_length` against the literal |

Pass 2's table already showed every other mutation named by passes 1 and 2
red at e4cdd0bd, and this commit changes no source and no existing expected
value bits, so none of the mutations passes 1 and 2 named survives.

## Verification run

- `bin/ocelli.sh test ocelli-volume`: green, every file, `slab_frame.rs`
  now 10 tests.
- `bin/ocelli.sh clippy ocelli-volume` and `bin/ocelli.sh fmt`: exit 0.
- No `target/` at the worktree root, and `crates/` is clean after every
  restore.
