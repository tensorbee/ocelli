F-252 slice B pass 1: 2 defects, 2 smells, 4 nitpicks.

Reviewed `git diff HEAD^ HEAD` at `fec15a93` against `.claude/plans/F-252-design.md` (Normative source, Scope items 1 and 2, AC1 to AC5, Slice B, the lead rulings). Every fixture in `crates/ocelli-viewport/tests/cursor.rs` was recomputed by hand from PS3.3 C.7.6.2.1.1 (`Pxyz = Sxyz + Xxyz * Δi * i + Yxyz * Δj * j`) and 10.7.1.3 (row spacing first).

## Commands

All run with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f252`.

- `bin/ocelli.sh test ocelli-viewport`: exit 0, `tests/cursor.rs` 5 passed.
- `bin/ocelli.sh test ocelli-volume`: exit 0.
- `cargo test -p ocelli-folder-viewer`: exit 0, 651 passed, 0 failed, the `/link` rows unchanged.
- `bin/ocelli.sh clippy ocelli-viewport`: exit 0.
- `bin/ocelli.sh fmt`: exit 0.
- `bin/ocelli.sh gate nostd`: exit 0, "7 no_std crate(s) reach no std feature".
- `python3 scripts/prose_check.py`: exit 0.

A `target/` at the worktree root (holding only `target/f216-runs/corpus-identity.txt`, made at 22:15) was removed afterwards as instructed.

## Mutations

Each was applied, `cargo test -p ocelli-viewport --test cursor` run, and the file restored with `git checkout -- <file>`. The tree is clean afterwards.

| Mutation | Result |
|----------|--------|
| Tie to the lower index, `<=` to `<` in `nearest_slice_to_point` | red, AC2 and AC3 |
| Early break on the first increase | red, AC3 row 2 |
| `point_on_plane`'s zero-spacing check removed | red, AC5 S0 |
| `locate_on_plane`'s zero-spacing check removed | red, AC5 T4 |
| `.abs()` removed from the scan | red, AC2 and AC3 |
| Distance sign flipped in `signed_plane_distance` | red, AC1, AC4, AC5 |
| `column` and `row` swapped in `PlaneLocation` | red, AC1, AC4, AC5 |
| PixelSpacing swap in the test-local `plane` helper | red, AC1, AC4, AC5 |
| `<` to `<=` in slice A's `within_display_threshold` | red, AC4 |
| A `None` entry read as distance 0 | red, AC3 row 3 |
| `|| spacing.column_mm() <= 0.0` removed from both new functions | **survives**, S1 |
| `.abs()` added to `locate_on_plane`'s `distance_mm` | **survives**, S2 |
| `locate_on_plane`'s leading `!finite(point)` check removed | survives, behaviour unchanged because the inverse carries the NaN or infinity into `index` and the second check refuses it. No finding |

## The questions the brief asks

**Signatures and behaviour.** `point_on_plane`, `locate_on_plane` and `nearest_slice_to_point` match Scope item 2 exactly (`crates/ocelli-viewport/src/link.rs:183`, `:205`, `:240`). The zero-spacing refusals sit where the plan puts them: `point_on_plane` refuses before `apply` (`:185`), `locate_on_plane` refuses before projecting with the exact `reference_segment` test (`:210`). The distance has one home, `signed_plane_distance` (`:172`), with the absolute value taken only by the scan. The scan keeps the highest index of a tie, skips `None`, and refuses an empty or all-`None` list. Slice B needs none of slice A's rounding step, threshold internals or dead zone, and restates none of them: the threshold is the re-exported `within_display_threshold`, the page conversion is slice A's `page_from_index`, `index_from_page` and `page_inside`. The one gap is the re-export set, D1.

**Route rows.** The plan sequences them to slice C: "Slice C ... and AC1, AC4, AC5 and AC6's route rows" (plan line 1007), and AC5's own row splits it as "Crate rows ... for T4, S0 and the non-finite point, route rows for T2, T3 and S0" (line 923). Slice B's rows are AC1 to AC5's crate rows (line 991), and every one is present and asserted. No AC row the plan gives slice B is left unobserved. The test-local `route` helper is extra composition and does not stand in for slice C's `preview.rs` rows (N2).

**Nearest slice against the walk.** Read in `/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getClosestStackImageIndexForPoint.js`, version 5.8.2 per `@cornerstonejs/tools/package.json:3`. The walk starts at the shown index (`:24-27`), walks up replacing on `<=` and breaking otherwise (`:35-41`), then walks down skipping an equal distance and replacing only on `<` (`:47-56`), skipping a `null` plane (`:32`, `:47`). Worked by hand for AC2's stack z 0, 10, 20: point z 5 gives 1 from shown 0, 1 and 2, point z 15 gives 2 from each, and point z 10 gives 1 from each, so the scan and the walk agree on every row AC2 states. On a spatially ordered stack the distances are unimodal, the walk reaches the same minimum, and its tie lands on the higher index in both scan directions, which is the scan's rule. On AC3 row 2's unordered list the walk from 0 breaks at index 1 (20 against 10) and names 0 at 10 mm, while the scan names 2 at 0 mm. The plan's rule is therefore at least as good: equal on every input where the walk is correct, nearer where the walk stops early, at the price of a full pass bounded by `FRAME_LIST_CAP`.

**Casts, no_std, unsafe.** No `as` in the diff. The crate is `#![cfg_attr(not(test), no_std)]` (`crates/ocelli-viewport/src/lib.rs:9`) and the nostd gate passes. No `unsafe`.

