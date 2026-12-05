F-253 slice 3b pass 5: 1 defect, 2 smells, 3 nitpicks.

Commits 34f2b867 and 6395c76f (`git diff 34f2b867^ HEAD -- crates/ocelli-wasm/src/volume.rs`), checked against pass 4 and "Lead rulings after slice 3b review pass 4, 2026-12-01".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 191 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `python3 scripts/prose_check.py` | exit 0, 2,174 files clean |

There is no `target/` at the worktree root afterwards. The tree is clean apart from the untracked links.

## Mutations, each restored with `git checkout` of volume.rs only

| # | Mutation | Result |
|---|---|---|
| M1 | admitted fold: `held.saturating_sub(own_held)` becomes 0 | red: the two-cell row |
| M2 | admitted fold: the whole `held` argument becomes 0 | red: 4 rows |
| M3 | admitted fold: own new image dropped | red: row B, the two-cell row |
| M4 | admitted fold: own new stamp dropped | red: row B, the two-cell row |
| M5 | admitted clone is `own_stamp`, not the new stamp | red: the two-cell row |
| M6 | `own_held` not subtracted | red: row B |
| M7 | `reshow_slab` passes `own_held` 0 | **green**, see S1 |
| M8 | `volume_slab` passes `own_held` 0 | red: row B |
| clamp | `computed.max(held_thickness)` becomes `computed` and the ceiling-0 return becomes 0.0 | red: 5 rows |
| clamp, max only | `computed.max(held_thickness)` becomes `computed` | red: the same 5 rows |
| clamp, ceiling-0 only | `return held_thickness` becomes `return 0.0` | **green**, see S2 |
| refusal clamp | `admit_slab`'s refusal call passes 0.0 for `held_thickness` | red: the reach row, the refusal-record row |
| refusal held | the refusal call passes `held` 0 | red: the refusal row, ceilings |
| refusal clone | the refusal call passes `own_stamp` 0 | **green**, see S2 |
| admitted clamp | the admitted call clamps at 0.0, not `thickness_mm` | red: 5 rows |
| `slab_draw`'s clamp input | `held_thickness` forced to 0.0 | red: the reach row, the refusal-record row |
| `reshow_slab`'s clamp input | `slab.thickness_mm` becomes 0.0 | green, equivalent, see N2 |

Temporary probe rows for D1 and S1 and the refusal-clone probe were added to the test module, run, and removed by `git checkout` of volume.rs.

## The figures, recomputed by hand

One count costs 12 * 24 + 768 = 1,056, a mask row set 768, and one count's stamp and image 96 bytes each.

- Row B at 18,400: the 6.0 draw requests 8,160 and the glue is 1,344. The 8.0 draw meets room 18,400 - 1,344 - 672 = 16,384 and C = floor(15,616 / 1,056) = 14, so count 9 admits and the glue is 1,728. The shown fold is 1,344 - 1,344 + 864 + 864 = 1,728, room 15,808, C = floor(15,040 / 1,056) = 14, S 6, 12.0. With `own_held` dropped it is 3,072, room 14,464, C 12, 10.0. With one fold term dropped the room buys C 15, 14.0. The 12.0 request counts 13 and admits, and 14.0 counts 15 and refuses. All right.
- The two-cell row at 7,700: cell 1 at count 5 requests 6,048 and holds 960. Cell 0 meets room 6,740 and C = floor(5,972 / 1,056) = 5, so count 3 admits, and the glue is 1,536. The shown room is 7,700 - 1,536 - 288 = 5,876, C = floor(5,108 / 1,056) = 4, S 1, 2.0. Under M1 the room is 6,836, C 5, 4.0. Under M5 it is 6,164, C 5, 4.0. The step-above request at 4.0 counts 5 above 4 and refuses. All right. The shown 2.0 equals the held thickness, so this row catches an undercharged fold and not an overcharged one. Row B covers the overcharge direction.
- The refusal row at 20,000: room 20,000 - 1,344 - 672 = 17,984, C 16, S 7, 14.0, before and after the refusal. The unfolded refusal state gives the same 14.0 because the glue already holds the folded state. All right.
- The re-show rows: at 20,000 the computed value is 15,680, C 14, 12.0, and it is clamped to the held 14.0. 16.0 counts 17 above 14. At 21,000 it is 16,104, C 14, 12.0, clamped to 16.0. 18.0 counts 19 above 14. Both comments' `(20,000 - 2,880 - 1,440 - 768) / 1,056` = 14.1 and `(21,000 - 3,264 - 1,632 - 768) / 1,056` = 14.5 are right.
- Ceilings row 2: admitted computed 2.0 clamped to 4.0. Refusal: room 6,048, C = floor(5,280 / 1,056) = 5, S 2, 4.0. Row 4: computed 4.0 clamped to 6.0. The reach row: computed 3.2 clamped to the held 5.0, both at sagittal index 2. All right at the held frame.
- N1 (pass 4) is fixed. The 21,000 doc says 18.0 before the loss and 16.0 after the re-show.

