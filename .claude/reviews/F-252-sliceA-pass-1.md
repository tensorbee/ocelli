F-252 slice A pass 1: 0 defects, 2 smells, 5 nitpicks.

Reviewed: `git diff HEAD^ HEAD` at `84d3e094`, the four files in `crates/ocelli-volume`, against `.claude/plans/F-252-design.md` (Normative source, Scope item 1, AC7, AC8, Slice A, the lead rulings and the lead approval).

## Commands run

All cargo and `bin/ocelli.sh` runs used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f252`.

- `bin/ocelli.sh test ocelli-volume`: green, every existing reslice, oblique and ortho row unchanged (the diff adds `tests/cursor.rs` and touches no other test file).
- `cargo test -p ocelli-viewport`: green.
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`: green.
- `bin/ocelli.sh clippy ocelli-volume`: green.
- `bin/ocelli.sh fmt`: green.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `bin/ocelli.sh gate nostd`: ALL GREEN, 7 no_std crates.
- `bin/ocelli.sh gate native`: red on the first run, from the host shell's `NODE_OPTIONS` naming a missing cmux preload file (`restore-node-options.cjs`, `MODULE_NOT_FOUND` in the codec wasm runner step). Re-run with `env -u NODE_OPTIONS`: ALL GREEN. Environmental, not the slice.
- `python3 scripts/prose_check.py`: OK over 2157 files.
- A `target/` at the worktree root (233M, codec wasm outputs from the native gate) was removed afterwards.

## Fixtures recomputed by hand

V: dims `[4, 4, 5]`, spacing `[0.5, 0.5, 2]`, identity, voxel `(i, j, k)` at `(0.5i, 0.5j, 2k)`.

AC7. Axial `k = 2`, pixel `(1, 3)`: `(0,0,4) + 1*0.5*(1,0,0) + 3*0.5*(0,1,0) = (0.5, 1.5, 4)`. Sagittal `i = 2`, origin `(1, 0, 8)`, row `(0,1,0)` at 0.5, column `(0,0,-1)` at 2, normal `(0,1,0) x (0,0,-1) = (-1,0,0)`: `p - origin = (-0.5, 1.5, -4)`, column `1.5/0.5 = 3`, row `-4 * -1 / 2 = 2`, distance `0.5`. Matches the plan and `cursor.rs:154-158`. Corners: axial is 4 by 4, so `(0,0) (0,3) (3,0) (3,3)`, sagittal is 4 wide by 5 high, so `(0,0) (0,4) (3,0) (3,4)`. Matches `cursor.rs:177-184`. Zero `column_mm` is `None`, `cursor.rs:193-197`.

AC8. Sagittal hold: anchor `(0,0,0)`, normal `(1,0,0)`, spacing 0.5, index 2, extent 4, plane origin `(1,0,0)`, offset `x - 1`, `f = 2 + 2(x - 1)`.

| x | offset | f | expected | test |
|---|--------|---|----------|------|
| 0.75 | -0.25 | dead zone | Kept | Kept |
| 0.625 | -0.375 | dead zone | Kept | Kept |
| 1.375 | 0.375 | dead zone | Kept | Kept |
| 0.5 | -0.5 | 1 | Moved(1) | Moved(1) |
| 1.5 | 0.5 | 3 | Moved(3) | Moved(3) |
| 0.25 | -0.75 | 0.5 | Moved(1) | Moved(1) |
| -0.25 | -1.25 | -0.5 | Moved(0) | Moved(0) |
| -0.375 | -1.375 | -0.75 | Edge | Edge |
| 1.625 | 0.625 | 3.25 | Moved(3) | Moved(3) |
| 1.75 | 0.75 | 3.5 | Moved(3) | Moved(3) |
| 1.875 | 0.875 | 3.75 | Edge | Edge |

Axial hold at `k = 2`: z 4.75 gives offset 0.75, `f = 2.375`, Kept, as the plan. The extra row z 5.5 gives offset 1.5, `f = 2.75`, Moved(3), also correct by hand. Direct `nearest_index` with extent 4: `0.49999999999999994` (the literal parses to `0.5 - 2^-54`, whose floor is 0 and fraction below 0.5) is 0, `0.5` is 1, `-0.5` is 0, `2.5` is 3, `3.5` is 3, `-0.75` and `3.75` Edge, NaN and extent 0 Unavailable. Every value agrees with the plan. No fixture differs, so no plan amendment.

## What was checked and holds

