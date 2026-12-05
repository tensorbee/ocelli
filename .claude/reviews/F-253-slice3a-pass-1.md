F-253 slice 3a pass 1: 5 defects, 5 smells, 3 nitpicks.

Reviewed `git diff HEAD^ HEAD` (c77b95f7) against .claude/plans/F-253-design.md: the normative source, decisions 1 to 7, the ocelli-wasm and volume-worker.js scope, AC11 to AC14, AC16's worker half, AC21's refusal, AC23, AC29, slice 3a and every lead ruling.

## What was run

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`: green, lib 167 passed and 8 ignored, the nine new slab rows among them.
- Host and wasm32 clippy for the volume-worker feature with `-D warnings`: clean. `cargo fmt --check -p ocelli-wasm`: clean.
- `bin/ocelli.sh wasm-volume` then `python3 scripts/pin_and_size_check.py --with-size`: volume wasm 4,379,738 bytes, baseline 4,364,767, ceiling 4,583,005, so +14,971 and under the ceiling as claimed. No baseline file is in the diff, so nothing was re-baselined.
- `npx vitest run examples/folder-viewer`: 658 passed. `npm run lint` and `npx tsc --build --force`: clean. `python3 scripts/prose_check.py`: clean. `python3 -B -m unittest discover -s scripts/tests`: 851 ran, OK.
- `node examples/folder-viewer/tests/browser/mpr.mjs` after `npm run build --workspace @ocelli/core`, under with-timeout.sh 1500: exit 0, every row asserted, the armed viewer it started gone afterwards.

## Hand values, recomputed

- AC12 at step 1.0 on a 4 by 3 plane: `max_tex_3d` 7 gives C 7, S 3 and a maximum of 6.0. Thickness 6.0 includes t up to 3 and 7.9 includes t up to 3.95, so both count 7. Thickness 8.0 counts 9 and refuses `slab-extent`. A budget of 4 * 3 * 5 * 40 = 2,400 gives C 5 and a maximum of 4.0, and thickness 6.0 (84 * Br = 3,360) refuses. A budget below 480 gives C 0. Two cells: held 12 * 5 * 8 = 480, budget 480 + 3,360 = 3,840, count 7 is exactly at the budget, count 9 is 4,320 and refuses. All of these match the tests.
- AC13: `f64` 6 * 0.8 and 2 * (3 * 0.8) are both 4.800000000000001. 3 * 0.8 is 2.4000000000000004, which is above 4.8 / 2 = 2.4, so a typed 4.8 counts 5. Matches.
- AC21: the sagittal normal is the row direction, so the step is the column spacing, which is the second PixelSpacing value, 1.6 (PS3.3 C.7.6.2.1.1 and Table C.7-10). The reach at index 2 of a 4-column axis is min(2, 1) = 1. Thickness 5.0 counts 3. Thickness 6.4 includes t = 2 exactly, because doubling is exact in `f64`, so it counts 5, which is two steps and past the reach. The maximum is 2 * 1 * 1.6 = 3.2. Matches.
- The slab facts layout row: 3 slices at 10.0 mm, index 1 and thickness 20.0 give count 3. The reach is 1, so the maximum folds to 20.0. The letters RLAP follow from row (1,0,0) and column (0,1,0), PS3.3 C.7.6.1.1.1. Matches.
- The budget comment: 340 * 340 * 27 = 3,121,200 samples, 124,848,000 request bytes, 24,969,600 stamp bytes. 5 stamps plus 1 request is 249,696,000, and 6 stamps plus 1 request is 274,665,600, against 268,435,456. The arithmetic holds, but the sentence built on it does not (S2).

## Mutations

Each was applied to the one file and then undone with `git checkout --` on that file.

- The grid computed before the admission: red in `the_slab_byte_rule_refuses_before_the_grid_is_computed` and `the_named_slab_reach_refuses_the_past_end_request`.
- `held` dropped from `slab_ceiling`: red in `the_slab_ceilings_are_hand_computed_before_any_grid`.
- `sample_count > max_tex_3d` dropped from the extent check: red.
- The `SlabProbe` check removed: red.
- The facts length check widened to accept 56 bytes: the AC29 vitest row goes red.
- The refusal's maximum read from offset 48 instead of 56: the vitest refusal row goes red.
- Survived: `held` dropped from the admission's own byte check (D4), `own_stamp` dropped everywhere (D4), the thickness check removed (D3), the blend check widened to admit blend 4 (D3), the refusal's `cell.slab_max_mm = max` removed (D2), the plane draw's maximum forced to 0 on a GPU cell (S3), and the held record's `Object.assign` removed from the JS refusal (S5).

## Defects

### D1. A thickness-0 `slab` message draws the plane, which AC14 and the admission order refuse

crates/ocelli-wasm/src/volume.rs:2662, examples/folder-viewer/src/volume-worker.js:1061 and the header at :96, the tests at volume.rs:11897 (its last block) and volume-worker.test.ts:748.

AC14 is explicit: "non-finite, negative or 0 thickness on `slab` refuses `slab-thickness`". The admission order in the ocelli-wasm scope is "the thickness is finite and above 0". Ruling Q1's "Thickness 0 never reaches the slab path" is a page-side selection rule, and the plan says so where it is used: "The page sends `plane` at thickness 0 and `slab` above 0, a selection rule with no arithmetic" (plan line 468). AC10's own observation is that `slab.mjs` "asserts no `slab` message at 0", which only makes sense if a `slab` message at 0 is not a quiet plane draw. So the self-review's Q1 fix inverts the ruling's intent.

Failure scenario: a page bug sends `slab` at 0. The worker draws a plane, answers `facts` and not a refusal, and slice 5's AC10 mutation ("send `slab` at thickness 0 and confirm AC10 goes red") loses its teeth. `-0.0 == 0.0`, so a negative zero also draws instead of refusing. The `admit_slab` doc (volume.rs around 3480) then describes its own `<= 0.0` arm as a guard no caller can reach.

Fix:
- Remove the `thickness_mm == 0.0` branch in `slab_draw` and the `request.thicknessMm === 0` branch in `runSlab`.
- Rewrite the header paragraph so 0 refuses `slab-thickness`.
- Replace the tier C row's last block and the vitest thickness-0 row with rows that expect code 59, `slab-thickness`.
- Note that the tier C check runs first in the admission order, so a tier C cell at thickness 0 answers 41. Either keep that and say so, or check the thickness before the tier and pin whichever order is chosen. The plan's order puts the tier first.

### D2. The refusal's "requested frame's maximum" never reaches the record the worker reads

crates/ocelli-wasm/src/volume.rs:2759, examples/folder-viewer/src/volume-worker.js:1041, the test at volume.rs:11850.

On a refusal whose frame resolved, `slab_draw` writes the maximum only into `cell.slab_max_mm`. `volume_facts` encodes `cell.facts` (volume.rs:2976), whose `max_thickness_mm` is still the value from the last draw. `runSlab` reads the maximum from `volume_facts` at offset 56, and its comment says "which the admission updated for the requested frame", which is false.

Failure scenario: a cell drew its plane while no other cell held a slab. Another cell then draws a large slab, so `held` rises. The first cell's first slab request refuses `slab-budget` and carries the stale maximum from the plane draw, which the page then offers and which refuses again. The same happens for a first slab request at a still index other than the drawn plane's. The plan says "A slab refusal that reached the frame carries `maxThicknessMm` for the requested frame".

Why the tests miss it:
- The Rust AC21 row reads the test-only `cell_slab_max_mm`, not the export.
- That row's earlier admitted draw is on the same frame, so the value is already 3.2 and the mutation that removes the assignment survives.
- The vitest row stubs `volume_facts` to return 3.2, so it asserts the stub.

Fix: on a refusal that carries a maximum, also set `cell.facts.max_thickness_mm` (or have `volume_facts` encode `slab_max_mm`). Add a host row that reads `volume_facts(0)` at 56..64 after a refusal on a frame other than the drawn one. For example, draw the sagittal plane at index 0, whose maximum is 0, then send a slab at index 2 at thickness 6.4 and expect 3.2 through the export. That row must go red with the assignment removed.

### D3. AC14's worker rows are missing: no thickness and no blend refusal is tested

crates/ocelli-wasm/src/volume.rs:3493, `admit_slab` (the first two checks).

Slice 3a owns the host tests for AC14. No row sends a non-finite, negative or 0 thickness, or blend 4, to a GPU-shaped cell. Removing the thickness check and widening the blend check to `> 30` both leave the suite green. The tier C row's blend 4 case answers 41 before the blend check runs, so it does not cover this.

Failure scenario: the blend guard is lost in a refactor. Blend 4 is admitted, the grid allocates, and slice 4 hands an out-of-range override to `show_slab`, which refuses only after the host buffer exists.

Fix: add a row on the GPU-shaped slab cell that sends NaN, +Infinity, -1.0, 0.0 and -0.0 and expects 59 with `slab_sample_calls` unchanged, then blend 4 and expects 63 with the counter unchanged. Each part must go red under its own mutation. The failed-upload half of AC14 needs the graph and stays with slice 4.

### D4. The admission's own `held + request <= SLAB_HOST_BYTES` check and the clone term are unpinned

crates/ocelli-wasm/src/volume.rs:3581 and the `own_stamp` terms in `slab_ceiling` (3402) and `admit_slab`, the test at 11565 (row 4).

The byte rule exists twice, in `slab_ceiling` and in `admit_slab`'s `over` check. The two-cell row pins only the ceiling. Sample counts are always odd, so count 9 (4,320) is above the 3,840 budget with or without `held`, and dropping `held` from the `over` check survives. The plan's own slice 3a mutation ("drop `held` from the byte rule and confirm the two-cell row goes red") passes only for the ceiling's copy. No row passes a non-zero `own_stamp`, so dropping ruling D5's clone term from both sites also survives.

Failure scenario: a refactor drops `held` from the admission check. Every request whose own bytes fit the budget admits while other cells hold slabs, and the worker's peak exceeds the budget. That is the trap Q4 exists to prevent, and nothing goes red.

Fix: add rows that call `admit_of` with a budget of `held + 84 * Br - 1` and expect count 7 to refuse `slab-budget`, which goes red when `held` is dropped from the `over` check. Add an `own_stamp` row: `own_stamp` 12 * 5 * Bs with a budget of `84 * Br + own_stamp` admits count 7, and budget minus 1 refuses. Better still, derive the admission's byte verdict from the one ceiling function so the rule exists once.

### D5. The clone term reads worker state that a plane request clears while the graph keeps the binding

crates/ocelli-wasm/src/volume.rs:2721 and :2414.

`own_stamp` is computed from `cell.slab`, and every plane request sets `cell.slab = None`. The graph's slab binding is not cleared by `move_surface`. `held_slab` is cleared only at graph.rs:2405, 2857, 2967 and 5236, so the binding survives a move back to the plane row. `commit_slab` clones `slot.slab.stamp` whenever a binding exists (graph.rs:4704-4709).

Failure scenario: slab, then plane, then slab again on one cell. The worker charges 0 for the clone, but `commit_slab` clones a full stamp. The real peak is `held + request + one stamp`, above the budget the admission approved. The same undercount inflates the maximum that `slab_max_for_plane` (3601) reports after the plane draw, because it passes 0.

Fix: take the clone term from what the graph will clone. Keep the cell's last staged slab dimensions until the binding is dropped, the same lifetime as the graph's `slot.slab`, instead of clearing them with `cell.slab`. Alternatively, make the clone term an input the wasm32 glue supplies from the row's `held_slab`, exactly as `held` is. Use the same term in `slab_max_for_plane`, and pin it with a host row for the slab, plane, slab sequence.

## Smells

### S1. Br's texel term is not the selected format's upload cost, and the doc claims it can never undercut

crates/ocelli-wasm/src/volume.rs:775 and :786, the pin at 11530.

`stage_slab` (graph.rs:5934 onward) sizes the value buffer as `aligned_row_bytes(width * texel) * height * count` (graph.rs:6197, `slab_value_bytes` at 6125). Rows are padded to `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`, 256 bytes. At AC12's width 4, Rgba32Float takes 256 bytes a row, 64 per sample against the 16 counted, and R32Float takes 64 per sample against 4. The mask buffer is not counted at all. The comment "a format an adapter selects can never undercut the budget" is therefore false for every plane narrower than 16 texels of the selected format.

The pin asserts `3 * Bs + 16` with a literal 16 rather than the selected format. Bs is pinned against `size_of::<PlaneSample>()` as a stand-in for `SlabSampleStamp`, a private type in ocelli-render (graph.rs:1417). A change to that enum leaves the pin green.

Fix: state the request bytes in the units the upload uses, the padded row times height times count plus the other per-sample terms, or bound the padding explicitly. Correct the comment. Pin the texel from the format (`Rgba32Float`'s block copy size) and the stamp entry from an ocelli-render size the graph exposes.

### S2. SLAB_HOST_BYTES's comment says five slabs fit "and no more", but its own arithmetic shows six

crates/ocelli-wasm/src/volume.rs:799, repeated in the pin at 11530.

Five held stamps plus one request is 249,696,000, which fits, so the sixth slab is admitted. 274,665,600 is six held stamps plus a seventh slab's request. The pin is the literal compared with itself, so the claim the comment makes is not asserted.

Fix: correct the count to six. Assert the claim itself, `5 * stamp + request <= SLAB_HOST_BYTES < 6 * stamp + request` from the 340 * 340 * 27 figures that `VOLUME_RESIDENCY_BYTES` measured, so the number is pinned by its reason.

### S3. Ruling S3's maximum after a GPU plane draw is unpinned

crates/ocelli-wasm/src/volume.rs:2277.

Forcing `max_thickness_mm` to 0 on every GPU cell leaves the suite green. The only facts row is tier C, where 0 is the right answer.

Fix: add a host row on a GPU-shaped cell that draws a named plane and reads `volume_facts` 56..64 against a hand value. For example, sagittal index 2 on the AC21 fixture with `max_tex_3d` 7 gives 3.2. Add a second row at index 0 expecting 0, so "it follows the still index" is pinned.

### S4. The `slab_max_tex_3d` placeholder of 256 is HLD-cited but reaches every facts reply in this slice's module

crates/ocelli-wasm/src/volume.rs:1162.

The number itself is not invented. HLD section 7 (docs/hld/05-rendering.md:20, transcribed in the plan) gives tier B "a conservative 3D-texture floor of 256" and tier A "3D textures to 2048". As a lower bound it cannot overpromise on any adapter the tiers admit. The plan, however, does not sanction a fixed value: its ceiling rule is "each at most the adapter's `max_tex_3d`" and ruling Q4 says "from the adapter's `max_texture_dimension_3d`".

Can a reply report a maximum from the placeholder before slice 4 lands? Yes. Every GPU plane draw and every recovery re-show in the built module now computes `maxThicknessMm` against 256 with `held` 0, and the facts reply carries it. Any plane wider or taller than 256 reports 0 on tier A, and that includes every plane of the 340 by 340 corpus series and any 512 CT. The page does not show the field until slice 5, so nobody sees it yet. Slice 4's text in the plan never names setting the field, and a recovery onto a device with different caps would also need to reset it.

Fix: put "set `slab_max_tex_3d` from the resolved caps at the bind and again after `install_recovered`" into the slice 4 brief by name, with a row that fails while the field is still 256 on a 2048 adapter. Until then, keep the placeholder documented as unreachable by the page.

### S5. The JS refusal merges the held record over the requested maximum, untested, and one assertion is vacuous

examples/folder-viewer/src/volume-worker.js:1050, examples/folder-viewer/src/volume-worker.test.ts:731 and :745.

`Object.assign(context, parseSlabFactsRecord(held))` overwrites the `maxThicknessMm` just read for the requested frame with the held record's field at 56. The flat reply therefore cannot tell the requested maximum from the drawn record's. The two agree today only because `slab_facts` reports `cell.slab_max_mm`, the value the refusal just overwrote, so the held record's own maximum stops describing the drawn slab.

No vitest row has a held slab on a refusal, and removing the `Object.assign` survives. The `not.toContain("volume_slab_facts:2")` at :745 is vacuous, because the override at :731 never pushes to `calls`. The worker does call `volume_slab_facts` on that path.

Fix: carry the drawn record under its own key (for example `drawn: {...}`) so the requested maximum is never overwritten. Add a row with a held slab whose maximum differs from the requested one. Drop or correct the vacuous assertion.

## Nitpicks

### N1. `SlabCapacity` is allowlisted without a `reason` and is not gated the way `SurfaceCreate` is

crates/ocelli-wasm/src/volume.rs:299.

Slice 4 owns its construction: the plan's slice 4 covers "the slab row id in `ViewportRow`" and AC15's "Registration and the capacity refusal on a volume worker GPU row", and the scope's "A graph with no free slot refuses `slab-capacity`" is the canvas table's registration. So the deferral is right. Fix: write `#[allow(dead_code, reason = "constructed by slice 4's canvas table registration, AC15")]` so the allow cannot outlive its cause unnoticed, or use `expect(dead_code)`.

