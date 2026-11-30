F-252 slice C pass 1: 0 defects, 2 smells, 3 nitpicks.

Reviewed: `git diff HEAD^ HEAD` at adbf5c7f, against `.claude/plans/F-252-design.md` (Normative source, Scope item 3, the route halves of AC1, AC4, AC5 and AC6, Slice C and the lead rulings).

## What was run

- `bin/ocelli.sh test ocelli-folder-viewer`: exit 0, the twelve `cursor_` rows green.
- `bin/ocelli.sh test ocelli-viewport`: exit 0.
- `bin/ocelli.sh gate fmt`, `gate clippy`, `gate docs`: exit 0 each.
- `env -u NODE_OPTIONS npm run lint`: exit 0. `python3 scripts/prose_check.py`: clean. `python3 scripts/unsafe_allowlist_check.py`: clean.
- `link.mjs`, `window-link.mjs` and `window-link.mjs --browser --viewer <release binary>`, each under `with-timeout.sh 1500`: exit 0 each. `/link` behaviour is unchanged: `link.rs` gains only `pub(crate)` on `Listed`, its two fields, `common_frame`, `small_number` and `listed`.
- The worktree-root `target/` the suites left was removed. No viewer was left running.

## Checks that came back clean

- **One copy of every rule.** `cursor.rs` calls `point_on_plane`, `nearest_slice_to_point`, `locate_on_plane`, `within_display_threshold`, `page_inside` and `same_frame_of_reference` through `ocelli_viewport::link`, and holds no threshold, dead zone, rounding, normal or distance. The grep of the diff's added lines for literals, `abs`, `floor`, `round`, comparisons against 5 and `as` finds none in source. `value.rs`'s `PAGE_PIXEL_CENTRE` is gone and `ImagePoint::to_index` and `from_index` call `index_from_page` and `page_from_index`. The only other `0.5` arithmetic in the folder viewer is `display.rs`'s resampler (`display.rs:170-171`, `:253-254`), a different convention that predates this story and is out of scope.
- **No `as` cast, no `unsafe`.** The test helper `js_string` uses `usize::try_from`.
- **The measured number-field length.** `env -u NODE_OPTIONS node` gives `String(-1.0000000000000002e-6)` as `-0.0000010000000000000002`, 25 characters, and `String(-Number.MAX_VALUE)` as 24. A 2,000,000-value random bit search and a 64-neighbour sweep of every power of ten from 1e-7 to 1e21 found nothing longer than 25. The exact-cap row writes all three point numbers at that 25-character text, and the one-byte-over row declares `CURSOR_BODY_CAP + 1` and sends no body.
- **Hand recomputation, PS3.3 C.7.6.2.1.1 and 10.7.1.3.** Token order is `Sx,Sy,Sz,Xx,Xy,Xz,Yx,Yy,Yz,rowSpacing,columnSpacing,rows,columns` (`preview.rs:4588-4596`), so S is Rows 3, Columns 4, Δj 0.5, Δi 2.0 and T1 is Rows 20, Columns 8.
  - AC1: page (2.5, 1.5) is index (2, 1), world (0,0,4) + (1,0,0)·2.0·2 + (0,1,0)·0.5·1 = (4, 0.5, 4). On T1 p − IPP = (−2, 0.5, −4), distance along (−1,0,0) is 2, i = 0.5/2 = 0.25, j = 4/0.5 = 8, page (0.75, 8.5), drawn. Matches the plan and the row.
  - AC4: page x 1.125 gives index 0.625, world x 1.25, distance 4.75, drawn at (0.75, 8.5). Page x 1.0 gives distance exactly 5, `threshold`. Page x 0.5 gives distance 6, `threshold`. Matches.
  - AC5: T2 gives p − IPP = (−2, 0.5, −3.75), j = 7.5, page y 8.0 on Rows 8, drawn at (0.75, 8). T3 gives j = 8, page y 8.5 past Rows 8, `outside`. Matches.
  - AC5 S0: page (2.5, 0.75) is index (2, 0.25). With the zero-spacing refusal removed, `index_to_world` substitutes 1.0, so world (4, 0.25, 4), distance 2 to T1, i = 0.125, j = 8, page (0.625, 8.5), drawn. The mutation run printed exactly `{"point":[4,0.25,4],"targets":[{"cell":1,"shown":0,"x":0.625,"y":8.5}]}`, the plan's "world y 0.25" carried through.
  - Moved shown: planes at x 10 and 16 lie 6 and 12 mm from (4, 0.5, 4), so the nearest is index 0, which is not below 5, `threshold` with shown 0. Matches.
  - Round trip: 0.65 − 0.5 = 0.15000000000000002 and ×2 = 0.30000000000000004, distance 5.699999999999999, `threshold`. Matches.