## Fixtures recomputed

- AC1. S index (2, 1, 0): `(0,0,4) + (1,0,0)*2.0*2 + (0,1,0)*0.5*1 = (4, 0.5, 4)`. On T1, `p - IPP = (-2, 0.5, -4)`, `i = 0.5/2.0 = 0.25`, `j = ((0,0,-1).(-2,0.5,-4))/0.5 = 4/0.5 = 8`, distance `(-1,0,0).(-2,0.5,-4) = 2`, page `(0.75, 8.5)`, inside 8 by 20. Matches the plan and `tests/cursor.rs:151`, `:158-165`, `:172`.
- AC2. Distances 10, 0, 10 name 1, 5, 5, 15 name 1, 15, 5, 5 name 2. Matches.
- AC3. Row 1 30, 20, 0, 10 names 2. Row 2 10, 20, 0, 10 names 2. Row 3 10, skipped, 10 names 2. Row 4 both `Degenerate`. Matches.
- AC4. Index x 0.625 gives world x 1.25 and distance 4.75, index 0.5 gives world x 1.0 and distance exactly 5.0, index 0 gives distance 6. The route row from page (1.0, 1.5) locates at (0.25, 8), page (0.75, 8.5), not drawn by the threshold. Matches, and bit-compared.
- AC5. T2 `j = 3.75/0.5 = 7.5`, page y 8.0, inside 8 rows by the inclusive edge. T3 page y 8.5, outside. T4 `Degenerate` before projecting. S0 at page (2.5, 0.75), index (2, 0.25), `Degenerate`. NaN and infinite points `Degenerate`. Matches.
- Every value above agrees with the plan. The one departure is the source's dimensions, D2.

## Defects

### D1. The re-exports Scope item 1 assigns to `ocelli_viewport::link` are incomplete

`crates/ocelli-viewport/src/link.rs:27-35` re-exports `PlaneLocation` and `within_display_threshold` only. Scope item 1 says `ocelli_viewport::link` "re-exports it with the two constants, `PlaneLocation` and the page-pixel functions" (plan lines 476-481), and that `ImagePoint::to_index` and `from_index` call the page-pixel functions "through the `ocelli_viewport::link` re-export" (lines 451-453). Slice B's task list ends "and the re-exports" (line 993). So `DISPLAY_THRESHOLD_MM`, `DEAD_ZONE_MM`, `PAGE_PIXEL_CENTRE`, `page_from_index`, `index_from_page` and `page_inside` are missing.

Failure scenario: slice C moves `examples/folder-viewer/src/value.rs`'s half-pixel rule onto the shared functions (the slice A ruling, line 1419). `examples/folder-viewer/Cargo.toml:16-24` has no `ocelli-volume` dependency, and slice C's file list does not include `crates/ocelli-viewport/src/link.rs`, a single-writer file (line 1175). Slice C must then either add a dependency the plan does not name or write a file outside its slice, or it keeps a second copy of the `+ 0.5` rule, the exact outcome Scope item 1 forbids. The test file shows the gap already: `crates/ocelli-viewport/tests/cursor.rs:35` has to import the page functions from `ocelli_volume` because `link` does not carry them. The extract the implementer worked from (`.claude/scratch/F-252-sliceB-extract.md`) omits Scope item 1, which is the likely cause.

Fix: re-export the six names beside the two already there, for example `pub use ocelli_volume::{DEAD_ZONE_MM, DISPLAY_THRESHOLD_MM, PAGE_PIXEL_CENTRE, PlaneLocation, index_from_page, page_from_index, page_inside, within_display_threshold};` with one doc line, and change `tests/cursor.rs:35` to import them from `ocelli_viewport::link`, so the test proves the re-export a slice C caller will use.

### D2. Source S's dimensions differ from the plan's fixture

The plan's S is "source Columns 4, Rows 3" (plan line 901), and S0 is "S with Rows 1", so Columns 4. `crates/ocelli-viewport/tests/cursor.rs:8` states "20 rows and 8 columns", `source()` builds 20 rows and 8 columns (`:66-67`), and `source_zero_row()` builds Columns 8 (`:80`). No asserted value changes, because a source plane's extent enters no slice B computation. It still breaks the plan's rule that the fixtures are the plan's hand-computed ones, and slice C's route rows build S from the plan, so the crate and route fixtures would then describe two different sources under one name. A source extent also bounds which page points are legal sources: with Columns 4 the AC4 page x values 0.5 to 1.125 and AC1's 2.5 are in range, which the plan's choice was made to keep.

Fix: `source()` with `rows` 3 and `columns` 4, `source_zero_row()` with `columns` 4, and the header line 8 reading "3 rows and 4 columns". The plan is not wrong, so no amendment.

