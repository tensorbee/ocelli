F-253 slice 3b pass 3: 1 defect, 1 smell, 2 nitpicks.

Commit 3141d5c5 (`git diff HEAD^ HEAD`, `crates/ocelli-wasm/src/volume.rs` and `bin/ocelli.sh`), checked against pass 2 and "Lead rulings after slice 3b review pass 2, 2026-11-30".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 187 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `python3 scripts/prose_check.py` | exit 0, 2,172 files clean |

There is no `target/` at the worktree root afterwards, and the tree is clean apart from the untracked links.

## Mutations, each restored with `git checkout` of volume.rs only

| Ruling | Mutation | Result |
|---|---|---|
| D1 | `reshow_slab` passes `SLAB_RESHOW_SAMPLE_BYTES` as the maximum's term | red: `a_slab_reshows_reported_maximum_equals_the_one_before_the_loss` |
| D1 | `admit_slab`'s `max_ceiling` folds `request_sample_bytes` | red: the same row |
| D1 | `admit_slab`'s admission folds `max_sample_bytes` | red: `a_slab_reshow_at_the_exact_budget_readmits_the_retained_image`, `the_slab_reshows_clone_term_is_the_nothing_the_recovery_left` |
| D1 | first-draw call site passes the re-show term as the maximum's | red: the new row |
| D1 | `max_ceiling` takes `held` 0 | red: `the_slab_ceilings_are_hand_computed_before_any_grid`. **The new row stays green**, see D1 below |
| S3 | `slab_reshow_steps(true)` puts `Admit` back, refused returns `[Admit]` | red: `the_slab_reshow_moves_the_surface_only_after_its_admission` |
| S3 | refused list `[MoveToSlab]` | red: the same row |
| pass 2 S5 | `reshow_entries` keeps the mirror | red: five rows, now including the D1 and S1 rows, because S2's rule makes them read the mirror |
| pass 2 S5 | admitted path's mirror takes the wrong width | red: `an_admitted_slab_reshow_sets_the_stamp_mirror` |

## The D1 row's figures, recomputed by hand

The fixture is 4 by 3 with 30 slices at step 1.0, and the slab is at axial index 14. The reach is min(14, 29 - 14) = 14, so it never caps. 6.0 mm counts 7 samples. The row set is 3 * 256 = 768. The first draw's per-count cost is 12 * 24 + 768 = 1,056, so the request is 7 * 1,056 + 768 = 8,160. The ceiling before the loss is floor(19,232 / 1,056) = 18, which gives 8 steps and 16.0 mm. The image is 4 * 3 * 7 * 8 = 672. The re-show admission ceiling is floor(18,560 / 960) = 19. The maximum's ceiling is floor(18,560 / 1,056) = 17, which gives 8 steps and 16.0 mm. Under the mutation it is 19, which gives 9 steps and 18.0 mm. Every figure in the comment is arithmetically right. The S1 correction, 672 + 8,160 = 8,832 or 672 bytes over, is right.

I re-ran pass 2's throwaway scenario as a temporary row, since removed. At budget 20,000 it reports 16.0 before the loss and 16.0 after the re-show, so the reported case is fixed.

## Defects

**D1. The ruling's invariant holds at budget 20,000 only because floor((C - 1) / 2) maps 17 and 18 to the same 8 steps. On an identical device at budget 21,000 the maximum after a re-show is not the one before the loss.** The maximum before the loss is computed at `held` 0. The re-show computes its maximum at `held` = the re-showing cell's own retained image, 672, with the first-draw term. That makes the two ceilings differ by the image, and the row's own comment derives 18 and then 17 without saying so. Here is the same throwaway scenario at budget 21,000:

- Before the loss: C = floor(20,232 / 1,056) = 19, 9 steps, **18.0 mm**.
- After an admitted re-show: C = floor(19,560 / 1,056) = 18, 8 steps, **16.0 mm**.

