F-253 slice 3a pass 2: 0 defects, 2 smells, 2 nitpicks.

I reviewed `git diff HEAD^ HEAD` (df4d6d62) against pass 1 and "Lead rulings after slice 3a review pass 1, 2026-11-30" in .claude/plans/F-253-design.md. Slice 4's half of S4 was left to slice 4.

## What was run

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`: green. The lib suite has 171 passed and 8 ignored.
- Host and wasm32 clippy for volume-worker with `-D warnings`: clean. `cargo fmt --check -p ocelli-wasm -p ocelli-render`: clean.
- `bin/ocelli.sh wasm-volume`, then `python3 scripts/pin_and_size_check.py --with-size`: the volume wasm is 4,379,453 bytes against a baseline of 4,364,767 and a ceiling of 4,583,005. OK.
- `npx vitest run examples/folder-viewer`: 660 passed. `npm run lint`: clean. `python3 scripts/prose_check.py`: clean.
- No `target/` was left at the worktree root.

## Rulings, each re-mutated and restored with git checkout of that file

| Item | Mutation | Result |
|---|---|---|
| D1 | `<= 0.0` changed to `< 0.0` in `admit_slab` | red, the thickness and blend row |
| D1 | a GPU-cell thickness-0 early exit put back in `slab_draw` | red, the same row |
| D1 JS | the `thicknessMm === 0` facts branch put back in `runSlab` | red, the "drawn thickness-0 slab" vitest row |
| D2 | `facts.max_thickness_mm = max` removed | red, `the_refusal_record_carries_the_requested_frames_maximum` |
| D3 | the thickness check removed | red |
| D3 | the blend check widened to `> 30` | red |
| D4 | `held` dropped from `slab_ceiling`'s room | red, row 6, the row where held changes the answer |
| D4 | `own_stamp` dropped from `slab_ceiling`'s room | red, row 7 and the D5 row |
| D5 | the admission's clone term read through `cell.slab` again | red, `the_clone_term_survives_the_plane_request` |
| S1 | the row padding removed from `slab_row_bytes` | red, the pins and the ceiling rows |
| S1 | the mask row set removed from the ceiling | red |
| S3 | the named reach dropped from `slab_max_for_plane` | red, `the_plane_draw_reported_maximum_follows_the_still_index` |
| S5 | `context.drawn =` changed back to `Object.assign` | red, the S5 vitest row |
| Bs | the graph's `SLAB_STAMP_SAMPLE_BYTES` set to 16 or to 4 | red, the pins and the ceiling rows |
| survives | plane_draw's `is_cpu` gate forced true | green, see S1 |
| survives | the plane path's success arm also clears `cell.slab_stamp` | green, see S1 |
| survives | plane_draw passes 0 for `own_stamp` to `slab_max_for_plane` | green, see S1 |

The nitpicks are closed. `SlabCapacity`'s allow gives its reason, `SlabAdmission`'s three test-only fields and the step computation are `cfg(test)`, and the facts index's switch is named for slice 4.

## Hand values, recomputed

- S1, per texel and per row. `Rgba32Float` is 16 bytes a texel. Width 4 is 64 bytes unpadded and stages one 256-byte row. Width 340 is 5,440 bytes unpadded, which is 21.25 alignment units, so it pads to 22 * 256 = 5,632. The per-sample host term is the resident `SlabImage` run, `pre_apply_slab`'s clone and the incoming stamp entry, 3 * 8 = 24. `stage_slab` (graph.rs:5932) stages the values at `row_bytes * height * sample_count` and the mask once at `row_bytes * height`, in the same format and row pitch, so "one row set per count plus one row set" matches the upload. On the 4 by 3 plane, the row set is 3 * 256 = 768 and one count costs 12 * 24 + 768 = 1,056. Row 2's budget is 768 + 5 * 1,056 = 6,048, and count 7 costs 7 * 1,056 + 768 = 8,160. Row 6: 8,639 alone leaves 7,871, which buys 7 counts, and with 480 held it leaves 7,391, which buys 6. Six counts fold S to 2, so the maximum is 4.0. Row 7: 8,640 with own 480 leaves 7,392, exactly 7 counts, and one byte less buys 6. The D5 row: the stamp is 12 * 7 * 8 = 672 and the budget is 8,831. The first slab leaves 8,063 and buys 7. The second, with the clone charged, leaves 7,391 and buys 6, so it refuses, and the plane maximum is 4.0. All of these match the tests.
- S2. 340 * 340 * 27 = 3,121,200 samples. The host runs are 3,121,200 * 24 = 74,908,800. The value rows are 27 * 5,632 * 340 = 27 * 1,914,880 = 51,701,760, and the mask is 1,914,880. The request is therefore 128,525,440 and the stamp is 24,969,600. 5 stamps plus one request is 124,848,000 + 128,525,440 = 253,373,440, which is at most 268,435,456. 6 stamps plus one request is 149,817,600 + 128,525,440 = 278,343,040, which is above it. The comment and the pin match this arithmetic. S2 below questions the model behind it.
- D2. On the AC21 fixture, the sagittal slab at index 2 reports 3.2. A request at index 0 with reach 0 counts 3, which is one step past the reach, so it refuses `slab-incomplete` and the export's bytes 56..64 read 0.0. The row reads `volume_facts(0)`, the export, so the stub problem from pass 1 is gone.

## The substitute rows

- D2: this is the ruled shape. The admitted draw and the refusal are on different frames, and the row reads the export. It pins the behaviour.
- D3, D4: these are the ruled shapes. Each part goes red under its own mutation.
- D5: the row pins the admission half. The clone term reads the staged stamp, which survives a cleared `cell.slab`, and `slab_max_for_plane` charges a term it is given. It does not pin the plane path's half. The row sets `cell.slab = None` by hand, which is exactly the step where the plane path could also clear `slab_stamp`. Nothing pins that `plane_draw` passes the cell's own term. Both mutations survive.
- S3: the row pins `slab_max_for_plane` as a unit, both the reach fold and the index following. It does not pin that `plane_draw` reports that unit's value on a GPU cell. The `is_cpu` gate forced true survives.

## Smells

### S1. Three plane-draw-side behaviours of D5 and S3 are unpinned and no slice owns a row for them

crates/ocelli-wasm/src/volume.rs:2345 (the `is_cpu` gate), :2486 (the success arm, where `slab_stamp` must survive) and the `own_stamp` argument a few lines above :2345.

The implementer says the host cannot reach `plane_draw`'s GPU arm because it ends in `unreachable!`, and that is true. The plan does not hand these items to anyone, though. Slice 4's text names AC15's registration and capacity rows, and the S4 amendment names rows for `slab_max_tex_3d` at the bind and after recovery, plus the facts index. Slice 5's `slab.mjs` asserts the maximum only on the past-end refusal row (AC21). No row drives slab, plane, slab on a GPU cell, and no row reads the facts maximum after a GPU plane draw.

Failure scenarios:
- Slice 4 refactors the success arm and clears `slab_stamp` along with `cell.slab`. The next slab is admitted without its clone term, which is pass 1's D5 back again.
- `plane_draw` passes 0 for the clone term. The control then offers a maximum that the next slab request refuses.
- The tier gate inverts and every GPU plane reports 0.

All three stay green through slice 5.

There is a fourth gap of the same kind. The ruling says the term reads "the graph's held slab binding", but this slice reads a worker mirror, `CellSlabStamp`, that nothing yet keeps in step with the graph. Slice 4's failed upload or recovery rebind could leave the mirror describing a binding the graph dropped or replaced.

Fix: amend slice 4 by name. Add a native GPU row under `gate gpu` that does the following on a GPU cell:
1. Draws the axial slab at count 7 on the D5 fixture.
2. Draws the plane, and reads `volume_facts` bytes 56..64, which must be 4.0 with the clone charged. This would read 6.0 if the term were dropped and 0 if the gate inverted.
3. Requests the slab again at the D5 budget and expects 62.

Also add a sagittal plane-draw row on the AC21 fixture that expects 3.2 at index 2 and 0.0 at index 0. Finally, either read the clone term from the row's `held_slab` in the glue, or add a row where a failed upload and a recovery leave the mirror equal to the graph's binding.

### S2. `held` and the clone term leave out the `SlabImage` the worker keeps for every held slab, so the budget's real peak is about 1.5 times the stated one

crates/ocelli-wasm/src/volume.rs:816 (the comment) and :11730 (the pin). `slab_held_bytes` is at :1117 and `cell.slab = Some(CellSlab { image, .. })` is at :2859. The plan's term definition is at lines 370 to 381.

After an admitted draw, `CellSlab` keeps the whole `SlabImage`, which is `Vec<PlaneSample>` at 8 bytes a sample. The `absent` count in `slab_facts` reads it, and slice 4 reads it for the upload. It stays resident until the next plane request on that cell. `Br` counts it once, as part of the request, but `held` counts only the graph's stamps at `Bs`. A held slab therefore really costs 16 bytes a sample, not 8. On the requesting cell's own re-request, the old `CellSlab.image` is also alive while `slab_samples` builds the new one, and the clone term counts only the graph stamp.

With the S2 figures, five held full slabs plus a sixth request really occupy 5 * (24,969,600 + 24,969,600) + 128,525,440 = 378,221,440 bytes. That is 1.41 times the 268,435,456 budget the admission approved. Under the real accounting, two held slabs plus a request is 228,403,840, which fits, and three held is 278,343,040, which does not. So the budget holds three full slabs, not the six the comment and the pin's message state.

This follows the plan's own definition of `held`, so it needs a lead ruling, not an implementer guess.

Fix: rule one of these.
- (a) `held` charges each held slab at `Bs` plus `size_of::<PlaneSample>()`, which is what the worker and the graph both keep. The clone term adds the requesting cell's own retained image. The S2 comment and pin then state the count that results.
- (b) `CellSlab` drops the image once it is uploaded and keeps only the absent count and the dimensions. Slice 3b's re-show must then re-run the grid, which needs its own counter row.

Either way, add a host row with two held cells whose answer flips when the worker image term is dropped.

## Nitpicks

### N1. The Bs pin compares the constant with itself, and the graph's assert ties the type to the literal 8, not to the constant

crates/ocelli-wasm/src/volume.rs:11660 and crates/ocelli-render/src/graph.rs:1428-1429.

volume.rs defines its `SLAB_STAMP_SAMPLE_BYTES` as ocelli-render's, so `assert_eq!(SLAB_STAMP_SAMPLE_BYTES, ocelli_render::graph::SLAB_STAMP_SAMPLE_BYTES)` cannot fail. In graph.rs the compile-time assert checks `size_of::<SlabSampleStamp>() == 8`, not the constant, so the doc's "pins the value to the type" holds only through the shared literal. The value is still pinned in practice: the S2 derivation's `24_969_600` goes red at 16 or at 4, and I ran both.

Fix: compare the assert against the constant, `assert!(size_of::<SlabSampleStamp>() as u64 == SLAB_STAMP_SAMPLE_BYTES)`. That cast is a lossless widening a reviewer can check. Then drop the self-comparison in volume.rs.

### N2. "Both sends reached the export" is not asserted

examples/folder-viewer/src/volume-worker.test.ts:791.

`toContain` passes on the first send alone, because the template prints -0 as 0. I put a JavaScript short-circuit into `runSlab` that answers a -0 thickness with a refusal and never calls `volume_slab`. The vitest suite stayed green, 35 of 35.

Fix: assert that the call string occurs twice, for example `expect(fixture.calls.filter((c) => c === "volume_slab:...:0:0").length).toBe(2)`.
