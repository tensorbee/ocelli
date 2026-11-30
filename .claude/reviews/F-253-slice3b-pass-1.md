F-253 slice 3b pass 1: 2 defects, 5 smells, 4 nitpicks.

Commit dc0f5a43 on work/f-253-glm-s49, `git diff HEAD^ HEAD`, crates/ocelli-wasm/src/volume.rs and canvas.rs.

## Checks run on the tree under review

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 179 passed, 8 ignored |
| `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings` | exit 0 |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0, ALL GREEN |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0, 660 passed |
| `python3 scripts/prose_check.py` | exit 0 |
| `bin/ocelli.sh wasm-volume`, then `python3 scripts/pin_and_size_check.py --with-size` | exit 0, volume wasm 4,382,285 bytes, baseline 4,364,767, ceiling 4,583,005. The implementer's figure is confirmed: growth 17,518, headroom 200,720 |
| `cargo test -p ocelli-render --test slab held_slab_clears -- --ignored` (real adapter) | 3 passed |

## Mutations, each restored with `git checkout` of that file only

| Mutation | Result |
|---|---|
| M1, the slice's: `reshow_entries` writes `slab: None` | red: `a_slab_cells_recovery_entry_names_the_slab_request` and `a_slab_reshow_readmits_and_a_refused_one_names_the_refusal` |
| M2, the slice's: `report_drawn` writes the cell's requested `thickness_mm` instead of the record's | red: `the_presented_thickness_is_the_held_slabs_after_the_tick` |
| graph.rs `rebind` keeps `held_slab` | red: `held_slab_clears_when_a_rebind_recreates_the_slot` |
| graph.rs `install_recovered` keeps `held_slab` | red: `held_slab_clears_when_a_recovery_installs` |
| `probe` drops the `cell.slab.is_some()` refusal | red: slice 3a's `a_slab_cell_refuses_the_probe_by_name` (AC20's first half is that row) |
| `reshow_slab` passes the cell's own stamp as the clone term instead of 0 | **green**, see S1 |

No `as` cast is added. No float is compared with an operator in new code. Test comparisons go through `to_bits` or `assert_eq!` on exactly representable hand values (8.0, 6.0, 5.0, 0.0, 1.0).

## Defects

**D1. The slab re-show charges an image it never allocates, so an identical rebuilt device can refuse the slab it drew before the loss.** `reshow_slab` (volume.rs:3430) re-admits through `admit_slab` with the full per-sample request cost (`SLAB_SAMPLE_HOST_BYTES` plus padded rows, which includes a new `SlabImage`). But under pass 2's S2 ruling the re-show computes no grid and re-shows the retained image. Pass 3's S1 ruling defines `held` as covering every cell's held slab, the requesting cell included, and that includes the retained image. So the re-show counts the cell's image twice, once in `held` and once in the request. I reproduced it with a throwaway row, since removed. Fixture `slab_residency(120, 9, 1.0)` with the budget set to exactly one 4 by 3 by 7 slab. `volume_slab` admits. Then `slab_held_bytes` is set to `slab_image_bytes(4, 3, 7)`, the retained image alone because the stamp died with the device. `reshow_slab` then returns `Err(SlabBudget)` with identical ceilings, and with `held` 0 it returns `Ok`. AC18 names that outcome, "a slab cell returning as its centre plane", as the wrong behaviour. Fix: the re-show's byte rule charges only what the re-show allocates, the stamp and the staging and not a second image. The doc should say what `held` holds at re-show time, and a row at the exact budget should go red with the image charged.

**D2. The pinned re-attach order moves the surface to the slab row before the slab re-show is admitted, and no step moves it back.** `rebind_steps(true)` (volume.rs:1156) puts `MoveToSlab` in the re-attach phase. `recovery_steps` runs every `Reattach` before any `ReshowSlab`, which is pinned by `the_recovery_steps_order_the_slab_reshow_with_the_planes`. When `reshow_slab` then refuses, the driver's fallback `reshow_plane_step` draws the plane on the plane row, but the cell's one surface is already on the slab row. The plane tick has nothing to present, so AC18's "draws the plane with that refusal named" cannot happen under this order. The plan's ownership paragraph requires "A refusal after the surface move and before a successful upload moves the surface back". Slice 4 is told to consume "exactly these steps", so it would inherit this. Fix: move the surface after a successful admission inside the slab re-show, or add a named move-back step on refusal. Either way, a host row should pin that the fallback runs with the surface on the plane row.

