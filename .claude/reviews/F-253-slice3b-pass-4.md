F-253 slice 3b pass 4: 2 defects, 1 smell, 2 nitpicks.

Commit 81d57f6b (`git diff HEAD^ HEAD`, `crates/ocelli-wasm/src/volume.rs`), checked against pass 3 and "Lead rulings after slice 3b review pass 3, 2026-12-01".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 188 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `python3 scripts/prose_check.py` | exit 0, 2,173 files clean |

There is no `target/` at the worktree root afterwards. The tree is clean apart from the untracked links.

## Mutations, each restored with `git checkout` of volume.rs only

| # | Mutation in `admit_slab`'s maximum or its callers | Result |
|---|---|---|
| M1 | other cells' `held` dropped: `held.saturating_sub(own_held)` becomes `0` | **green, 188 passed** |
| M2 | the whole maximum `held` argument becomes `0` | red: both new rows |
| M3 | own new image dropped from the fold | red: both new rows |
| M4 | own new stamp dropped from the fold's `held` | red: both new rows |
| M5 | the maximum's clone is `own_stamp`, not the new stamp | red: both new rows |
| M6 | `own_held` not subtracted | red: both new rows |
| M7 | `reshow_slab` passes `own_held` 0 | red: both new rows |
| M8 | `volume_slab` passes `own_held` 0 | **green, 188 passed** |

## The figures, recomputed by hand

Every figure in the two new rows' docs and in ceilings rows 2 and 4 is arithmetically right. One count costs 12 * 24 + 768 = 1,056 at the first-draw term and 12 * 16 + 768 = 960 at the re-show term. One count's stamp and image are 96 bytes each.

- At 20,000: 8,160, floor(19,232 / 1,056) = 18, glue 1,344, room 17,984, floor(17,216 / 1,056) = 16, so 7 steps and 14.0. The 16.0 request needs 18,720 bytes, which is more than 17,984, so it refuses. The 14.0 request needs 16,608 and admits. Then the glue is 2,880, the retained image is 1,440, the re-show ceiling is floor(17,792 / 960) = 18, the room is 15,680, and floor(14,912 / 1,056) = 14 gives 12.0. The 12.0 request needs 14,496 and admits. The glue becomes 2,496, and floor(15,488 / 1,056) = 14, so 14.0 refuses.
- At 21,000: floor(20,232 / 1,056) = 19, room 18,984, floor(18,216 / 1,056) = 17, so 16.0. The 18.0 request refuses. The 16.0 request needs 18,720, which is 264 bytes inside the room, and admits. Then 3,264, 1,632, floor(18,600 / 960) = 19, room 16,104, floor(15,336 / 1,056) = 14, so 12.0. The 14.0 request needs 16,608 and refuses. The 12.0 request admits.
- Ceilings row 2: 6,048 - 960 - 480 = 4,608 and floor(3,840 / 1,056) = 3, so 2.0. Row 4: 8,640 - 480 - 1,344 - 672 = 6,144 and floor(5,376 / 1,056) = 5, so 4.0.

I re-ran pass 3's 21,000 throwaway scenario as a temporary row, since removed. It prints `before 16 after 16`. With no request between the draw and the loss, equality before and after the re-show now holds, which is the consequence the ruling says follows.

The 20,000 row's after-half is not vacuous. The admission at 12.0 is a real admission, since the held slab is 14.0 and the bitwise short-circuit is not taken. The refusal at 14.0 runs against the state after that 12.0 draw, which is a fresh request and not the held one. M7 turns the half red through the `after` pin. But the step-above refusal runs against a state whose shown maximum the row never reads. It is linked to the 12.0 the row pinned only through the hand arithmetic, because count 13 and count 15 happen to give the same 14-count ceiling. See D2.

## Defects

**D1. On a refusal the shown maximum is not what the cell's next request admits.** The fold charges the refused request's own new stamp and image as if it had landed, but a refusal leaves the cell's state untouched. `slab_draw`'s refusal arm writes `refused.max_thickness_mm` into `cell.slab_max_mm` and `facts.max_thickness_mm` (volume.rs around 3054). So the control shows a maximum below what admits, and the figure depends on how far above the maximum the refused request was. I drove this with a temporary row, since removed, at 20,000 on the new rows' fixture:

- 6.0 draws, and the glue is set to 1,344. The shown maximum is 14.0.
- 16.0 refuses. **The shown maximum becomes 12.0.** The fold charges count 17's stamp and image: 20,000 - (1,344 - 1,344 + 1,632 + 1,632) - 1,632 = 15,104, and floor(14,336 / 1,056) = 13, so 6 steps.
- A fresh request at 14.0, one step above the shown 12.0, **returns 1**.

