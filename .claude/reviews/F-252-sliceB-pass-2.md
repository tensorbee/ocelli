F-252 slice B pass 2: 0 defects, 0 smells, 2 nitpicks.

Confirming pass on `git diff HEAD^ HEAD` at `9f732f16`, slice B fix round 1, against pass 1 (`.claude/reviews/F-252-sliceB-pass-1.md`) and "Lead rulings after slice B review pass 1, 2026-11-29" (`.claude/plans/F-252-design.md:1422`). Every pass 1 finding is resolved, no asserted value moved, and both new row sets go red under their mutations.

## Commands

All run with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f252`.

- `bin/ocelli.sh test ocelli-viewport`: exit 0, `tests/cursor.rs` 5 passed.
- `cargo test -p ocelli-folder-viewer`: exit 0.
- `bin/ocelli.sh clippy ocelli-viewport`: exit 0.
- `bin/ocelli.sh fmt`: exit 0.
- `bin/ocelli.sh gate nostd`: exit 0, all green.
- `python3 scripts/prose_check.py`: exit 0.

A `target/` at the worktree root, holding only `target/f216-runs/corpus-identity.txt` again, was removed afterwards. The tracked tree is clean.

## Mutations

Each applied alone, `cargo test -p ocelli-viewport --test cursor` run, and the file restored with `git checkout -- <that file>`.

| Mutation | Result |
|----------|--------|
| `|| spacing.column_mm() <= 0.0` removed from `point_on_plane` only | red, AC5 `cursor.rs:469` (S1) |
| `|| spacing.column_mm() <= 0.0` removed from `locate_on_plane` only | red, AC5 `cursor.rs:463` (T5) |
| `distance_mm: distance_mm.abs()` in `locate_on_plane` | red, AC1 `cursor.rs:254` |
| `oracle_walk` upward `<=` to `<` | red, AC2 `cursor.rs:301` |
| `oracle_walk` upward `break` to `continue` | red, AC3 `cursor.rs:336` |

Each column clause is now observed on its own, which is stronger than the ruling's "both removed".

## D1

`crates/ocelli-viewport/src/link.rs:35-38` re-exports `DEAD_ZONE_MM`, `DISPLAY_THRESHOLD_MM`, `PAGE_PIXEL_CENTRE`, `PlaneLocation`, `index_from_page`, `page_from_index`, `page_inside` and `within_display_threshold`, every item Scope item 1 names (plan lines 476-481), beside the existing `FrameOfReferenceUid`. `crates/ocelli-viewport/tests/cursor.rs:37-40` imports the five functions and the type through `ocelli_viewport::link`, and the direct `ocelli_volume` import is gone. The three constants are not imported, N1.

## D2

`plane` takes `(position, row, column, row_mm, column_mm, rows, columns)` (`cursor.rs:43-51`). `source()` passes `0.5, 2.0, 3, 4`, so Rows 3 and Columns 4, `source_zero_row()` passes `0.0, 2.0, 1, 4`, and the header (`cursor.rs:8`) reads "3 rows and 4 columns". A source extent enters no slice B computation (`point_on_plane` reads spacing, cosines and IPP only), and every source index used stays inside the new extent: AC1 (2, 1), AC4 x 0.5 to 0.625 on row 1, S0 (2, 0.25) on Rows 1, S1 (0.25, 1) on Columns 1. No assertion line changed in the diff, which is consistent with that.

## S1 and S2, re-derived from PS3.3 C.7.6.2.1.1 and 10.7.1.3

`Pxyz = Sxyz + Xxyz * Δi * i + Yxyz * Δj * j`, Pixel Spacing row spacing first, so the second value is Δi.

- S2 row (`cursor.rs:242-264`). Index (3.5, 1, 0) on S: `(0,0,4) + (1,0,0)*2.0*3.5 + (0,1,0)*0.5*1 = (7, 0.5, 4)`. On T1 `p - IPP = (7,0.5,4) - (6,0,8) = (1, 0.5, -4)`. `i = X.d / Δi = 0.5 / 2.0 = 0.25`, `j = Y.d / Δj = 4 / 0.5 = 8`, distance `(-1,0,0).(1,0.5,-4) = -1`. `within_display_threshold(-1)` holds since `|-1| < 5`. Matches the assertions, all exact in binary.
- T5 row (`cursor.rs:453-463`). T1 with Columns 1 and `0.5\0`. AC1's point (4, 0.5, 4), `p - IPP = (-2, 0.5, -4)`. The X (0,1,0) component is 0.5, so with 1.0 substituted for Δi the index would be 0.5, page x 1.0, which `page_inside` admits on width 1 by its inclusive edge (`crates/ocelli-volume/src/sync.rs:66-67`). The row asserts `Degenerate` and the mutation confirms the check is what refuses it.
- S1 row (`cursor.rs:464-472`). S with Columns 1 and `0.5\0`, index (0.25, 1): with 1.0 substituted the point would be `(0.25, 0.5, 4)`. The row asserts `Degenerate`, red without the clause.

## The oracle_walk transcription

Compared line by line with `@cornerstonejs/core` 5.8.2 (`package.json` version `5.8.2`), `dist/esm/utilities/getClosestStackImageIndexForPoint.js:9-59` and `planar.js:16-45`.

- Initial `distance: getDistance(current) ?? Infinity, index: current` (`:24-27`) is `distance(shown).unwrap_or(f64::INFINITY), shown`. Faithful.
- Upward loop (`:28-42`): `null` continues, `<=` replaces with `i + current + 1`, else break. The Rust `shown + 1..stack.len()` with the absolute index is the same. Faithful.
- Downward loop (`:43-57`): from `current - 1` down to 0, `null` or `=== closest` continues, `<` replaces, else break. Same order of tests in Rust. Faithful.
- Return `distance === Infinity ? null : closestStack` (`:58`) is `(closest.0 != INFINITY).then_some(closest.1)`. An empty list gives `null` in both (`:12-14` and the `None` from `stack.get(0)`).
- Distance: `planeEquation` with `D = n . IPP` and `planeDistanceToPoint` as `|n.p - D| / |n|` unsigned (`planar.js:16-24`, `:38-45`). The transcription uses `|n.(p - IPP)|` over the unit `slice_normal`. These are equal in exact arithmetic and may round differently in general, but on the axial fixtures (normal (0,0,1), integer heights) both are exact. Faithful for these rows, and the comment says so.
- `to_bits()` against `===`. JavaScript `===` on numbers differs from bit equality in two places only: `+0 === -0` is true where the bits differ, and `NaN === NaN` is false where equal bits match. Neither is reachable here. Both distances come from `.abs()`, which clears the sign bit, so a zero is always `+0` (as `Math.abs` gives in JavaScript), and `locate_on_plane` refuses every non-finite projection, so `d` is never NaN. `closest.0` is a finite such distance or `+INFINITY`, which `===` and bit equality treat alike. The bit comparison is therefore exactly `===` on every value the walk can see, which is a slightly stronger statement than the comment's "for these exact binary distances".

The one place the transcription departs from cornerstone is N2.

## Nitpicks

### N1. Three re-exported constants are unobserved

`crates/ocelli-viewport/tests/cursor.rs:37-40` imports five of the eight re-exports. Deleting `DEAD_ZONE_MM`, `DISPLAY_THRESHOLD_MM` or `PAGE_PIXEL_CENTRE` from `link.rs:36` leaves every row green, and nothing outside `ocelli-volume` reaches them through `link` yet (`examples/folder-viewer/src/value.rs:49` still holds its own `PAGE_PIXEL_CENTRE`, which slice C replaces). The ruling says the test imports "them". Slice C's compile would catch the loss, so this is not a smell. Fix: import the three through `ocelli_viewport::link` and add one line in `ac4_stack_display_threshold`, for example `assert_eq!((DISPLAY_THRESHOLD_MM, PAGE_PIXEL_CENTRE), (5.0, 0.5));` citing `ReferenceCursors.js:275` and the folder viewer's page convention, with `let _ = DEAD_ZONE_MM;` or a dead-zone value row if the plan states the constant.

### N2. The walk's doc comment folds an Ocelli refusal into the oracle's skips

`crates/ocelli-viewport/tests/cursor.rs:189-192` says a slice the oracle reads no geometry from "and a projection `locate_on_plane` refuses both answer nothing and are skipped". cornerstone's `getPlaneMetadata` (`getClosestStackImageIndexForPoint.js:60-76`) reads the cosines and IPP only, never Pixel Spacing, so the oracle measures a zero-spacing slice that `locate_on_plane` refuses and the transcription skips. A non-finite distance also differs: the oracle's upward loop breaks on NaN (`NaN <= x` is false) where the transcription skips. Neither is reachable on the axial fixtures (spacing 0.5 and 0.5, `cursor.rs:135-145`), so no row is wrong. Fix: say that the refusal of a zero-spacing or non-finite projection is the transcription's, not the oracle's, and is unreachable on these fixture stacks, or compute the distance as `slice_normal().dot(p - position_vector()).abs()` with no spacing check, which is the oracle's own reading.
