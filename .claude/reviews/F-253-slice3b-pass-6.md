F-253 slice 3b pass 6: 1 defect, 2 smells, 3 nitpicks.

Commit 32e48b7a (`git diff HEAD^ HEAD -- crates/ocelli-wasm/src/volume.rs`), checked against pass 5, "Lead rulings after slice 3b review pass 4" and "Lead rulings after slice 3b review pass 5, 2026-12-01".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 194 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `python3 scripts/prose_check.py` | exit 0, 2,175 files clean |

There is no `target/` at the worktree root afterwards. The tree is clean apart from the untracked links.

## Mutations, each restored with `git checkout` of volume.rs only

| # | Mutation | Result |
|---|---|---|
| M1 | admitted fold: `held.saturating_sub(own_held)` becomes 0 | red: the two-cell row |
| M2 | admitted fold: the whole `held` argument becomes 0 | red: 5 rows |
| M3 | `own_committed`'s image becomes `None` | red: row B, the two-cell row, the 17,984 row |
| M4 | `own_committed`'s stamp becomes `None` | red: the same 3 rows |
| M5 | admitted clone is `own_stamp`, not `own_new_stamp` | red: the two-cell row, the 17,984 row |
| M6 | `own_held` not subtracted | red: row B, the thin re-show row |
| M7 | `reshow_slab` passes `own_held` 0 | **red: the thin re-show row alone** |
| M8 | `slab_draw` passes `own_held` 0 | red: row B |
| clamp | `computed.max(held_thickness)` becomes `computed` and the ceiling-0 return becomes 0.0 | red: 6 rows |
| clamp, max only | `computed.max(held_thickness)` becomes `computed` | red: the same 6 rows |
| new A | refusal call's `own_stamp` becomes 0 | **red: the 17,984 row alone** |
| new B | `return held_thickness` becomes `return 0.0` | **red: the zero-ceiling row alone** |
| D1 revert | `slab_draw`'s clamp input is the held thickness at any frame | red: the refusal-record row |
| frame test, `index` term dropped | | red: the refusal-record row |
| frame test, `mode` term dropped | | **green**, see S2 |
| frame test, `horizontal` term dropped | | **green**, see S2 |
| frame test, `vertical` term dropped | | **green**, see S2 |
| refusal call's `held` 0 | | red: 3 rows |
| refusal call's clamp input 0.0 | | red: the reach row, the zero-ceiling row |
| admitted call's clamp input 0.0 | | red: 6 rows |

Probe rows were added to the test module, run, and removed by `git checkout` of volume.rs. They are described where they bear on a finding.

## Probes

- **Pass 5's second case.** 30 slices, step 1.0, default budget. 2.0 at axial 14 shows 28.0. 6.0 at axial 1 refuses 65 and shows **2.0**, index 1's own value, reach 1. The helper at axial 1 (2.0 admits, 4.0 refuses 65) passes. Right under option (a).
- **Mode differs, same index bits.** The AC21 fixture: 5.0 at sagittal 2, then 3.2 at coronal 2 refuses 65 and shows 0.0, coronal 2's reach being 0. The helper at coronal 2 passes. Under the `mode` term dropped it shows 5.0 and the probe goes red.
- **Horizontal differs at the held named frame.** Two cells at 20,000. Cell 0 draws 14.0 at axial 14 and cell 1 draws 2.0, so cell 0's computed value falls to 12.0 below its held 14.0. Cell 0 then sends 16.0 at axial 14 with horizontal 0.5. It refuses 62 and shows 12.0, unclamped because the request is not bitwise the held one. 12.0 with horizontal 0.5 admits. Under the `horizontal` term dropped it shows 14.0, and 14.0 with horizontal 0.5 counts 15 above the 13-count ceiling and refuses. The probe goes red.
- **Refusal at another frame, then a re-show.** The AC21 fixture: 5.0 at sagittal 2, a refusal at sagittal 0, then loss and an admitted re-show. The maximum is 5.0 again and the helper at sagittal 2 passes. The admitted re-show rewrites the stored value.
- **Refusal at another frame, then the held frame.** See D1.
- **Two cells, the other cell drawing after.** See S1.