## The helper

`the_maximum_admits_and_a_step_above_refuses` sends the step-above request first and asserts both the return 0 and refusal code 62, slab-budget. A step above that failed for reach (65) or extent would therefore go red rather than pass vacuously. It then puts back `slab_max_mm` and `facts`, which are the only fields a refusal writes, and neither is an admission input. After that it sends the request at the maximum and expects 1. The two requests do meet the same state. Two limits apply. In the re-show rows the at-maximum half is the bitwise short-circuit, so it is true of any held request. The property there rests on the step-above half alone, which is why M7 is masked. And the helper always prices the held frame (cell 0, axial, the row's index), so no row drives the property at a frame other than the held one. That gap is how D1 gets through.

## Defects

**D1. A refusal at a frame other than the held one is clamped at the held thickness, but the short-circuit only fires on the held frame.** The short-circuit in `slab_draw` (around volume.rs 2963) compares `mode`, `index`, `horizontal`, `vertical` and `thickness_mm` by bits. `admit_slab`'s refusal path prices the *requested* frame through `slab_shown_max` and then clamps at `held_thickness`, the thickness of the slab the cell holds at *its own* frame. When the two frames differ, a request at the held thickness on the requested frame goes through the admission and can refuse. The result matches neither reading of the ruling.

- Under the reading where the maximum is the largest the requested frame admits: probe at the refusal-record row's fixture (dims [4, 3, 5], step 1.6, max_tex_3d 7). Draw 5.0 at sagittal 2, then send 5.0 at sagittal 0, which refuses 65. **The shown maximum becomes 5.0.** A fresh request at 5.0 at sagittal 0 returns 0, code 65. Nothing admits at index 0, whose reach is 0, so 0.0 is the value, the one the row pinned before this round. `the_refusal_record_carries_the_requested_frames_maximum` now pins 5.0 and still says "the requested frame's maximum" in its name.
- Under the ruling's literal "a refusal's maximum is the one that state already showed": probe on a 30-slice step-1.0 volume at the default budget. Draw 2.0 at axial 14, and the shown maximum is 28.0. Then send 6.0 at axial 1, which refuses 65. **The shown maximum becomes 2.0**, which is the clamp over index 1's computed 2.0 and not the 28.0 the unchanged state showed.

The clamp is right whenever the frame it prices is the held frame. That covers every admitted path, the re-show, and every row the helper drives. The lead needs to say which frame a refusal's maximum names. (a) The requested frame, which keeps ruling S3 and AC21's "follows the still index". The clamp then applies only when the requested frame equals the held frame bitwise, the refusal-record row goes back to 0.0, and the reach row's refusal stays clamped only if it is at the held index. (b) The held state's own value, so a refusal leaves `slab_max_mm` and the record's maximum as they were. Either way, a row should drive a refusal at a frame other than the held one and then send the property's two requests at the frame the reply names.

## Smells

**S1. M7 is observable, and no row reaches a state that shows it.** The implementer reports M7 green and says the clamp masks it. That is true only at the two re-show budgets, where the computed maximum after the re-show falls below the held thickness. It is not equivalent in general. Re-show a slab thinner than the maximum and the clamp is silent. Probe at 18,624 bytes on the 30-slice fixture: draw 6.0 at axial 14 (count 7), and the first shown maximum is 14.0. After the loss the glue is 672, the retained image alone, and the re-show admits. The correct fold is 672 - 672 + 672 + 672 = 1,344, room 18,624 - 1,344 - 672 = 16,608, C = floor(15,840 / 1,056) = 15, S 7, **14.0**, and the helper's two requests pass. Under M7 the fold is 2,016, room 15,936, C = floor(15,168 / 1,056) = 14, S 6, **12.0**. That is red against the same pin, and the existing 191 rows stay green. The ruling requires M7, "passing own_held as 0", to turn a row red. A thin-slab re-show row at 18,624 with that pin and the helper closes it.

**S2. The refusal path's own terms are partly unpinned.** Two of them can be wrong with the suite green.
- The refusal's clone term: with `own_stamp` passed as 0 in `admit_slab`'s refusal call, the suite stays green. The refusal row's 672 bytes are absorbed by the step bin at 20,000. It is observable at 17,984: draw 6.0, and both the shown maximum and the correct refusal maximum are 12.0 (room 15,968, C 14). Then refuse 16.0. Under the mutation the refusal reports **14.0** (room 16,640, C = floor(15,872 / 1,056) = 15). I confirmed this with a probe. The refusal row at 17,984, or a second refusal at that budget, would pin it.
- `slab_shown_max`'s `ceiling == 0` return of `held_thickness`: replacing it with 0.0 stays green. It cannot be reached on the admitted path, because the post-draw room always buys at least one count. It can be reached on the refusal path for a cell that holds a slab once another cell's glue leaves no room for one count. The short-circuit still admits the held request, so 0.0 would be below the held thickness. A two-cell refusal row at a budget where cell 0's ceiling is 0 would pin it. Under D1's option (a) this only applies at the held frame.

## Nitpicks

**N1. The 20,000 row's comment after the helper says the request at the maximum "runs once more after the helper restored the first-draw state."** The helper restores only the two fields the refusal wrote. Its own at-maximum request has already admitted 14.0 and moved the cell, so the row's next request at 14.0 is the bitwise short-circuit, not a draw. The row is correct, but the comment describes a state that does not exist.

**N2. Two clamp inputs are documented as live but cannot affect anything.**
- `reshow_slab` passes `slab.thickness_mm` with the comment "the refusal's maximum covers the state it leaves". The refusal arm clears `cell.slab` and never reads `refused.max_thickness_mm`, and the admitted path clamps at `thickness_mm`, which is the same value. Forcing it to 0.0 stays green, and the change is equivalent.
- `reshow_draw` (wasm32 only) reads the clamp input from `cell.slab` and says a request equal to the retained slab short-circuits. `recovery_steps` sends a plane `Reshow` only for an entry with no slab, and the `ReshowSlab` fallback runs `reshow_plane_step` only after `reshow_slab`'s refusal arm has cleared `cell.slab`. So `held_thickness` there is always 0.0.

Both comments should say what is true (passing 0.0 at both sites, with that reason, would also do).

**N3. The admitted fold still re-expresses the cell's own post-draw charge** as `slab_stamp_bytes + slab_image_bytes` at the admission's `sample_count`, not through `cell_held_bytes`. The ruling says "calling `cell_held_bytes` for the held term". The values agree today, because the stamp's and the image's counts both come from `slab_sample_count`'s inclusion rule. But this is the one place the charge is written a second time. Computing the admitted maximum after the commit, as `cell_held_bytes(cell)` of the committed cell, would remove that.

## Confirmed

- **D1 and S1 (pass 4), on the held frame.** One function, `slab_shown_max`, now holds the steps, the reach fold and the thickness for every outcome. Outside the tests the only `slab_thickness_for` call and the only `(C - 1) / 2` are in it. `admit_slab` keeps only the request's own reach check, which is the admission and not the maximum, and both call `slab_ceiling` and `named_slab_reach`. On the held frame, a refusal now reports the unfolded state, so pass 4's 20,000 scenario holds: before 14.0, refusal, after 14.0, and the 14.0 request admits. Ceilings row 2's refusal is 4.0, as pass 4 asked.
- **D2 (pass 4).** M1, M5, M6 and M8 are now red. The two-cell row moves the step through the other cell's 960 bytes, and row B reads the maximum after a draw from a cell that already holds a slab.
- **The clamp at the held frame.** An equal request does short-circuit and admit there in every state: after a first draw, after a draw over a held slab, after a refusal (the state is unchanged), and after an admitted re-show (`cell.slab` keeps the same request fields). After a refused re-show the slab is cleared, and the fallback's plane re-show prices with 0.0.
- **`slab_thickness_for`'s error.** It now falls back to 0.0 in place of refusing. That is unreachable: `slab_sample_count` has already passed the same `step_along`, and `steps` is at most `(u32::MAX - 1) / 2`, so `checked_mul(2)` cannot fail.
- **Code.** No `as` cast is added. No new float comparison uses an operator. The clamp is `f64::max`, and every thickness is finite by the time it is held. Every new assertion compares through `to_bits`. The `+ 2.0` step is exact at step 1.0, and it is one control step at these fixtures.
- **Earlier passes.** Nothing that passes 1 to 4 confirmed has regressed. `cell_held_bytes` is still the one held-cost function, `SlabReshowStep::Admit` is still gone, and the suite and the nine GPU rows are green.
