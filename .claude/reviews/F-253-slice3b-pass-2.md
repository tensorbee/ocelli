F-253 slice 3b pass 2: 1 defect, 3 smells, 3 nitpicks.

Commit 448a6965 on work/f-253-glm-s49 (`git diff HEAD^ HEAD`), and the slice as a whole (`git diff dc0f5a43^ HEAD -- . ':!.claude'`), against "Lead rulings after slice 3b review pass 1, 2026-11-30".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 186 passed, 9 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter, no tier C line printed) | exit 0, 9 passed, `the_held_frame_reads_the_held_slab_after_the_tick` among them |
| host clippy `--all-targets -- -D warnings` | exit 0 (vendor dependency warnings only) |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0, 660 passed |
| `npm run lint` | exit 0 |
| `npx tsc --build --force` | exit 0 |
| `python3 scripts/prose_check.py` | exit 0 |
| `bin/ocelli.sh wasm-volume`, then `pin_and_size_check.py --with-size` | exit 0, volume wasm 4,382,329 bytes, baseline 4,364,767, ceiling 4,583,005. The implementer's figure is confirmed |

## Mutations, each restored with `git checkout` of that file only

| Ruling | Mutation | Result |
|---|---|---|
| D1 | `reshow_slab` passes `SLAB_SAMPLE_HOST_BYTES` (second image charged) | red: `a_slab_reshow_at_the_exact_budget_readmits_the_retained_image`, and the S1 row |
| S1 | clone term `slab_stamp_bytes(4, 3, 7)` literal | red: the S1 row and the D1 row |
| S1 | clone term from the cell's retained grid dimensions | red: same two rows |
| S1 | clone term from the cell's `slab_stamp` mirror | green, and correctly so: `reshow_entries` now clears the mirror, so the mirror-derived term is 0. The literal 0 and the mirror are equivalent by S5's rule |
| D2 | `MoveToSlab` re-added to `RebindStep` and pushed by `rebind_steps(true)` | red: `the_rebind_steps_rebind_the_slab_row_and_move_no_surface` |
| D2 | `slab_reshow_steps(false)` keeps `MoveToSlab` | red: `the_slab_reshow_moves_the_surface_only_after_its_admission` |
| D2 | `slab_reshow_steps` ignores `admitted` | red: same row |
| S3 | `drainRing`'s 28..32 read removed | red: both presented vitest rows |
| S3 | the read at offset 24 instead of 28 | red: `forwards a presented event's drawn plane, D2` |
| S4 | `held_frame` answers the slab first when both are held | red (real adapter): `the_held_frame_reads_the_held_slab_after_the_tick` |
| S4 | thickness from the stamp's index plus 1, a request-shaped 5.0 | red (real adapter): same row |
| S5 | admitted path's mirror set removed | red: `an_admitted_slab_reshow_sets_the_stamp_mirror` |
| S5 | refused path's mirror clear removed | red: `a_refused_slab_reshow_clears_the_stamp_mirror` and `a_slab_reshow_readmits_and_a_refused_one_names_the_refusal` |
| S5 | `reshow_entries`' clear removed | red: `the_entries_clear_a_slab_then_plane_cells_stamp_mirror` and the admitted-path row |
| N4 | probe keys on `slab_stamp` | red: `the_probe_after_slab_then_plane_is_f_203s` |
| pass 1 M1 | `reshow_entries` names no slab | red: six rows, the pass 1 pair among them |
| pass 1 | probe drops the `cell.slab.is_some()` refusal | red: `a_slab_cell_refuses_the_probe_by_name` |

D1's row recomputed by hand. `slab_row_bytes(4)` is 256, so a row set is 3 * 256 = 768. First draw per count 12 * 24 + 768 = 1,056, budget 7 * 1,056 + 768 = 8,160, held 0, admits count 7 exactly. Re-show: held is the image 4 * 3 * 7 * 8 = 672, per count 12 * 16 + 768 = 960, request 7 * 960 + 768 = 7,488, 672 + 7,488 = 8,160, admits exactly. S1's row: budget 8,160 + 672 - 1 = 8,831, room 8,831 - 672 = 8,159 for 7,488, admitted. With a 672 clone the room is 7,487, (7,487 - 768) / 960 = 6.99, count 6, refused. Both rows are tight to one byte. One figure in D1's doc is wrong, S1 below.

No `as` cast is added. No float is compared with an operator: the S4 and N4 rows go through `to_bits`, the `None` comparisons are on `Option<f32>` with no value, and the vitest values 4 and 0 are exact.

S3's other consumers: `page.html`'s `volumeEvents` reads only `kind`, `viewport` and `residency`, `page-volume.test.ts` builds events by hand without the field and uses `toEqual` only on the probe list, and `mpr.mjs` filters on `kind`. `packages/core/browser/video.mjs`'s `presented` is the video worker's own message type, not this ring. The ring stride is 48, header 16 plus a 32-byte payload, so the read is in bounds.

## Defects