The new 20,000 row walks right past this. After its refusal at 16.0 it sends the request at `before`, 14.0, and not at the maximum the refusal just showed. Ceilings row 2 also pins the wrong value. Its refusal at 6.0 carries `Some(2.0)`, but in the same state, with nothing held at budget 6,048, the same row's request at 4.0 admits. The ruling is "a fresh request at the shown maximum admits and one step above refuses", and that rule covers every reply that sets the control. The refusal's maximum has to be the rule at the state the refusal leaves: `held` and `own_stamp` as they are, with no fold, at the first-draw term. For `volume_slab` that is exactly the `ceiling` the admission already computed, and for the plane cell case it is `slab_max_for_plane`'s rule. A row should send a request one step above a refusal's shown maximum and expect it to refuse, at both budgets, and row 2's pinned 2.0 becomes 4.0.

**D2. The rows do not pin `held` from anyone but the cell itself, and they do not pin `own_held` on a re-request, so two of the ruling's named inputs can be wrong with the suite green.** The ruling says each row goes red "when the maximum ignores `held`". Both new rows run with a single cell, so the glue `held` always equals `own_held` and `held - own_held` is 0 whatever `held` is. M1 drops that term entirely and the suite stays green. Ceilings row 4 is the only row with another cell's `held`, and its 480 bytes are absorbed by the step bin: 6,624 / 1,056 also floors to 5. M2 is red only because zeroing the whole argument also drops the own new stamp and image. M8 is green because no row reads the maximum after a draw made from a non-empty cell. The maximum after the 14.0 draw is overwritten by the re-show before anyone reads it, and the one after the 12.0 draw is never read. Under M8 that maximum would be 10.0 where 12.0 is right. Fix:
- Read `slab_max_mm` after the 14.0 draw (the 20,000 row) and after the 16.0 draw (the 21,000 row), and drive that state's request at the maximum and one step above. This also closes the after-half gap noted above.
- Add a two-cell row in which the other cell's held slab moves the maximum by at least one step bin, so that M1 goes red.

## Smells

**S1. There is still more than one derivation of the maximum.** `admit_slab` (around 4084) and `slab_max_for_plane` (around 4176) each run `slab_ceiling`, then `(C - 1) / 2`, the named-reach fold and `slab_thickness_for`. The ceiling function is shared, but the steps, reach and thickness logic is written twice. The two agree today because their inputs agree for a plane cell. The fold's "new stamp plus new image" also re-expresses `cell_held_bytes` from the plane's dimensions instead of calling it. D1's fix is the natural point to collapse these: one function that takes the state the outcome leaves (`held`, `own_stamp`) and returns the maximum. `admit_slab` would call it with the folded state on admission and the unfolded state on refusal, and the plane path and the plane re-show would call it as they do now. The ruling asks for the maximum to be "derived from the same admission rule the request meets, not from a separate term, so the two cannot drift". That holds for the ceiling and not yet for the rest.

## Nitpicks

**N1. The 21,000 row's doc says 16.0 is "the figure the pre-pass-3 code showed too".** Pre-pass-3 code showed 18.0 before the loss at 21,000: pass 3 ran it and printed `before 18 ... after 16`, and the implementer's own M2 note says the same. 16.0 was its figure after the re-show. The sentence should say that, or be dropped.

**N2, for the lead. Under option (b) the shown maximum is regularly below the cell's own held thickness.** At 20,000 the cell holds 14.0 and shows 12.0. At 21,000 it holds 16.0 and shows 12.0. A range input clamps its value to `max`. Slice 4's page wiring must not treat the clamped value as a new request, or the first redraw after a slab draw would shrink the slab on its own. This follows from the ruling and is not a defect in this commit. It is worth one line in slice 4's brief.

## Confirmed

- **S1 (pass 3):** `cell_held_bytes(&Cell)` is the one host-compiled function, with the stamp from the mirror and the image from `cell.slab`. Every test sum calls it, and no inline closure remains. `slab_held_cell_bytes` is gone, and so are its `dead_code` allows and `slab_image_bytes`'. The only remaining "graph's held slab rows" wording is the doc's sentence rejecting that source.
- **N1 (pass 3):** `SlabReshowStep::Admit` is removed. Nothing names it, and the enum doc and the two list pins agree.
- **D1 (pass 3), partly:** on the admitted path, both for a first draw and after a re-show, the maximum is now the next request's admission at the post-draw state. M2 to M7 are red, and every hand figure is right. Pass 3's 21,000 equality scenario holds.
- **Code:** no `as` cast is added. No float is compared with an operator. Every new thickness assertion goes through `to_bits`. The `+ 2.0` in the rows is exact at step 1.0.
- **Earlier passes:** nothing passes 1 to 3 confirmed has regressed. The suite and the nine GPU rows are green, and the re-show step lists still pin the order after the admission.