- **The replacement order mutation.** The implementer's first mutation, calling `within_display_threshold(0.0)` before the scan, could never change an answer. The replacement makes the threshold refusal echo the request's `shown` instead of `k`, which `cursor_route_carries_the_moved_shown` catches (request 1, nearest 0). It is meaningful and is the row that pins "a threshold refusal still carries the new shown". The same guarantee for the `outside` refusal and the drawn answer has no row, see S1.
- **Mutations applied, run and restored with `git checkout` of that file only:**

| Mutation | Result |
|----------|--------|
| `>` to `>=` at the header-time cap, `serve.rs` | red, `cursor_body_cap_admits_the_largest_body` |
| finite filter removed in `number` | red, `cursor_route_refuses_a_malformed_body` |
| 25-character length check removed in `number` | red, malformed body |
| source zero-spacing refusal removed, `ocelli-viewport` `point_on_plane` | red, `cursor_route_refuses_a_zero_spacing_source` |
| threshold check removed | red, four rows |
| `page_inside` check removed | red, `answers_each_target_size` |
| frame-of-reference check removed | red, `refuses_another_frame` |
| `no-plane` mapped to `degenerate` | red, `answers_a_missing_plane` |
| source cell accepted as a target | red, malformed body |
| repeated cell accepted | red, malformed body |
| point written with `{:.3}` | red, seven rows |
| source cell cap removed | red, malformed body |
| `shown >= len` to `>` | red, malformed body |
| column and row swapped into `from_index` | red, four rows |
| `ImagePoint::to_index` shifting the wrong way | red, seven rows |
| drawn answer echoing the request's `shown` | **green**, S1 |
| `outside` refusal echoing the request's `shown` | **green**, S1 |
| target cell cap removed | **green**, S2 |
| `FRAME_LIST_CAP` check `>=` to `>` | **green**, S2 |
| `is_ascii` filter removed | **green**, N3 |

## The CURSOR_BODY_CAP departure

The plan says the cap is "derived the same way from the grammar's longest lines, one source or point line and `CELLS` target lines". Read literally that is max(source line, point line) + `CELLS` target lines. A source line is 432 bytes and a point line 149, so the literal reading sizes the cap from the source line. But a source body cannot carry `CELLS` targets, because its own cell is refused as a target (Scope item 3, "never the source's"). The literal cap would then be a length no admitted body reaches, and AC6's row, "a body of exactly `CURSOR_BODY_CAP` bytes is parsed", could not be written. The implementer's cap, a point line and `CELLS` target lines, is the longest body the grammar admits. The `const` assertion at `serve.rs:5028-5031` pins that the point form is at least the source form, and the exact-cap row proves that body is parsed. This matches the plan's intent, which is that the cap is the longest admitted body and that AC6's exact-cap row exists. The plan's sentence needs an amendment so it does not read as the other formula. Proposed replacement for the first sentence of Scope item 3's last paragraph (`.claude/plans/F-252-design.md:605-607`):

> The body cap, `CURSOR_BODY_CAP`, sits beside `LINK_BODY_CAP` (`serve.rs:4957-4962`) and is the longest body the grammar admits, a `point` line and `CELLS` target lines, because a `source` line's own cell is never a target and so a stack-source body carries at most `CELLS - 1` of them. A `const` assertion pins that this form is at least a `source` line and `CELLS - 1` target lines, and a second pins it below `BODY_CAP`.