## Smells

### S1. The zero column spacing refusal is unobserved in both functions

`crates/ocelli-viewport/src/link.rs:185` and `:210` test `spacing.row_mm() <= 0.0 || spacing.column_mm() <= 0.0`. AC5's T4 and S0 both zero the row spacing, so deleting `|| spacing.column_mm() <= 0.0` from both functions leaves every row green (mutation table). PS3.3 10.7.1.3 allows a zero value on a single column as well as on a single row, and the plan's AC5 names the class as "a zero-spacing projection read as an index on either plane", with Scope item 2 requiring the refusal "for a zero spacing on either axis".

Failure scenario: a one-column target (Columns 1, PixelSpacing `0.5\0`) with the column clause lost would project through the substituted 1.0. AC1's point on such a T1 gives `i = 0.5/1.0 = 0.5`, page x 1.0, which `page_inside` admits on a width of 1, so the cursor would be drawn at a millimetre value read as a column index.

Fix, as a plan amendment to AC5's crate rows: "T5 as T1 with Columns 1 and PixelSpacing `0.5\0`, a zero column spacing PS3.3 10.7.1.3 allows on a single column. AC1's point is `degenerate` before projecting. Without the check the substituted 1.0 gives `i = 0.5/1.0 = 0.5`, page x 1.0, inside a width of 1. S1 as S with Columns 1 and PixelSpacing `0.5\0`, index `(0.25, 1)`: `point_on_plane` is `degenerate`. Without the check the substituted 1.0 gives world x 0.25." Then add both rows to `ac5_membership_and_refusals`.

### S2. No row asserts a negative signed distance

`locate_on_plane` is documented, by the plan and at `crates/ocelli-viewport/src/link.rs:197-198`, as returning the signed distance along `slice_normal`. Every fixture distance is positive (2, 4.75, 5, 6), so `distance_mm` replaced by its absolute value at `:216` passes every row (mutation table). The flipped sign is caught only because a positive value turns negative.

Failure scenario: a later edit folds the absolute value into the shared helper or into `locate_on_plane` for the threshold's convenience. Slice C and the stack side read the absolute value only, so nothing there notices, and the published signed contract is broken silently for any later caller that reads which side of the plane the point lies on.

Fix: one row in `ac1_projection_and_location` or `ac4_stack_display_threshold`, hand-computed: S index (3.5, 1, 0), page (4.0, 1.5) at the right edge of the plan's 4 columns, gives world `(0,0,4) + (1,0,0)*2.0*3.5 + (0,1,0)*0.5*1 = (7, 0.5, 4)`. On T1 `p - IPP = (1, 0.5, -4)`, so `column 0.25`, `row 8` and `distance_mm = (-1,0,0).(1,0.5,-4) = -1`. Assert `PlaneLocation { column: 0.25, row: 8.0, distance_mm: -1.0 }` and that `within_display_threshold(-1.0)` holds. No plan amendment is needed, because the plan already states the sign.

## Nitpicks

### N1. The module header no longer describes the module

`crates/ocelli-viewport/src/link.rs:1-2` still reads "one frame-of-reference rule, the nearest coplanar image and the reference line where one image plane cuts another", and `:8-9` says "no rule here reads its sign" of the normal. The module now also places a patient point on a plane, locates a point against one and picks the nearest slice, and `locate_on_plane` reports a distance whose sign is the normal's. Fix: add the stack cursor to the first line, and amend `:8-9` to say that `locate_on_plane` reports a distance signed along that normal and that no decision here reads the sign, the threshold and the scan both taking its absolute value.

### N2. The test-local `route` claims to be the route

`crates/ocelli-viewport/tests/cursor.rs:117` calls the helper "The slice B route, the chain the caller runs", and `:166` and `:275` call its uses "The route row". The plan's route rows are slice C's, in `examples/folder-viewer/tests/preview.rs` through `ImagePoint::to_index` (plan lines 919, 923, 1007). Fix: call it "the chain slice C's route will compose, written here from the shared functions so the crate rows exercise it end to end", and call its uses "the composed row", so a later reader does not count slice C's AC1, AC4 and AC5 route rows as already landed.

### N3. An unneeded lint allowance

`crates/ocelli-viewport/tests/cursor.rs:122`, `#[allow(clippy::many_single_char_names)]` on `route`, whose bindings are `source`, `target`, `page`, `index`, `point`, `located` and `drawn`. No single-character name exists. Fix: remove the attribute.

### N4. AC2's walk agreement and AC3 row 2's walk answer are comments only

`crates/ocelli-viewport/tests/cursor.rs:187-191` and `:212-216` state what the oracle's walk returns, and this review confirmed both by hand above, but nothing would fail if the stated walk answer were wrong. Optional fix: a test-local transcription of `calculateMinimalDistanceForStackViewport` (`getClosestStackImageIndexForPoint.js:24-57`, cited by line), asserted to equal `nearest_slice_to_point` for AC2's three points from shown 0, 1 and 2, and to name 0 on AC3 row 2 from shown 0, which makes the plan's "checked against the walk for every shown index" executable.
