F-253 slice 4 pass 6: 0 defects, 0 smells, 1 nitpick.

This pass reviews 5f790dcd (`git diff HEAD^ HEAD -- crates/ocelli-wasm/src/volume.rs`), the coordinator's test-only fix for pass 5's S1 and N1. Scratch is in `.claude/scratch/glm/rev-253-s4-p6` (`mut.py`, the logs).

## Scope of the commit

The commit touches two files. `crates/ocelli-wasm/src/volume.rs` changes only inside `mod tests`, in two rows: `the_rebind_flag_resets_at_the_bind_step_inside_the_loop` and `the_failure_arm_keeps_going_after_a_refused_move_back`. The other file is `.claude/reviews/F-253-slice4-pass-5.md`, the pass 5 report itself, added as a record. No shipping function, doc comment outside the two rows, or other file moved.

## Checks run on the tree under review

`CARGO_TARGET_DIR` was exported to `target-f253` for every cargo and `bin/ocelli.sh` run.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 223 passed, 21 ignored |
| `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root. The added lines carry no `as` cast, no `unsafe`, no em-dash, and no semicolon outside code.

## Mutations, each applied to the shipping function and restored with `git checkout` of `volume.rs` only

| # | Mutation | Result |
|---|---|---|
| MO | `reshow_failure_arm` runs `plane_fallback().await` first, then `refusal_push()`, then answers the fallback's result | red, `the_failure_arm_keeps_going_after_a_refused_move_back`, at the new `fallback_saw` assertion (left 0, right 1) |
| MC | `rebind_loop` keeps running steps after a failing one, records the first error and returns it after the loop | red, `the_rebind_flag_resets_at_the_bind_step_inside_the_loop`, at the new `ran_after_failure` assertion (left 1, right 0) |

Both reds fire at the assertion this commit added, not at an older one, so each new assertion is what catches its mutation. `git status` was clean of `volume.rs` after each restore.

## Reachability of the MC assertion

`rebind_steps(true)` answers `Configure, Bind, RebindStored, RebindSlabRow` (`volume.rs:1242-1253`). The row's closure fails at `RebindStored`, so with `has_slab == true` the `RebindSlabRow` step follows the failure and a continuing loop runs it, incrementing `ran_after_failure`. With `has_slab == false` no step follows `RebindStored`, so that iteration cannot catch MC and does not need to. The `for has_slab in [false, true]` loop covers the true case. MC's red at `left: 1` confirms exactly one step ran after the failure.

## Comments checked against the code

- "Steps the loop ran after the failing one, which must stay 0." True. The counter increments only when `failed` is already set at a step's entry.
- The existing closure comment "a slab row's rebind never reached" is now pinned by that assertion, which closes pass 5's N1.
- "The push has already run when the fallback starts, so a swapped order reads 0 here and the row goes red." True, and MO shows it. The closure records `order` at its own call, which is when the fallback future is created. That is stricter than the future's poll order: a shipping shape `let fut = plane_fallback(); refusal_push(); fut.await` would also go red although a lazy `async fn` would behave the same. No shipping shape can poll the fallback before the push while calling it after, so the row has no false green. This closes pass 5's S1.
- "the push and the fallback each ran once" on `order.get() == 2`. True in combination with the `pushed` and `fell_back` asserts above it: each closure is `FnOnce`, both ran, and the sum is 2.

## Defects

None.

## Smells

None.

## Nitpicks

**N1.** Both rows' doc comments list what they are red under, and neither names its new red. `the_rebind_flag_resets_at_the_bind_step_inside_the_loop`'s doc ends "Red when the reset moves after the rebind loop, ..." with nothing for a loop that keeps going after a failure, which `rebind_loop`'s own doc promises ("and no later step running"). `the_failure_arm_keeps_going_after_a_refused_move_back`'s doc says "Red when the arm returns early on a failed move back, the push and the fallback then never running" and not "and when the fallback runs before the push". The docs are incomplete rather than false. A clause on each would keep the row's doc the list of its reds, the form pass 4 and pass 5 confirmed for these rows.