## Smells

**S1. The re-show's clone term of 0 is unpinned.** Replacing it with the cell's own `slab_stamp` bytes leaves all 179 rows green, because every re-show row runs under the production `SLAB_HOST_BYTES`. The comment's reasoning, that the binding died with the device, is plausible. But no row would notice the term returning, and the mirror it would read (S5) is not cleared on that path. A row at a tight budget should go red with the stamp charged.

**S2. `rebind_steps`' doc claims "The wasm32 driver in `canvas.rs` runs exactly these steps in this order", which is now false for `held_slab = true`.** The consumer (canvas.rs:413) `return`s at `RebindStored`, so the two appended steps are unreachable by the loop's shape, not just by the `false` argument. Slice 4 has to restructure the loop and not just flip the flag. The doc and the seam comment should say so. On bounds: the canvas table and the recovery driver's slab steps are slice 4's (plan "Slice 4"). The canvas.rs edit here is the forced compile consequence of the extended enum, since the match must name every step, plus the signature change. It wires no behaviour, so it is in bounds in effect and only matters through this doc claim.

**S3. The presented payload's thickness has no JS reader, and no slice owns one.** `drainRing` (examples/folder-viewer/src/volume-worker.js around 519 to 560) reads 8..28 and its header says those are "the fields `push_presented` writes", which is no longer the whole payload. The vitest fixtures build 32-byte payloads with 28..32 zero and stay green, and AC22's `slab.mjs` will need the value. The plan says the payload carries it (scope, around line 410) but assigns its parse to no slice. Slice 3a's facts precedent (redesign review 2 D1) put every consumer in the same slice. The lead should rule either that the parse, its doc and a vitest row land now, or that slice 5 owns them by name.

**S4. The actual "read from `held_slab` after the tick" code is untested.** `held_frame` (volume.rs:5304) is wasm32 glue. The slice's M2 mutates `report_drawn`'s input, so the payload row proves only that `push_presented` writes the record it is given. `held_frame`'s `held_plane`-first precedence, and which row id slice 4 passes it, are pinned by nothing. Slice 4's GPU rows or AC22 should name this explicitly.

**S5. The worker's `slab_stamp` mirror is cleared on one recovery path out of three.** `install_recovered` drops every graph slab binding. `reshow_slab`'s refusal clears the mirror, but its admitted path does not, and neither does a plane cell that still mirrors a stamp after a slab then plane sequence (ruling D5), since `reshow_entries` leaves it standing. That plane cell's next slab request then charges a clone the graph no longer holds. The field doc defers this to "slice 4's recovery rebind". Recovery is this slice's, though, and the same comment in `reshow_slab` claims the mirror is "in step with the graph's held_slab". The rule should live in one place, `reshow_entries`, with a row.

## Nitpicks

**N1. The `slab_series` doc is wrong. `slab_pixels` is right.** `stage_slab_series` (volume.rs:12031) documents the stored value as `100k + 10j + i`. `slab_pixels` documents and computes `k + 10j + i`, and its `u8::try_from` would overflow at `k >= 3` under 100k. The doc was copied from `stage_ac1`'s, whose `ac1_pixels` really is `100 * k`. This predates slice 3b. The AC20 row correctly cites `k + 10j + i`. A one-word fix.

**N2.** The payload row's plane half uses `DrawnFrame::Slot`, the tier C present, while its comment says "the tick drew the plane row". A `DrawnFrame::Gpu` with `slab_thickness: None` on the slab-holding cell would match the comment.

**N3.** The payload thickness is `SlabTag::thickness_mm`, the staged span `(count - 1) * step`, not the requested thickness. For example, 5.0 mm requested at a 1.0 mm step reads 4.0. That is consistent with "never from the request", but `push_presented`'s doc should say it is the span, so slice 5 does not compare it with the control's value.

**N4.** AC20's thickness-0 row probes a cell that never held a slab. The path the AC means, slab, then a plane at 0, then the probe, relies on the plane path clearing `cell.slab`. That happens in the wasm32 glue and no host row reaches it. Slice 5's `slab.mjs` row should cover that sequence.
