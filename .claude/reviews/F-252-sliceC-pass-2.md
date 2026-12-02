F-252 slice C pass 2: 0 defects, 0 smells, 0 nitpicks.

Reviewed: `git diff HEAD^ HEAD` at 5ca3576b, against pass 1 (`.claude/reviews/F-252-sliceC-pass-1.md`) and "Lead rulings after slice C review pass 1, 2026-11-30" in `.claude/plans/F-252-design.md`. Every ruled item is done, every new row goes red under its mutation, and every hand value recomputes.

## What was run

- `bin/ocelli.sh test ocelli-folder-viewer`: exit 0. `cursor_route_carries_the_moved_shown_when_drawn`, `cursor_route_carries_the_moved_shown_outside`, `cursor_route_round_trips_the_point` and `cursor_route_refuses_a_malformed_body` green.
- `bin/ocelli.sh gate fmt`, `bin/ocelli.sh gate clippy`: exit 0 each. `python3 scripts/prose_check.py`: clean over 2181 files.
- `CARGO_TARGET_DIR` was set to `ocelli-wt/target-f252` for every run. A worktree-root `target/` holding `f216-runs/corpus-identity.txt` appeared during the suite and was removed afterwards.

## Route behaviour unchanged

The commit touches only `examples/folder-viewer/tests/preview.rs`. `git diff HEAD^ HEAD -- examples/folder-viewer/src crates` is empty, so `cursor.rs` and every route are as pass 1 reviewed them.

## Mutations

Each was applied to `examples/folder-viewer/src/cursor.rs`, run with `cargo test -p ocelli-folder-viewer --test preview cursor_`, and restored with `git checkout` of that file only.

| Mutation | Result |
|----------|--------|
| Drawn answer writes `shown: target.shown` (`cursor.rs:200`) | red, only `carries_the_moved_shown_when_drawn` |
| `outside` refusal echoes `target.shown` (`cursor.rs:196`) | red, only `carries_the_moved_shown_outside` |
| Target cell cap `cell >= CELLS` removed (`cursor.rs:290-292`) | red, `refuses_a_malformed_body` at "a target cell past 8", answered 200 |
| `images.len() >= FRAME_LIST_CAP` loosened to `>` (`cursor.rs:295`) | red, `refuses_a_malformed_body` at "a target with one image too many", answered 200 |
| `point` line's y parsed one ULP high (`cursor.rs:271`) | red, only `round_trips_the_point`, the re-sent answer drawing x `0.8750250000000002` |

The last mutation is the one the old threshold-refused row could not catch. The new row now pins the re-sent value through the drawn page x.

## Hand values, PS3.3 C.7.6.2.1.1 and 10.7.1.3

S is IPP (0,0,4), row direction (1,0,0), column direction (0,1,0), Pixel Spacing `0.5\2`, so Δj 0.5 and Δi 2.0. T1 is IPP (6,0,8), row direction (0,1,0), column direction (0,0,−1), the same spacing, Rows 20 and Columns 8, and its normal is (−1,0,0).

- **Moved shown, drawn.** Page (2.5, 1.5) is index (2, 1), world (4, 0.5, 4). T1 lies 2 mm away and the 12 mm plane, IPP (16,0,8), lies 12 mm away, so the nearest is index 0 while the request shows 1. 2 is below 5, i = 0.5 / 2 = 0.25 and j = 4 / 0.5 = 8, so the page point is (0.75, 8.5) inside 8 by 20. This matches `{"cell":1,"shown":0,"x":0.75,"y":8.5}`.
- **Moved shown, outside.** T3 is T1 with Rows 8. The same nearest is index 0, and page y 8.5 falls past Rows 8. This matches `{"cell":1,"shown":0,"refused":"outside"}`.
- **Round trip.** Page y 2.0001 gives index 2.0001 − 0.5 = 1.5001000000000002. The difference lies in [1, 2), whose ULP is finer than 2.0001's, so the subtraction is exact. The world y is 1.5001000000000002 × 0.5 = 0.7500500000000001, and the halving is exact. Page x 2.5 gives world x 4, so the point is (4, 0.7500500000000001, 4). On T1 the distance is 2 mm, so the point is drawn. Page x is 0.7500500000000001 / 2 + 0.5 = 0.875025, and page y is (8 − 4) / 0.5 + 0.5 = 8.5. Node and the route agree on every figure.
- **The three neighbours.** Node, one ULP below, at and above the y value, gives page x 0.8750249999999999, 0.875025 and 0.8750250000000002. All three differ, as the comment says. The texts `0.75005`, `0.7500500000000001` and `0.7500500000000002` parse to those three values, so the last written digit does pick between them.

## N1 and N2

- **N1.** The re-sent `point` line is written with `js_string` for all three numbers. The second expected answer is the drawn `{"cell":1,"shown":0,"x":0.875025,"y":8.5}`, so any change to the re-sent value turns it red, as the nudge mutation shows.
- **N2.** The comment is true. The measurement does run on `js_string`, a Rust model of ECMA-262 Number::toString(10). `env -u NODE_OPTIONS node` writes `String(-1.0000000000000002e-6)` as `-0.0000010000000000000002` and `String(-Number.MAX_VALUE)` as `-1.7976931348623157e+308`, the row's two pinned texts. That cross-check is made at review time and no test runs node, which is what the ruling asked the comment to say.
