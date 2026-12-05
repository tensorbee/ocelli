F-253 slice 4 pass 5: 0 defects, 1 smell, 1 nitpick.

This pass reviews fix round 4, 858c0c2a (`git diff HEAD^ HEAD`). It is checked against pass 4 and the "Lead rulings after slice 4 review pass 4, 2026-12-02" section of the plan. Scratch is in `.claude/scratch/glm/rev-253-s4-p5` (`battery.sh`, `mut.py`, the logs).

## Checks run on the tree under review

`CARGO_TARGET_DIR` was exported to `target-f253` for every cargo and `bin/ocelli.sh` run. `crates/ocelli-wasm/pkg` was deleted first, so both wasm figures come from this tree.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 223 passed, 21 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter) | exit 0, 21 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` (volume-worker) | exit 0 |
| `bin/ocelli.sh gate gpu` | exit 0, ALL GREEN |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0 |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Main 2,229,038 (ceiling 2,317,649). Volume 4,399,633 (baseline 4,364,767, ceiling 4,583,005) |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root. No added line has an `as` cast or `unsafe`. The round adds no wgpu call.

## Mutations, each applied to the shipping code and restored with `git checkout` of that file only

| # | Mutation | Result |
|---|---|---|
| MS2A | `rebind_loop` applies the flag after the loop, `rebind_flag_step(RebindStep::Bind, ..)` | red, `the_rebind_flag_resets_at_the_bind_step_inside_the_loop` |
| MS2D | `reshow_failure_arm` returns `Err` when `reshow_move_back` answers false | red, `the_failure_arm_keeps_going_after_a_refused_move_back` |
| MPA | `reshow_failure_arm` drops the fallback's answer and returns `Ok` | red, the same row |
| MO | `reshow_failure_arm` runs the fallback before the refusal push | **green**. See S1 |
| MC | `rebind_loop` keeps running steps after a failing one, then returns the first error | **green**. See N1 |

## Defects

None.

## Smells

**S1. The failure arm row says the push runs before the fallback, and its assertion cannot fail on that order.**

In `the_failure_arm_keeps_going_after_a_refused_move_back` (`volume.rs`, the first block), both closures increment the same `order` counter. The check is then `assert_eq!(order.get(), 2, "the push runs before the fallback, the arm's order")`. A count of 2 shows only that both ran. MO swaps the two in `reshow_failure_arm` and the row stays green. The block's comment ("the push before the fallback") and the row's doc ("The arm's order is the move back, the refusal push, the plane fallback") claim an order that no assertion pins. The fix is for the fallback closure to record `order` at its own call and for the row to assert that the push had already run then. For example, the fallback asserts `pushed.get()`, or the closures record 1 and 2 into separate cells.

## Nitpicks

**N1.** `rebind_loop`'s doc says a failing step leaves "and no later step running". The rebind row's closure comment says "a slab row's rebind never reached". The code does both through `run_step(step)?`. No assertion pins it, though, and MC stays green. A `RebindSlabRow` arm in the row's closure that records a call, plus an assertion that it never ran for `has_slab == true`, would pin it.

## Ruling items confirmed

- **S1, the loop.** `rebind_loop` (`volume.rs:1296`) is host-compiled and runs `rebind_steps(held_slab)` over the caller's `run_step` closure. It applies `rebind_flag_step`'s answer after each step's closure succeeds. canvas.rs `volume_rebind_surface` (`canvas.rs:791-853`) calls it. Its `run_step` closure is the former loop body, one arm per step, each now answering `Result`. Its `apply_flag` closure is a bare write to `row.surface_on_slab`. The placement is no longer in canvas.rs. MS2A on the shipping function is red.

  The arguments are now read once, before the loop. That is the same as reading them at the bind step, because no closure writes `rows`. Only `apply_flag` borrows it mutably, and the wasm32 clippy run proves the two borrows compile. `on_slab` and `held_slab` fall back to `false` when the row is missing. That fallback cannot happen, because `id` was already resolved from the same row with `?`.
- **S1, the driver's arm.** `reshow_failure_arm` (`volume.rs:1341`) is host-compiled and runs `reshow_move_back`, then the push, then the fallback, and answers with the fallback's result. The glue's `Some(Err(error))` arm calls it with `volume_move_surface`, the `reshow_slab_draw_failed` push and `|| reshow_plane_step(&entry)`, then applies `.await?`. The fallback future is created inside the arm, after the push, which is the old order. MS2D and MPA on the shipping function are red.
- **The two doc sentences.** The rebind row's doc now says what it pins, and MS2A shows it: "Red when the reset moves after the rebind loop, the failing step then reading the flag still true". The S2 row's doc in `surface_state.rs:502-510` is also right. It names `rebind_loop`'s row as the placement's red, and that row runs the same host function over a failing step closure. S1 above is a third sentence, a new one.
- **No other decision in canvas.rs wasm32 code for the slab or surface paths.** The other `surface_on_slab` sites (`canvas.rs:169, 338, 499, 535, 600, 618, 629, 1071-1100`) are the ones pass 4 confirmed. They ask `SurfaceState` and the `MovePlan` it answers. This round does not touch them.
- **Nothing pass 1 to 4 confirmed has regressed.** The diff touches only the re-attach loop, the driver's failure arm, their docs and rows. The full host suite and the 21 adapter rows are green.
