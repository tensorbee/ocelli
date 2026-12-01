F-253 slice 3b pass 7: 1 defect, 3 smells, 2 nitpicks.

Commit 10ec8dde (`git diff HEAD^ HEAD`: `crates/ocelli-wasm/src/volume.rs`, `examples/folder-viewer/src/volume-worker.js` and its test, `scripts/pin_and_size_check.py`), checked against pass 6 and "Lead rulings after slice 3b review pass 6, 2026-12-01".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 199 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0, volume wasm 4,383,164 bytes, baseline 4,364,767, ceiling 4,583,005 |
| `python3 -B -m unittest discover -s scripts/tests` (the `VOLUME_EXPORTS` change) | exit 0 under `.venv/bin/python3`, 967 tests. Under the system python it errors on one import, `numpy` in `test_video_corpus`, which is the environment and not this diff |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0, 661 passed |
| `python3 scripts/prose_check.py` | exit 0, 2,176 files clean |

A `target/` appeared at the worktree root during the run (wasm-pack's build) and was removed. The tree is clean apart from the untracked links.

## Mutations and probes, each restored with `git checkout` of volume.rs only

| # | Mutation | Result |
|---|---|---|
| M8 at its original site | `slab_draw` passes `own_held` 0 (volume.rs 3118) | green |
| M7 at its original site | `reshow_slab` passes `own_held` 0 (3642) | green |
| M3 at its original site | `admit_slab`'s `own_committed` image becomes `None` (4217) | green |
| M5 at its original site | `admit_slab` passes `own_stamp` for `own_new_stamp` | green |
| identity | `shown_max_mm`'s slab branch calls `slab_shown_max(held, own_stamp, held_slab.thickness_mm)` directly, no fold | **green, see S3** |
| mode term dropped from the frame test | | red: the mode row alone |
| horizontal term dropped | | red: the horizontal row alone |
| vertical term dropped | | red: the vertical row alone |
| read's clamp input 0.0 (1553) | | red: 9 rows, the D1 row among them |
| read's `held` is the cell's own charge alone (1506) | | red: the S1 row and the other-cell row |
| refusal's value not recorded (`slab_refusal_max` never written) | | red: 6 rows, the three frame rows among them |
| probe P7A | slab refusal at a resolved frame, then a `volume_plane` refusal (mode 9), then `volume_refusal_max()` | **`Some(0.0)`, see S1** |
| probe P7B | the S1 row's sequence without re-summing `slab_held_bytes` after cell 1's draw, then cell 0 requests one step above its shown 12.0 | **admits, see S2** |

## The rows the ruling names, driven

- **After a refusal at another frame.** `after_a_refusal_at_another_frame_the_read_names_the_held_frame` reads `volume_slab_facts(0)` after the sagittal 0 refusal. It names 5.0, and the helper at sagittal 2 passes: 8.2 refuses 65 and 5.0 short-circuits. Hand check: stamp and image at count 3 are 96 * 3 = 288 bytes each, the computed thickness at one step is 3.2, and the clamp raises it to the held 5.0. The row goes red with the read's clamp input at 0.0. `the_refusal_record_carries_the_requested_frames_maximum` pins the refusal's own field at 0.0 and the `volume_facts` read at 5.0. Its helper call at sagittal 0 now uses the count-one 0.8, which is a real at-maximum half.
- **After another cell draws.** `after_another_cell_draws_the_first_cell_s_read_reflects_it` reads 14.0, then 12.0 after cell 1's 10.0 draw. Hand check: room 20,000 - 3,456 - 672 = 15,872, ceiling floor(15,104 / 1,056) = 14, S 6, 12.0. The helper then refuses 14.0 (count 15) and admits 12.0 (count 13). The row goes red with the read's `held` at the own charge alone. See S2 for the input the row sets by hand.
- **Mode, horizontal and vertical.** Each row is red with its own comparison dropped and green otherwise. The mode row requests the acquired plane at the held index so that the mode code is the only term that differs. Pass 6's S2 is closed.

## Defects

**D1. The third export contradicts the approved plan, and no ruling covers it.** The plan's Scope says (`.claude/plans/F-253-design.md:448-450`): "The two new exports, `volume_slab` and `volume_slab_facts`, join `VOLUME_EXPORTS` ... No other export is added". The Boundary section (`:887`) also lists exactly those two. `volume_refusal_max` is a third export, and it is in `VOLUME_EXPORTS`. The size row, AC27, is not breached (4,383,164 against a ceiling of 4,583,005). The pass 6 ruling says "a refusal reply carries the requested frame's maximum in its own field, the value slice 3a's refusal record names". That reads naturally as the page reply's top-level `maxThicknessMm` beside `drawn`, with its value taken from `SlabRefusal.max_thickness_mm`. It does not say how the value crosses the boundary. Every route needs either a new export or a layout change: `volume_slab`'s `u32` return, `last_refusal`'s `u32`, or a refusal ring event, which the page does not read per message (S3 of slice D). A third export is the smallest of these and follows the `volume_refusal_code` pattern. It is still a departure from an explicit "No other export is added". The fix is the lead's. Either amend Scope and Boundary to name `volume_refusal_max` and say what it returns, or name a different channel. The implementer listed the export in the report, so nothing is hidden. It is the plan that needs to change, or the code.

On stored state: yes, `VolumeWorker.slab_refusal_max` is a value kept between the refusal and the export's read. It is worker state, not a cell field. No cell read consults it, so it cannot leak into `slab_facts` or `facts`, and the ruling's "never written into the cell" holds. It is the same kind of record as `last_refusal`. Its lifetime is wider than its doc says, see S1.

## Smells

**S1. `slab_refusal_max` outlives the refusal it names, and its doc says otherwise.** The only clear is at the top of `VolumeWorker::slab` (volume.rs 2955). The export's doc (5302 to 5307) says it is "`None` after a call that drew ... and after any other refusal". Probe P7A gives a slab refusal at sagittal 0 (`Some(0.0)`), then a plane refusal, and `volume_refusal_max()` still answers `Some(0.0)`. A plane draw, a window call or a construct also leaves it standing. The page reads it only right after `volume_slab` returns 0, so no page reply is wrong today. The record still outlives its reply, which is the kind of state the pass 6 ruling withdrew from the cell. Tie its lifetime to `last_refusal`: clear it in `record_refusal` for every recorded call, and set it only on a slab refusal whose frame resolved. Or fix the doc to describe the slab-only lifetime. A row that drives P7A would pin whichever is chosen.

**S2. The read and the admission now take `held` from two different sources.** The admission's `held` is `self.slab_held_bytes` (volume.rs 3117 and 3641). Slice 4's glue owns that value, and today only the tests write it. `shown_max_mm` computes its own `held` as the sum of `cell_held_bytes` over every cell (1506). Before this commit the stored maximum used the admission's own `slab_held_bytes`. The two agree only while something keeps `slab_held_bytes` equal to the sum. Every two-cell row does that by hand after each draw (for example 14,377, and 14,664 in the S1 row). Probe P7B runs the S1 row without the second re-sum. The read shows 12.0, and a request at 14.0 admits under the admission's stale 1,344, so the property fails. In the shipped wasm `slab_held_bytes` is always 0. With two slab cells, the shown maximum then sits below what admits. That is the conservative direction, but the property still fails. The lead should choose one source. Either the read takes `self.slab_held_bytes`, so slice 4's glue alone makes another cell's draw visible, or the admission takes the same sum and `slab_held_bytes` retires. Either way, slice 4's brief should name the invariant.

**S3. The admission's maximum is dead in production, and the read's fold is an identity.** `SlabAdmission.max_thickness_mm` is computed on every admitted draw and re-show. No production path reads it, and `#[cfg_attr(not(test), allow(dead_code))]` silences the lint that says so. Every input that feeds only that field is therefore dead in production:
- `admit_slab`'s `own_held` parameter, and its call-site arguments in `slab_draw` (3118, M8's site) and `reshow_slab` (3642, M7's site),
- `own_committed` in `admit_slab` (4217, M3's and M4's site),
- `own_new_stamp` in `admit_slab` (4216, M5's site),
- the `admitted_shown_max` call that combines them (4221).
That is why all five go green at their original sites. The implementer's note is accurate, but the code should go rather than stay. In `shown_max_mm`, `own` is `cell_held_bytes(cell)`, and `own_committed` is `slab_state_bytes` over the same mirror and the same `cell.slab` image. They are the same expression, so `held - own + own_committed == held`. The identity probe, which removes the fold, leaves all 199 rows green. "M3, M4, M5, M7 and M8 at the read" are therefore red only because each one breaks one side of that identity. They pin nothing about the admission. The property helper is what pins the read against the admission. Recommendation: `shown_max_mm`'s slab branch calls `slab_shown_max(held, own_stamp, held_slab.thickness_mm)` directly. The admitted fold, the `own_held` parameter and the field leave `admit_slab`, or the field and its computation go behind `#[cfg(test)]` as `sample_count`, `step_mm` and `ceiling` already do (pass 3a's N3 precedent). The pure `admit_of` rows that pin `admitted.max_thickness_mm` then move to the read or go. `admitted_shown_max` then has no caller and goes too. The lead should rule on which way the pure rows go, because pass 5's N3 kept the field for them.

## Nitpicks

**N1. The JS fallback puts the held frame's read in the refused reply's top-level `maxThicknessMm`.** When `volume_refusal_max` answers nothing, `runSlab` copies `volume_facts`' trailing maximum into the field that otherwise names the requested frame (`volume-worker.js` 1056 to 1066). Plan line 436 gives the field only to "a slab refusal that reached the frame". The old code did the same, so this is not a regression. When the frame did not resolve, the field then means the cell's own maximum and not the requested frame's. Either leave it out (the drawn record already carries it) or have the header contract say so. The new vitest row pins the current choice.

**N2. The input-tuple assertion compares the cell with itself.** The row at volume.rs 14495 to 14522 asserts `cell_held_bytes(cell) == slab_state_bytes(image tuple, image tuple)`. That pins the stamp mirror against the retained image. It does not pin the admission's `sample_count` from `slab_sample_count` against the image's, which was pass 6's named residual. If S3 removes the admission's fold, the residual goes away and so does the reason for this assertion.

## Confirmed

- **No cached maximum remains.** `Cell.slab_max_mm` and `PlaneFacts.max_thickness_mm` are gone. `PlaneFacts::encode` and `SlabFacts::encode` take the maximum as an argument. `facts` and `slab_facts` both call `shown_max_mm`. The plane path, the slab admit, the slab refusal and both re-show paths write no maximum. In the JS, `maxThicknessMm` appears only in `parseFactsRecord` (651) and the refusal path. Neither stores it.
- **Layouts.** The facts record is still 64 bytes and the slab facts record 96, with the maximum at 56..64. The JS parser, its length checks and the vitest fixtures are unchanged and green. The only new consumer surface is `volume_refusal_max`. It is in the vitest glue stub, `runSlab` and `VOLUME_EXPORTS`, and those are its only references in the repository.
- **Pass 6.** D1: the refusal leaves the cell alone, and the reads name the held frame's clamped value. S1: another cell's draw moves the next read, with the S2 caveat. S2: three frame-term rows, each red alone. N1: the `admit_slab` and `slab_shown_max` docs state the current rule. N2: `count_one` in the helper. N3: `volume_slab`'s doc says the page sends `plane` at 0 and the worker refuses `slab` at 0. The tuple assertion exists, see N2.
- **Code.** No `as` cast is added. Every new float equality compares through `to_bits`: the helper's 0.0 branch and the rows' pins. The clamp is still `f64::max` over finite values. The rows' step values, 2.0 at step 1.0 and 3.2 at step 1.6, are one control step, and the count-one values, 1.0 and 0.8, are half a step. All of them are exact in `f64`.
- **Earlier passes.** Nothing that passes 1 to 6 confirmed has regressed. `slab_shown_max` is still the one function, `cell_held_bytes` is still the one held-cost entry point, the frame test is still the blend short-circuit's own comparison without the thickness term, and the suite and the nine GPU rows are green.