I ran this, and the output was `before 18 ... after 16`. The ruling says "A row pins the reported maximum after a re-show equal to the one before the loss on an identical device". The code does not have that property, and the row cannot see the gap. The mutation that drops `held` from the maximum's ceiling leaves the new row green.

The same scenario surfaces a related problem that existed before this commit. The first draw's maximum is computed at `held` 0, so it never charges the cell's own new stamp and image. A re-request at that maximum then refuses. At 20,000 the first draw shows 16.0, and a re-request at 16.0, with `held` set by S2's rule to 1,344, returns 0 with a maximum of 14.0. At 21,000 it shows 18.0, and the re-request refuses with 16.0. So the figure that matches "the user's next request", which is what D1's rationale says the maximum bounds, is neither the pre-loss figure nor the re-show figure in general. It happens to equal the re-show figure at 21,000 and neither figure at 20,000.

Fix (the lead's choice):
- (a) Keep the ruling's invariant. Compute the re-show's maximum at `held` minus the re-showing cell's own retained image, which is the `held` the first draw saw. Then move the row to a budget where the two ceilings fall in different step bins, such as 21,000, so that dropping the subtraction turns it red.
- (b) Rule that both the first draw and the re-show report what the cell's next request admits, meaning `held` including its own stamp and image plus the clone term. Pin that with a row that sends a fresh request at the shown maximum and expects 1.

Either way, the row needs a budget where 17 and 18 do not collapse.

## Smells

**S1. S2's rule exists in three inline copies in tests and in no function, and the doc names a function that cannot express it.** `slab_held_cell_bytes`' doc now says "the wasm32 glue sums this term per worker cell over those two fields". But that function takes one set of dimensions and returns stamp plus image for that one grid. The rule needs the stamp from `slab_stamp` and the image from `slab` separately, and in the re-show case the first is `None` while the second is `Some`. The doc's own next sentence says that summing this function over `cell.slab` charges a dead stamp. The D1 exact-budget row, the S1 row and the new row each carry the same 25-line closure, so slice 4 would write a fourth copy. Separately, the two older rows `the_held_term_charges_the_retained_image` and the one above it (volume.rs around 13338 and 13403) still say "The per-cell term the wasm32 glue sums over the graph's held slab rows". That is the source the new doc rejects. Those rows also take the image from the mirror's dimensions rather than from `cell.slab`. The fix is a host-compiled `fn cell_held_bytes(cell) -> u64`, stamp from the mirror plus image from `slab`. The three rows and slice 4's sum should call it, its doc should say what this doc says, and the two older comments should name it. This is the same class as pass 2's S2: the doc that tells slice 4 what to sum still points at the wrong thing.

## Nitpicks

**N1. `SlabReshowStep::Admit` is now never constructed.** The `#[allow(dead_code)]` hides it today. When slice 4 removes the allow to consume the enum, rustc will report "variant `Admit` is never constructed" and `-D warnings` will fail. Either drop the variant, since the caller's admission is not a list member, or slice 4 should be told to drop it.

**N2. The `gate gpu` comment's "nine" is right today**: `grep -c '#\[ignore'` over volume.rs gives 9, and the `--ignored` run passes 9. But S3's ruling has slice 4 add a fourth named GPU row, so the count goes stale in the next slice. That is the count-in-prose shape CLAUDE.md warns about. Slice 4 should update it in the same change.

## Confirmed

- **D1:** the term split is correct at both call sites and in `admit_of`, and the admission still folds the re-show term.
- **S1:** the figure is fixed.
- **S2:** the rows stage `held` by the mirror plus image rule. Because of that, M9 now turns the D1 and S1 rows red too.
- **S3:** the lists start after the admission, both list pins go red, and the comment says the driven half cannot see a surface. The canvas.rs seam comment is still true.
- **Nitpicks:** `reshow_slab`'s doc now says what the rows set.
- **Code:** no `as` cast is added. No float is compared with an operator, since every new maximum assertion goes through `to_bits`.
- **Earlier passes:** nothing pass 1 or pass 2 confirmed has regressed. The suite and the nine GPU rows are green, and pass 2's mirror mutations still go red.
