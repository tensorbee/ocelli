F-253 slice 3b pass 8: 0 defects, 0 smells, 4 nitpicks.

Commits eec765f3 (fix round 7) and 3563ecbb (the two-cell re-show row), `git diff HEAD~2 HEAD`, checked against pass 7 and "Lead rulings after slice 3b review pass 7, 2026-12-01".

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 201 passed, 9 ignored |
| the same `-- --ignored --test-threads=1` (real adapter) | exit 0, 9 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0, volume wasm 4,382,772 bytes, baseline 4,364,767, ceiling 4,583,005 |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` | exit 0, 967 tests |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0, 661 passed |
| `python3 scripts/prose_check.py` | exit 0, 2,177 files clean |

No `target/` appeared at the worktree root. The tree is clean apart from the untracked links.

## Mutations and probes, each restored with `git checkout` of that file only

| # | Mutation or probe | Result |
|---|---|---|
| 1 | `slab_draw`'s admission `held` 0 | red, 10 rows |
| 2 | `reshow_slab`'s admission `held` 0 | red, `the_reshow_s_held_sum_prices_the_other_cell_s_slab` alone |
| 3 | `reshow_slab`'s admission `held` the requesting cell's own charge alone | red, the same row alone. The other cell's 672 bytes are the whole margin, as its doc says |
| 4 | the read's `held` the cell's own charge alone | red, the two other-cell rows |
| 5 | `record_refusal` keeps the old maximum when given none (`slab_max.or(old)`) | red, the new plane-refusal row alone |
| 6 | the maximum never recorded | red, 7 rows |
| 7 | `record_refusal` clears the maximum only on a refusal, keeping it across an admitted call | **green, see N3** |
| 8 | the JS fallback to `volume_facts`' trailing maximum restored | red, the N1 vitest row |
| 9 | `SLAB_IMAGE_SAMPLE_BYTES`' `allow(dead_code)` turned into `expect` | unfulfilled on host and wasm32, see N1 |
| P1 | a slab refusal at a resolved frame (`Some(0.0)`), then each of these, then `volume_refusal_max()` | admitted slab `None`. Slab at mode 9 (code 33) `None`. Thickness 0 (59) `None`. Blend 7 (63) `None`. Viewport 5 (29) `None`. Window function 99 (35) `None`. Admitted window `None`. Construct of an unknown series (2) `None`. Blend change `None`. Another resolved slab refusal `Some(0.0)` again |
| P2 | the hunt: the new two-cell re-show state. After cell 0's refused re-show, the property helper on cell 0 at its read, twice | the read 8.0. 10.0 refuses 62 and 8.0 admits. After that draw the read is still 8.0 (clamped, computed 6.0), and the helper passes again. Before the re-show the read is 10.0, the held thickness |

## The ruling items

- **D1.** The plan diff touches only Scope (`:448-454`), slice 3a's list (`:694`) and Boundary (`:890-893`). Each names the three slab exports and what the third returns. `VOLUME_EXPORTS` holds all three, and `volume_refusal_max` has its own comment. No other place in the plan, `scripts/` or `docs/` counts the slab exports. AC27's size row names no count.
- **S1.** `record_refusal(refusal, slab_max)` is the only writer, and every caller of the old one-argument form now passes `None` (construct, plane, window). Only `volume_slab` passes the refused maximum, which comes from `slab_draw`'s error tuple. P1 drives every transition. The new row goes red under mutation 5.
- **S2.** `slab_held_bytes` is gone from the code. The admission in `slab_draw` (`volume.rs:3102`), the admission in `reshow_slab` (`:3628`) and the read (`:1500`) take the same expression, `self.cells.iter().flatten().map(cell_held_bytes).sum()`. No row sets `held` by hand any more. The remaining in-row sums are assertions of the hand values, not inputs. Mutations 1 to 4 each go red.
- **S3.** `SlabAdmission.max_thickness_mm`, its `cfg_attr` allow, `own_held`, `own_new_stamp`, `own_committed` and `admitted_shown_max` are gone. `shown_max_mm` calls `slab_shown_max` directly. Clippy is clean on both targets with `-D warnings`. This commit adds no `allow(dead_code)`. One existing allow is now unnecessary, see N1.
- **Nitpicks of pass 7.** N1: the JS reply leaves `maxThicknessMm` out, and the vitest row pins absence with `in`. The row goes red when the fallback comes back (mutation 8). N2: the self-comparing tuple assertion is gone.
- **The new two-cell re-show row.** The hand values check out. Cell 0 draws count 11 at exactly the ceiling: (12,384 - 768) / 1,056 = 11. Cell 1's ceiling is (12,384 - 2,112 - 768) / 1,056 = 9, and count 7 fits. After the loss the held images are 1,056 + 672 = 1,728. The re-show ceiling is floor((12,384 - 1,728 - 768) / 960) = 10, below 11, so it refuses with 62. With `held` at 0 the ceiling is 12, and with the own image alone it is 11, so the re-show admits in both cases and the row goes red under mutations 2 and 3.
- **The hunt.** Admission and read now share `held`, `own_stamp` (the same mirror) and the frame-equality clamp input, so the only remaining difference is the thickness each one prices. P2 drives the newest state, and the existing helper rows stay green. No reachable disagreement was found.

## Nitpicks

**N1. `SLAB_IMAGE_SAMPLE_BYTES`' `allow(dead_code)` is unneeded, and its reason sentence contradicts it.** The reason now says "the worker's own held sum reads it through cell_held_bytes, slice 4's wiring" (`volume.rs:838-842`). Production does read it: `cell_held_bytes` → `slab_state_bytes` → `slab_image_bytes`, called from both admissions and the read. As `#[expect(dead_code)]` it goes unfulfilled on host and wasm32 (mutation 9). Remove the allow. It was already unneeded before this round, because `own_held` read `cell_held_bytes` in production, but this round rewrote the sentence.