**D1. The re-show's reported maximum is computed with the image-free term, so an identical rebuilt device advertises a thicker slab than before the loss, and that thickness refuses.** `admit_slab` computes `max_thickness_mm` from the same `slab_ceiling` it admits with, and `reshow_slab` writes that maximum into `cell.slab_max_mm` and `facts.max_thickness_mm` (volume.rs around 3580). Under D1's fix that ceiling uses `SLAB_RESHOW_SAMPLE_BYTES`. But the control's maximum bounds the user's *next* request, which computes a new grid and allocates a new image, plan lines 512 and Q4: "The control shows the maximum derived from the same rule". A re-show cannot change thickness without a new image, so a ceiling at the re-show term is a ceiling for a request nobody can make. I reproduced it with a throwaway row, since removed: `slab_residency(127, 30, 1.0)`, budget 20,000, a 6.0 mm axial slab at index 14. The first draw reports 16.0 mm, floor(19,232 / 1,056) = 18, steps 8. After `reshow_entries`, held set to the image 672, and an admitted `reshow_slab`, the cell reports 18.0 mm, floor((20,000 - 672 - 768) / 960) = 19, steps 9. A fresh `volume_slab` at the shown 18.0 then returns 0, refused, with the maximum 14.0. So the control a page reads after recovery offers 18.0 on the device that offered 16.0 before the loss. The refusal carries a correct maximum, so this self-heals on the next request, and no pixel is wrong. Fix: admit with the re-show term and report the maximum with the first-draw term, `slab_max_for_plane`'s, or have `admit_slab` take the two terms separately. A row at an identical device should pin that the post-recovery maximum equals what a fresh request at that thickness admits, red with the re-show term in the maximum.

## Smells

**S1. D1's row doc states a wrong figure.** volume.rs:13882 says "With the second image charged the request is 8,160 bytes again, 672 + 8,160 is 144 bytes over". 672 + 8,160 = 8,832, which is 672 bytes over the 8,160 budget, and the excess is the image's bytes whatever the row padding, by construction. The assertion and the mutation are right. Only the derivation is wrong, and the implementer's report lists "144 over" as a figure its self-review cycle executed. A hand-computed derivation that is false is the class the checklist exists for, so fix the number.

**S2. The `held` sum D1 relies on is documented to come from the wrong source at re-show time.** D1's and S1's rows set `slab_held_bytes` to the retained image alone, which is right for a cell whose binding died. But `slab_held_cell_bytes`' doc (volume.rs:943 to 953) says "The wasm32 glue sums this term over the graph's held slab rows", and that term is stamp plus image. At re-show time the recovered graph holds no slab row for a cell not yet re-shown, so a sum over graph rows charges that cell nothing and drops its retained image entirely. A sum of `slab_held_cell_bytes` over `cell.slab` charges a dead stamp and brings D1 back. Neither matches the rows. Now that the mirror follows the graph (S5), the consistent rule is the stamp over `cell.slab_stamp` plus the image over `cell.slab`, and the doc should say so. Slice 4 owns the sum. The doc that tells slice 4 what to sum is this slice's, and it currently tells slice 4 the wrong thing.

**S3. D2's driven half does not discriminate, and the plan function's shape is circular.** The ruling asked for a row that "reads the plane drawn on the surfaced row, red with the move ahead of the admission". The red comes only from the two list pins. The driven half of `the_slab_reshow_moves_the_surface_only_after_its_admission` asserts the request, held plane and cleared slab after a refusal, which pass 1's rows already pinned, and no surface-order mutation can turn it red because the host has no surface. The implementer says so, and I agree that the host cannot reach the canvas table. But the row's comment presents the driven half as D2's evidence. Separately, `slab_reshow_steps(admitted)` returns a list that starts with `Admit` after the caller already holds the admission's answer, so a driver that iterates it would admit twice or skip the first step by convention. Slice 4 is told to consume it. Either drop `Admit` from the lists, or make the plan the full order with the driver stopping on a refusal. The lead should name slice 4's GPU row as the one that reads the plane on the surfaced row.

## Nitpicks

**N1. On S4: the row satisfies the ruling, and an ignored row is acceptable here.** `held_frame` is host-compiled and host-callable, and its signature takes only the graph and the id, so no request has a path into it. That is a stronger guarantee than a mutation could give. A floor row is not possible without another split: `RenderGraph` needs a device, and `SlabTag` has private fields and no public constructor. The row runs under `bin/ocelli.sh gate gpu`, whose `ocelli-wasm --lib -- --ignored` arm sweeps it, and it passed and went red under both mutations on this host. That arm's comment, "the volume module's three ignored GPU rows", is now nine. It is outside this diff, but it is a count in prose beside a command that prints it.

**N2. The admitted path sets the mirror today while nothing re-stages the binding.** The glue's `ReshowSlab` arm does nothing after `Some(Ok(()))`, slice 4's seam, so until slice 4 lands the mirror names a stamp the graph does not hold, and the comment "the admitted re-show re-stages the retained grid beside the admission" describes slice 4. Slice 4 should set the mirror after the show succeeds, or clear it when the show fails, so the mirror never names a binding that a failed upload did not leave.

**N3. `reshow_slab`'s doc says `held` "holds every surviving held slab's stamp plus retained image, the re-showing cell's own image included".** At re-show time the re-showing cell's stamp has not survived, which is the whole of D1. "Every re-staged stamp plus every retained image" says what the rows set.

## Confirmed

S2's doc and the canvas.rs seam comment now describe the loop that returns at `RebindStored`. S3's parser, header comment and fixtures are at 32 bytes. S5's three paths each have a row that goes red with its update removed, and the refused path's "mirror in step" comment is now true. N1 to N4 as ruled. N4's row simulates the plane path's `cell.slab = None` by hand, because the GPU plane path is wasm32-only. Pass 1's note that slice 5's `slab.mjs` covers the real sequence still stands. Nothing pass 1 confirmed has regressed.