- Signatures and behaviour match Scope item 1: the two constants, `PlaneLocation`, `within_display_threshold`, `PAGE_PIXEL_CENTRE` and the three page functions, `nearest_index`, `Follow`, `FollowRefusal`, `HeldPlane::follow`, `ObliquePlane::locate`, `named_hold`, the extracted `still_axis` and `offset_from_plane`, `round_half_up_nonneg` as `pub(crate)`, and `floor_nonneg` as the only visibility change.
- `follow` order is offset, dead zone on the offset itself, `f = index + offset / spacing_mm`, `nearest_index`, then the same-index Kept, as Scope item 1 states.
- `voxel_nearest` keeps its behaviour exactly. The negative branch (`Some(0.0)` for `-0.5 < f < 0`, `None` at `-0.5` and below, `None` for non-finite) is untouched, and the non-negative branch is the same floor-plus-half step moved into `round_half_up_nonneg`. Traced `-0.0` through both old and new paths: `Some(0.0)` in each.
- `index_through_point` now calls `offset_from_plane`, and its refusals and result are identical to before.
- No `as` cast in new arithmetic (grep of added lines), `f64::from(u32)` and `u32_from_nonneg_floor` throughout, no `unsafe`, no std-only call (`nostd` gate green). Float equality is only in `same_index`, through the difference's bits, accepting both signed zeros, which is correct for finite inputs (`offset_from_plane` already refuses a non-finite index). Every other float comparison is an ordering, which `float_cmp` does not flag.
- The inward clamp `rounded > f64::from(extent - 1)` is reached only by `f = extent - 0.5`, and `extent - 1` cannot underflow because extent 0 is refused first.
- `named_hold`'s `in_range` check, not named in the extract. Scope item 1 declares `named_hold` returning `Result<(HeldPlane, u32), VolumeError>` without naming the error, and states the extent is `volume.dims[still]`. The only `VolumeError` that signature can carry for a whole index is the range refusal, and `in_range` is the exact check `named_plane` reaches through `reslice` (`ortho.rs:124-132`), so a hold and a reslice of one named cell admit the same indexes. It matches the plan's intent and the signature. It is untested, which is S1.
- The page-pixel move. The plan sequences `value.rs` to slice C, not slice B: Slice C names "`ImagePoint` in `value.rs` calling the moved page-pixel functions with its comment amended" (plan, "Slice C, `POST /cursor`", line 1003). So at the end of slice A, and through slice B, the integrated tree carries two copies of the `0.5` rule, `crates/ocelli-volume/src/sync.rs:28` and `examples/folder-viewer/src/value.rs:49`, and `value.rs:46-48` still says "here and nowhere else". That is sequenced by the plan and not a defect. Slice C must close it. One plan inaccuracy for slice C's reviewer: Scope item 1 says `page_inside` moves from `value.rs:43-54`, but `value.rs` holds only the constant and `ImagePoint`, no inside function, so `page_inside` is new rather than moved.

## Mutation results

Each applied, run with `cargo test -p ocelli-volume --tests`, restored with `git checkout` of that file only.

| Mutation | Result |
|----------|--------|
| dead zone deleted | red, `sagittal_follow_follows_the_q4_rows` |
| `DEAD_ZONE_MM` 0.25 | red, constants and follow rows |
| dead zone `<=` | red, follow rows |
| threshold `<=` | red, `the_threshold_is_a_strict_inequality` |
| `>= 0.5` to `> 0.5` in `round_half_up_nonneg` | red in `cursor.rs` (follow and unit rows) and in `tests/oblique.rs` `nearest_half_index_reads_the_upper_voxel`, with `--no-fail-fast`, so both callers share the step |
| inward clamp removed | red |
| lower edge widened to `-1.0` | red |
| upper edge widened to `extent - 0.25` | red |
| `floor_nonneg(f + 0.5)` in `nearest_index` | red, unit rows |
| `column_mm` and `row_mm` swapped in `locate` | red |
| column cosine negated in `locate` | red |
| `distance_mm` sign flipped | red |
| `page_inside` exclusive right edge | red |
| `index_from_page` adding the centre | red |
| `same_index` check removed | red, axial Kept row |
| `named_hold` anchor at voxel `(1,0,0)` | red |
| `named_hold` `in_range` removed | GREEN, S1 |
| `follow` offset refusal mapped to `Edge` | GREEN, S2 |
| `follow` non-finite `f` mapped to `Edge` | GREEN, S2 |
| `nearest_index` negative branch narrowed to `< -1.0` | green, an equivalent mutant: `floor_nonneg` returns 0 for any magnitude below 1 and the negative fraction never reaches 0.5, so the branch changes no output. Not a finding |
| `is_zero(determinant)` removed in `locate` | green, an equivalent mutant on the fixture: the singular inverse is non-finite and the later finite check refuses it. Not a finding |

## Smells

### S1. `named_hold`'s range refusal has no row