**N2. Rows still name "the glue" as the holder of the held sum, and two mutation sentences describe the removed fold.** S2's ruling says slice 4's glue no longer has a held sum. Even so, about twenty row docs and comments still say "the glue 96 * 9 * 2 = 1,728 bytes", "the glue is the retained image alone" and similar: `volume.rs` 14383, 14387, 14528, 14605 to 14616, 14689, 14712, 14755 to 14769, 14821, 14844, 14952, 15039 to 15043, 15093, 15116, 15287, and the new row's own doc at 15166 to 15167. Separately, `a_draw_from_a_cell_that_already_holds_a_slab_shows_the_next_rule`'s doc at about 14391 says "With the read's `held` left at the pre-draw charge, the room is 18,400 - 3,072 - 864". The pre-draw charge is 1,344. The 3,072 is pre-draw plus post-draw, which is the old `own_held`-dropped fold, and that fold has no site any more. A `held` left at the real pre-draw 1,344 gives room 16,192, ceiling 14 and 12.0, so it is green, not red as the sentence says. The re-show row's "With the pre-draw charge left in the read's `held`, the sum is 672 + 96 * 7 * 2 = 2,016" (about 15052) is the same remnant. Reword "the glue" to "the held sum", and either drop the two mutation sentences or restate them as a mutation that still has a site.

**N3. No row pins the admitted request's clear of the refusal maximum.** Mutation 7 keeps the maximum across an admitted call, and every row stays green. P1 shows the code does clear it. The page reads `volume_refusal_max` only right after `volume_slab` returns 0, and that refusal rewrites the record, so no reply can show the difference. S1's ruling asks for the plane-refusal row only. One extra assertion would pin the transition: after the new row's slab refusal, an admitted slab and then `None`.

**N4. The plan's Scope still describes the withdrawn host seam (for the lead).** `.claude/plans/F-253-design.md:372-374` says "Only the wasm32 glue reads it from each row's `held_slab` width, height and count, so a host test sets it directly." S2 makes `held` the worker's own sum over the cells, which no host test sets. The pass 7 ruling narrows the slice 4 amendment by reference but leaves this sentence in the body. That is consistent with "nothing else in the plan changed", so this is a note for the lead, not for the implementer.

## Confirmed

- **Code.** No `as` cast is added. No new float comparison appears outside the rows. The new row compares `Option<f64>` with `Some(0.0)` through `PartialEq`, the same form the existing refusal-record rows use. The clamp is still `f64::max` over finite values.
- **Earlier passes.** Nothing that passes 1 to 7 confirmed has regressed. `slab_shown_max` is still the one function. `cell_held_bytes` is still the one held-cost entry point, and it is now the only source of `held`. The frame test's three term rows are each still red alone, as the implementer's mutations show. Mutations 1 and 6 also redden them. The facts record is still 64 bytes and the slab facts record 96. The suite and the nine GPU rows are green.