### N2. Slice 3b's probe refusal landed here, and the slab facts' index reads the request

crates/ocelli-wasm/src/volume.rs:2845.

`SlabProbe` and its row are slice 3b's in the plan. Landing early is harmless and the row goes red under mutation, but the 3b handoff should not count it twice. The slab facts' `index` reads `CellSlab.index`, the request's value, while lead ruling N3 (slice 2b) says slice 3a reads the drawn index from the graph's held `PlaneStamp`. That cannot be done without the glue, so name it as slice 4's switch.

### N3. Test-only fields ship in a production struct

crates/ocelli-wasm/src/volume.rs:3384.

`SlabAdmission` carries `sample_count`, `step_mm` and `ceiling` under `cfg_attr(not(test), allow(dead_code))` only so the tests can read them. Fix: have the tests read the count and step from the `SlabImage` the admitted draw holds, and the ceiling from `slab_ceiling` directly, so the production struct holds only what production reads.

## Confirmed as asked

- Admission is a pure function, `admit_slab`, with `held` as an input. `held` and the budget are seams a host test sets. Every ceiling (extent, count, reach and bytes) refuses before `slab_samples`, which is proved by the counter rows going red when the grid is moved before the admission.
- The facts record change lands with every consumer: the Rust encoder and its length pin of 64, `parseFactsRecord` at 64 with `maxThicknessMm` at 56, the header contract, the vitest fixture and the page-volume comment. The F-203 facts tests moved with it, and mpr.mjs is green.
- The codes 59 to 66 and their names match in `VolumeRefusal` and `REFUSAL_NAMES`, and code 28 is the level lump alone. The slabFacts record is 96 bytes. The slab kind's own keys are exactly the plan's eleven. Both exports are in `VOLUME_EXPORTS`.
- The volume module is 4,379,738 bytes as stated, with nothing re-baselined.