`crates/ocelli-volume/src/ortho.rs:713`. Deleting `volume.in_range(...)` leaves every test green. Failure scenario: a later edit drops or loosens the check (for example to `index < dims` on the wrong axis after an axis-resolver change), and slice D's worker holds a plane at an index `named_plane` would refuse, so `follow` reasons from an index outside `[0, extent - 1]` and the reply names a move from a plane that was never drawn. Fix: add rows in `tests/cursor.rs` that `named_hold(&v, PlaneName::Sagittal, 4)` is `Err(VolumeError::PlaneOutOfRange { axis: 0, index: 4.0 })` and `named_hold(&v, PlaneName::Axial, 5)` is `PlaneOutOfRange { axis: 2, index: 5.0 }`, beside `named_hold(&v, PlaneName::Axial, 4)` admitted with extent 5, so the edge index on each axis is pinned.

### S2. `follow`'s `Unavailable` refusals have no row

`crates/ocelli-volume/src/sync.rs:147` and `:152`. Scope item 1 states "Every non-finite input or a zero normal or spacing is `Err(Unavailable)`", and `FollowRefusal` distinguishes `Unavailable` from `Edge` because the caller treats them differently (Edge means stay quietly, Unavailable means the geometry cannot be used). Mapping either refusal to `Edge` leaves every test green. Failure scenario: a degenerate hold (zero spacing from a single-slice axis, or a NaN point from a worker input) is reported as `edge`, and slice D's reply names the wrong refusal to the page, which then draws "at the edge" for a cell whose geometry is unusable. Fix: rows on the sagittal hold of V: `HeldPlane { spacing_mm: 0.0, ..held }.follow(point_at(1.5), 4)` is `Err(FollowRefusal::Unavailable)`, `HeldPlane { normal: DVec3::ZERO, ..held }` likewise, and `held.follow(Pt::new(f64::NAN, 1.5, 4.0), 4)` likewise. For `:152`, a finite overflow row: `HeldPlane { spacing_mm: f64::MIN_POSITIVE, ..held }.follow(point_at(1.0e300), 4)` gives `offset / spacing` infinite and must be `Unavailable`, not `Edge`.

## Nitpicks

### N1. The test header names V the stack fixture and cites PixelSpacing for it

`crates/ocelli-volume/tests/cursor.rs:3-8`. The plan calls S the stack fixture and V the volume fixture (plan, "Numbered acceptance inventory"), and V has no PixelSpacing attribute, so the PS3.3 10.7.1.3 sentence about "the first PixelSpacing value" describes nothing here. A reader of slice B's `tests/cursor.rs`, which will use S, can be misled. Fix: "The volume fixture V", and drop the PixelSpacing sentence or restate it as V's `spacing[0..3]` along i, j, k.

### N2. Assertions that cannot fail once the line above passes

`crates/ocelli-volume/tests/cursor.rs:135-136` and `:162-167`. After `assert_eq!` pins `x` to `0.5` and `y` to `1.5`, `assert_ne!` against `1.0` and `0.5` is implied, and likewise the `assert_ne!` rows after `assert_location(.., 3.0, 2.0, 0.5)`. They read as extra mutation guards and are not. Fix: delete them and keep the mutation observables in the comment.

### N3. Comment sign disagrees with the assertion

`crates/ocelli-volume/tests/cursor.rs:235`. "Offset 0.375 along the unit normal (-1, 0, 0)" sits above `assert_eq!(deep.distance_mm, -0.375)`. The hold offset is +0.375 along the hold normal `(1,0,0)`, and the plane distance is -0.375 along the display normal `(-1,0,0)`. Fix: "Signed distance -0.375 along the unit normal (-1, 0, 0), the hold offset +0.375 along (1, 0, 0)".

### N4. An unreachable conversion carries an unrelated error name

`crates/ocelli-volume/src/ortho.rs:712`. `still` is always 0, 1 or 2 from `still_axis`, so `u8::try_from(still)` cannot fail, and if it ever did `VolumeError::ObliquePlane` would name the wrong cause. Fix: `let axis = match still { 0 => 0_u8, 1 => 1, _ => 2 };`, the shape `named_plane` already uses for `still` at `ortho.rs:410-420`, or keep the conversion and map it to `PlaneOutOfRange`.

### N5. The unit rows live in the integration test, not where the Tests table puts them

`crates/ocelli-volume/tests/cursor.rs:295-356` against the plan's Tests table row "unit | `nearest_index` on the direct values of AC8, and `page_from_index`, `index_from_page` and `page_inside` at the edges | `crates/ocelli-volume/src/sync.rs` tests". The coverage is equivalent because every function is public and the rows are present, so only the location differs. Fix: either move the rows into a `#[cfg(test)]` module in `sync.rs`, or record in the handoff that the plan's Tests table row is satisfied by `tests/cursor.rs` so slice F's ledger work does not look for them in `sync.rs`.