## Defects

**D1. After a refusal at another frame, the cell's stored maximum names that frame while the cell, the drawn record and the page are all back at the held one.** On a refusal, `slab_draw` writes the requested frame's value into `cell.slab_max_mm` and the drawn `facts.max_thickness_mm` (slice 3a's D2 mechanism). Those two fields persist past the reply. `slab_facts` serves the first. `facts`, which the window and resize replies carry, serves the second. The design has the page restore the drawn still index from a refused reply's drawn record. Probe on the AC21 fixture: 5.0 at sagittal 2, then 5.0 at sagittal 0, which refuses 65. `slab_facts(0)` then reads **index 2, thickness 5.0, maximum 0.0**, a record whose maximum is below its own held thickness. At that record's frame, a request one control step above the stored maximum, 3.2 at sagittal 2, **admits** (count 3, one step, reach 1). The shown maximum and the next request at the cell's frame disagree, and the control sits below the held value. Pass 4's N2 ruling said this must not happen ("the range input never clamps the held value"). Pass 5's option (a) narrowed the clamp to the requested frame, which is right for the reply, but the value outlives the reply. The state persists until the next admitted draw, plane draw or admitted re-show. The re-show probe above confirms an admitted re-show clears it. The lead should say which value the cell keeps. One option is that the refusal reply carries the requested frame's maximum in its own record, a copy, and `cell.slab_max_mm` and the drawn `facts` keep the held state's value, clamped at the held thickness. The other is that the page, after restoring the drawn index, takes its control maximum from somewhere other than the refused reply. Either way, a row should drive the probe's sequence and read `slab_facts` and `volume_facts` after the refusal at the held frame.

## Smells

**S1. A cell's shown maximum goes stale when another cell draws.** Probe: two cells at 20,000 on the 30-slice fixture. Cell 0 draws 6.0 at axial 14 and shows 14.0. Cell 1 draws 10.0, and the glue moves to 1,344 + 2,112 = 3,456. Cell 0's stored maximum is still 14.0. A request at 14.0 from cell 0 now meets room 20,000 - 3,456 - 672 = 15,872, ceiling floor(15,104 / 1,056) = 14, counts 15, and **refuses 62**. The pass 4 ruling defines the maximum as "a function of the cell's state after the request's outcome". Read literally, another cell's draw is not this cell's request, so this may be out of the ruling's scope. In production the state is reachable once slice 4 wires `slab_held_bytes`. The reverse direction also exists: another cell releasing its slab leaves the shown value below what admits. The lead should decide whether every slab cell's maximum is recomputed when `held` changes (slice 4's glue is the natural place) or whether the property is held only per request. The existing zero-ceiling row reads cell 0's value after cell 1's draw and passes only because the stale value and the fresh one are both the clamped 0.5.

**S2. Three of the four terms in the new frame test are unpinned.** Dropping `held.mode == mode`, the `horizontal` comparison or the `vertical` comparison from `slab_draw`'s clamp-input match leaves the 194 rows green. Only the `index` term is pinned, by the refusal-record row. The mode and horizontal probes above show the dropped terms are observable. A request differing only in mode at the same index bits refuses with the held frame's thickness, 5.0 where 0.0 is right. A named request differing only in `horizontal` names the same physical frame but does not short-circuit, so a clamped value it cannot admit is shown, 14.0 where 12.0 is right. The ruling says the clamp applies "only when the requested frame bitwise equals the held one". A row for the mode case and one for an angle case (the two-cell horizontal probe, or the same with `vertical`) would pin them.

## Nitpicks

**N1. Two doc comments still state the pass 4 ruling.** `admit_slab`'s doc (volume.rs 4051 to 4056) says `held_thickness` is "the thickness the cell holds while the request is decided ... and the refusal's maximum is never below it". At another frame it is now 0.0 and the refusal's maximum can be below the held thickness. `slab_shown_max`'s doc (4222 to 4225) says a refusal's maximum "is the maximum that state already showed", which is true only at the held frame under option (a). The inline comments beside both were updated. These two were not.

**N2. The helper's 0.0 branch tests AC14, not the maximum.** At a maximum of 0.0 the at-maximum request is thickness 0, which refuses 59 before the maximum is consulted. That half would pass for any shown value, so at 0.0 the property rests on the step-above half alone, as the re-show rows' short-circuit half already does. The helper's doc says so in substance. A count-1 request inside the bin (for example half a control step, 0.8 at the 1.6 step) would admit and would be a real at-maximum half there. This is optional.

**N3. `volume_slab`'s doc says "A thickness of exactly 0 never reaches the slab path, Q1's ruling: the cell draws F-203's plane."** This is not in this diff and the implementer flagged it. The worker refuses a slab at thickness 0 with slab-thickness (AC14 as ruled after slice 3a pass 1), and the plane draw is the page's choice. The sentence should say that the page sends `plane` at 0 and that the worker refuses `slab` at 0.

## The N3 deviation (pass 5's N3)

Accepted. The ruling's letter is "the admitted fold calls `cell_held_bytes`". The implementer instead moved the charge arithmetic into `slab_state_bytes`, which `cell_held_bytes` and the fold both call. The reason given is sound. Computing the maximum after the commit would remove `SlabAdmission.max_thickness_mm`, and the pure `admit_of` rows (ceilings, reach, round trip) pin that field directly. The duplicated arithmetic is gone, and M3 and M4 now mutate the one fold term and go red in three rows. What remains is the input tuple. The fold passes `(plane.width, plane.height, sample_count)` from the admission, while `cell_held_bytes` reads the committed `image.width`, `image.height` and `image.sample_count`. They agree because `slab_samples` and `slab_sample_count` share `included_count` (ocelli-volume `slab.rs:140`). Pass 5 named that agreement as the residual risk, and this change does not remove it. A one-line assertion in an existing draw row, `cell_held_bytes(cell) == slab_state_bytes(...)` at the admission's count, would pin it. The lead should note this. It is not a finding.

## Confirmed

- **D1 (pass 5), option (a).** `slab_draw` passes the held thickness only when mode, index, horizontal and vertical are bitwise the held request's, the short-circuit's own comparison without the thickness term, and 0.0 otherwise. The sagittal 2 then sagittal 0 row reads 0.0 in both the record and `slab_max_mm`, and the helper at sagittal 0 passes (3.2 refuses 65, and 0.0 refuses 59). The row goes red under the D1 revert and under the `index` term dropped. The helper takes mode, index, maximum, step and code.
- **S1 (pass 5).** The thin re-show row at 18,624 reads 14.0 and is the only row red under M7. Hand check: fold 672 - 672 + 1,344 = 1,344, room 16,608, C 15, S 7, 14.0. Under M7 the fold is 2,016, room 15,936, C 14, 12.0.
- **S2 (pass 5).** The 17,984 row reads 12.0 after refusing 16.0, and it is the only row red with `own_stamp` 0 in the refusal call (room 16,640, C 15, 14.0). The zero-ceiling row reaches `return held_thickness`. Its figures are right: cell 0's room after cell 1's draw is 2,200 - 384 - 96 = 1,720, and C = floor(952 / 1,056) = 0. It is the only row red with that return made 0.0.
- **Nitpicks (pass 5).** N1: the 20,000 row's comment now says the next 14.0 request is the short-circuit. N2: both inert clamp inputs pass 0.0, and their comments give the true reason. The `reshow_draw` dead read is gone. N3: see above.
- **Code.** No `as` cast is added. Every new float equality compares through `to_bits`: the frame test's three `f64` fields and the helper's 0.0 branch. The clamp is still `f64::max` over finite values. The new rows' `+ 2.0` and `3.2` steps are one control step at their fixtures' slice steps.
- **Earlier passes.** Nothing that passes 1 to 5 confirmed has regressed. One function, `slab_shown_max`, holds the steps, reach and thickness. `cell_held_bytes` is still the one held-cost entry point. The suite and the nine GPU rows are green.