## Smells

**S1. The moved `shown` on a drawn answer and on an `outside` refusal has no row.** `examples/folder-viewer/src/cursor.rs:196` and `:198-203`. Scope item 3 says `shown` is set to `k` before the threshold and membership tests and that "a `threshold` or `outside` refusal still carries the new `shown`". Only the threshold half is pinned, by `cursor_route_carries_the_moved_shown` (`tests/preview.rs:5390`). Every drawn row and the `outside` row list one image and show index 0, and the cap row's scan ties to the index the request already shows, so `k` always equals the request's `shown`. Failure scenario: a later edit writes `target.shown` in the drawn answer or the `outside` refusal. The page then never scrolls a stack target under the cursor when the nearest slice is drawable, the primary case, and every test stays green. Both mutations were applied and both stayed green. Fix: two rows beside the moved-shown row. One lists T1 then `CURSOR_TARGET_TWELVE_MM` and shows 1, expecting shown 0 drawn at the AC1 page point. One lists T3 then `CURSOR_TARGET_TWELVE_MM` and shows 1, expecting shown 0 `outside`. The values are AC1's and AC5's, already hand-computed.

**S2. Two parse refusals have no row.** `examples/folder-viewer/src/cursor.rs:290-292` refuses a target cell at or past `CELLS`, and `:295-297` refuses more than `FRAME_LIST_CAP` images on one target line. Removing the first, or moving the second from `>=` to `>`, leaves every row green. Failure scenario: the target cell cap is dropped and a body naming cell 9 or 99999 is answered rather than refused whole, contrary to AC6's "refused whole on any departure". Both bodies stay under the header cap, so the parse is the only guard. Fix: add "a target cell past 8" (`target 9 0 ...`) and "a target with one image too many" (`FRAME_LIST_CAP + 1` images of `- -`, about 262 KB, under the cap) to `cursor_route_refuses_a_malformed_body`.

## Nitpicks

**N1. The round-trip row re-sends with Rust's `Display`, not `String(number)`, and its second answer carries no number.** `examples/folder-viewer/tests/preview.rs:5437`. The comment says the point is "re-sent ... on a point line written the way String(number) writes", but the line is `format!("{x} {y} {z}")`, Rust's `Display`. The two agree for these three values. They differ for any value below 1e-6 or at or above 1e21, where JavaScript writes an exponent and `Display` does not. The re-sent answer is `threshold`, so a re-sent value off in its last digits would answer the same. The first literal comparison already pins the written text exactly, so AC6's stated wrong implementation, fixed decimals, is rejected. Fix: write the re-sent line with the file's own `js_string`, and, if a source point can be found whose world coordinate has no short decimal form and whose projection is drawn with a page coordinate that depends on that last digit, use it so the second answer pins the value.

**N2. The 25-character bound is measured against a Rust model of `String(number)`, not JavaScript.** `examples/folder-viewer/tests/preview.rs:5581` and `js_string` at `:5677`. `FLOAT_FIELD_CHARS` measures the writer itself, Rust's `{:e}`. Here the writer is the page, and the test measures a reconstruction of ECMAScript's Number::toString rules. Node confirms 25 today, by the two pinned texts and a random and per-binade search. Failure scenario: the model's fixed-notation window drifts from ECMAScript's and the test still agrees with itself. Fix: say in the comment that `js_string` models ECMA-262 Number::toString(10), or add one vitest row asserting `String(-1.0000000000000002e-6).length === 25`.

**N3. The `is_ascii` filter is unobservable.** `examples/folder-viewer/src/cursor.rs:218-220`. Every field already refuses a non-ASCII byte: the words match exactly, `small_number` takes digits, `listed` takes digits and `.`, and `f64` parse and the token parser reject the rest. The "a non-ASCII byte" row (`tests/preview.rs:5529`) is refused by the UID rule, and removing the filter leaves it green. It mirrors `/link` and is harmless as a guard. Fix: either a short comment that it is defensive and the field rules also refuse, or leave it and drop the claim that the row exercises it.
