F-253 redesign pass 1: 8 D defects, 5 S smells, 5 N nitpicks.

Reviewed `.claude/plans/F-253-design.md` (877 lines, status draft) in the
worktree `ocelli-wt/f253` at HEAD `d0d08ce6`, source identical to
`aa90783a` (tree `4211eae9`), whose only difference from `40cc0b87` is the
plan and the review. Read only. Cornerstone citations were read in the main
checkout's `tools/oracle/node_modules/@cornerstonejs/core`, version 5.8.2.

Verdict: not ready to approve. The geometry and the fixture arithmetic are
sound. Eight items block: the open-question rulings are appended but not
applied in the body, the export count disagrees with itself, two acceptance
rows name evidence the tree cannot produce, the host byte budget does not
count the copies the graph keeps, the slice checks miss the vitest and
`preview.rs` arms the slices touch, a user page sentence the plan calls
accurate is false for a negative slope, and two citations are wrong.

## What was verified and holds

Recomputed by hand and in Python, all correct:

- AC2. Spacing [1.6, 0.8, 10.0], identity. Named axial still axis is 2
  (`(1,0,0) x (0,-1,0)` is `(0,0,-1)`), step 10.0, thickness 5.0 gives half
  2.5, ratio 0.25, count 1. Thickness 25.0 gives ratio 1.25, count 3. Named
  coronal still axis 1, step 0.8, ratio 3.125, `3 * 0.8` is
  2.4000000000000004 <= 2.5 and 3.2 > 2.5, count 7.
- AC5. Named sagittal on dims [4, 3, 5]: still axis 0, row axis 1, column
  axis 2, `flip_along_column` true because `(0,0,1) . (0,0,-1) < 0`
  (`ortho.rs:429`), so `origin_index` [2, 0, 4] (`ortho.rs:477-489`),
  `column` [0, 1, 0], `row` [0, 0, -1], width 3, height 5, `column_mm` 0.8,
  `row_mm` 10.0. Patient row cosine `(0,1,0)` crossed with column cosine
  `(0,0,-1)` is `(-1,0,0)`. Exact step 1.6, half 2.5, one step, count 3,
  slots [3,0,4], [2,0,4], [1,0,4] by `sample_index` (`slab.rs:227-235`).
- AC8. `origin_index` [1, 2, 3], `column` (0.6 * 5) / 2 and (0.8 * 5) / 2,
  which are exactly [1.5, 2, 0] in f64, `row` [0, 0, 2], normal
  `(0.8, -0.6, 0)` exactly, step 2.0 in real arithmetic.
- AC12. Step 1.0, `max_tex_3d` 7: `S` 3, maximum 6.0, 6.0 and 7.9 count 7,
  8.0 counts 9 and refuses. Budget for count 5: `S` 2, maximum 4.0, 6.0
  refuses on bytes.
- AC13. `6 * 0.8` is 4.800000000000001, halved exactly to
  2.4000000000000004, which `3 * 0.8` equals, count 7. Typed 4.8 halves to
  2.4, below `3 * 0.8`, count 5. In general `f64::from(2S) * step` halved is
  `f64::from(S) * step` bit for bit, so the inverse always admits `2S + 1`.
- AC3 and AC4 by PS3.3 C.11.2.1.2.1: 51.1278, 223.6842, 31.9549, 102.2556,
  and 198.1203, 217.2932, 25.5639, 146.9925. Bytes 51, 224, 32, 102. The
  nearest fraction to a half is 25.5639 at 0.0639, so the plan's correction
  of the review's 0.12 is right. `sum / f32(depth)` (`slab.wgsl:41`) gives
  110 and 890 exactly.
- The exact axis branch's claim (plan 189-195) holds: `M e_a` is
  `s_a dir_a`, so `M^-1 n` is `e_a / (s_a |dir_a|)`, index step `e_a`,
  step `s_a |dir_a|`.

Citations checked and true (more than forty): `05-rendering.md:20`, `:28`,
`DEVIATIONS.md:28`, `:113-115`, `B-parity-surface.md:26`, `ortho.rs:14-19`,
`:102-114`, `:188-192`, `:236-284`, `:348-353`, `:379`, `:427-429`,
`:477-489`, `:544`, ocelli-volume `slab.rs:1-5`, `:61-113`, `:126-186`,
`:216-224`, `:247`, `:285`, ocelli-render `slab.rs:37-45`, `:43`, `:48-55`,
`:90-96`, `slab.wgsl:1-10`, `:17-42`, `:18-20`, `:55-62`, `:67`,
`graph.rs:699`, `:795-798`, `:2027-2031`, `:2157`, `:2486-2518`, `:2590`,
`:2994`, `:3008-3012`, `:4325`, `:4376`, `:4393-4396`, `:4401`,
`:4446-4452`, `:4461-4465`, `:5443-5450`, `:5482-5520`, `:5524-5532`,
`:5538`, `caps.rs:2096`, `volume.rs:98`, `:166-169`, `:333-339`, `:374`,
`:770`, `:840`, `:878`, `:2748-2771` (bytes 28 to 32 are unused),
`:2825-2856`, `:2962-2967`, `:3771`, `canvas.rs:37`, `:39-41`, `:570`,
`pin_and_size_check.py:733`, `page.html:1021-1034`, `:15385`,
`:15502-15534`, `:15963-15968`, `more.html:167`, `:359`, `:394-410`,
`use.html:223`, `:967`, `volume-worker.js:6`, `:217-274`, `mpr.mjs:114`,
`bin/ocelli.sh:70`, `:395`, `subjects.json:212`, `:260`, `:269`, `:272`,
`render-graph.md:353-363`, `:376`, `:500`, `viewport.md:304-311`, `:327`,
`:329-330`, `feature-availability.md:36`, `CURRENT_SPRINT.md:61`,
`allocation.json:5570`, `F-054-design.md:171`, `:173`, `BACKLOG.md:432`,
`:443`, `F-203-design.md:1118`, `:1527-1535`, `:1677-1682`, `:1725-1737`,
`:1769-1770`, and every cornerstone citation (`BlendModes.js:5-9`,
`planarVolumeSliceBlendMode.js:4-18`, `:31-36`, `constants/rendering.js:2`,
`CpuVolumeSliceRenderPath.js:186`, `VolumeViewport.js:340-357`,
`BaseVolumeViewport.js:349`).

Pass-1 defects D1 to D12 and smells S1 to S10 are applied in substance,
except where a finding below says otherwise. Rulings Q1 to Q5 are applied.
The tier answers are declared for A, B and C, the reduction stays in
`slab.wgsl` once, no host reducer is added, pixels stay in the worker,
wasm-bindgen stays in `ocelli-wasm`, no `unsafe` is needed, and no
unmeasured number is written as a bound. The estimate's reasoning (two
library weeks, three host, glue and page weeks, two to three days of
documents, review loops inside each week) sums to about 5.5 weeks and
supports 6w provisional.

## Defects

### D1. The open-question rulings are appended but not applied

Plan lines 206-207, 217-218, 461, 517, 524, 546-547, 646, 693, 795, 821,
835-859.

Evidence: the rulings at plan 872-877 settle OQ1 to OQ4, and the ruling
block at 870 requires the redesign to apply each one. The body still asks:
"Open question 1 asks the lead to confirm" (206-207), "Open question 2 asks
the lead to confirm" (217-218), AC21 is "contingent on Open question 2"
(517), AC28 adds the slab subject only "if Open question 3 approves it"
(524), slice 6 lands the subject "if Open question 3 approves it" (646),
the write set names `subjects.json` "if approved" (693), LLD impact names
`benchmarks.md` "only if Open question 3 approves a subject" (821), and the
Open questions section still lists four open items with "Deferral blocks".
Plan 546 says "Slices 1 and 2 touch no F-203-owned file", which is false on
this tree: `git log -- crates/ocelli-render/src/graph.rs` shows F-203 slice
D fix rounds 8 to 10, and `git log -- crates/ocelli-volume/src/ortho.rs`
shows F-203 slice A. OQ4 makes the sentence unnecessary.

Amendment: replace items 5 and 7's last sentences with "The lead ruled OQ1
on 2026-11-29: `move_surface` in `ocelli-render`." and "The lead ruled OQ2
on 2026-11-29: refuse `slab-incomplete` and fold the in-volume limit into
the maximum, oblique keeps `Background::Mask`." Drop "contingent on Open
question 2" from AC21 and "(Open question 2)" from the state table and the
parity list. AC28 reads "plus `viewer.slab_step`, one thickness step's post
to its `slabFacts` reply on the runner's own series, registered with no
threshold (ruling OQ3)". Slice 6 lands the subject and its runner
unconditionally, naming the runner file, and its checks run `bin/ocelli.sh
gate bench` unconditionally. LLD impact names `docs/lld/benchmarks.md`
unconditionally. Replace plan 546-547 with "Every slice may start in order,
slices 1 and 2 first (ruling OQ4)." Replace the Open questions section with
"None. OQ1 to OQ4 are ruled below."

### D2. The plan names two new exports and counts three

Plan lines 316-322, 591, 737.

Evidence: Scope names `volume_slab` and `volume_slab_facts` and nothing
else. Slice 3 adds "the three exports with `VOLUME_EXPORTS`" and Boundary
and tier says "the three new exports in `volume.rs`". The blend change
reaches `set_slab_blend` through a repeated `slab` message (plan 356), and
the probe refusal rides `volume_probe` (`volume.rs:3825`), so no third
export is implied anywhere. `VOLUME_EXPORTS` (`pin_and_size_check.py:733`)
and the d.ts check (`:816`) pin the list exactly, so an implementer must
guess.

Amendment: either name the third export with its signature in Scope, or
change 591 and 737 to "the two new exports, `volume_slab` and
`volume_slab_facts`".

### D3. AC15's surface evidence cannot be produced natively

Plan lines 306-309, 511, 571-575, 604-607, 769, 771.

Evidence: `graph.rs:6875-6880` states that `bind_surface` cannot run in a
native test, because a native `wgpu::Surface` needs a live window handle
and fabricating one is `unsafe`. The in-crate seam that places
`surface_bound` is the private `#[cfg(test)]` `place_surface_bound_for_fixture`
(`graph.rs:4854-4866`), which `crates/ocelli-render/tests/slab.rs` cannot
reach, and it holds no `AttachedSurface` to move. `canvas.rs` compiles only
for wasm32 (`lib.rs:42-43`), so the native volume worker GPU rows under
`gate gpu` hold no surface either. The plan's "`move_surface` GPU test in
`crates/ocelli-render/tests/`" and "volume worker GPU row under `gate gpu`"
therefore cannot observe a surface moving, and the only place one canvas is
seen to follow the active row is the browser, which AC15 does not name.

Amendment, AC15 test column: "An in-crate `#[cfg(test)]` row in `graph.rs`
beside `surface_grouping_tests`, on the registry seam: `move_surface`
clears `from`'s `surface_bound` and frame texture, sets `to`'s, marks `to`
camera dirty and leaves `uploads` unchanged, and a `from` with no attached
surface refuses by a named `GraphError` and changes nothing. The
observation of one canvas across thickness 0, above 0 and 0 is a `slab.mjs`
GPU row, `f-253-surface`, which reads the canvas bytes after each switch
and the worker's registration count." Move the slice 2 sentence "the
`move_surface` row in `crates/ocelli-render/tests/slab.rs`" to that
in-crate row, and the Tests table's GPU row for AC15 to the browser row.

### D4. AC16 and AC17 count texture allocations, and the graph has no such counter

Plan lines 458, 488-490, 512-513, 769.

Evidence: the only counter is `uploads` (`graph.rs:1709`), and `show_slab`'s
own doc says "`uploads` does not change" (`graph.rs:4391`, also
`render-graph.md:374`). Nothing counts `stage_slab` calls. AC16's "no
re-stage", AC17's "an equal request allocates no texture" with its "graph
allocation counter", and the ownership paragraph's "the duplicate control
counts texture allocations, not dirt" all assert on an observable that does
not exist, so a restaging `set_slab_blend` or a restaging equal request
would pass.

Amendment: slice 2 scope gains "`pub fn slab_stagings(&self) -> u64`,
incremented once per successful `stage_slab` and never on the equal or
same-pixels branches (`graph.rs:4460-4486`)". AC16 asserts it unchanged by
`set_slab_blend` and by `set_voi` on a slab row. AC17's graph half asserts
it unchanged by an equal `show_slab`. Slice 2's mutation list adds "restage
in `set_slab_blend` and confirm AC16 goes red". The browser half of AC17
stays on reply discard only, since the page cannot read the counter.

### D5. The host byte budget does not count the copies the graph keeps

Plan lines 326-334, 478, 741-743.

Evidence: each slab binding keeps a `SlabStamp` holding one
`SlabSampleStamp` per sample (`graph.rs:1281-1301`, `5498-5505`), stored at
`graph.rs:4501` and held until the next staging or a device loss. During a
restage, `commit_slab` also clones the held stamp (`graph.rs:4459`) while
the incoming stamp (`4453`), the `SlabImage` and `pre_apply_slab`'s clone
(`5524-5532`) are live. The plan's per-sample list counts "the stamp" once
and is checked per request against `SLAB_HOST_BYTES`. The same cell's held
stamp and its clone, and every other slab cell's held stamp, are outside
the rule, so three slab cells beside a 256 MiB residency (`volume.rs:98`)
can pass every per-request check and still reach the wasm32 allocation
abort that pass-1 D9 exists to close. The Ownership row for the host
`SlabImage` says it is dropped after `show_slab`, which is true, but no row
names the held stamp.

Amendment, the admission bullet: "The byte check is `held + request <=
SLAB_HOST_BYTES`. `held` is the host bytes every slab binding in the graph
still keeps, read from each `SlabTag`'s width, height and count times the
pinned stamp bytes per sample. `request` is the request's own peak: the
`SlabImage`, `pre_apply_slab`'s clone, the incoming stamp, the clone of the
same cell's held stamp and the value bytes, each pinned in a test from
`size_of` or the selected format." The Ownership table gains a row "Held
`SlabStamp` | `commit_slab` (`graph.rs:4501`) | the slab binding | none |
counted in `held`, dropped by the next staging or `install_recovered`".
AC12 gains a two-cell row: with cell 1 holding a slab of `n` samples, cell
2's request refuses `slab-budget` at the count where the sum first exceeds
the budget, hand-computed with the pinned bytes.

### D6. Slice checks miss the vitest and `preview.rs` arms the slices touch

Plan lines 560-566, 577-584, 594-600, 617-636, 772.

Evidence: slice 5 edits `volume-worker.js` and `page.html`.
`examples/folder-viewer/src/volume-worker.test.ts:1-30` pins the worker's
per-kind own-key allowlists, the record layouts and the refusal vocabulary
against `VolumeRefusal`, and `page-volume.test.ts` runs the page's pure MPR
halves. Both run under `npm run test`, which is `gate packages`
(`bin/ocelli.sh:608-609`). `examples/folder-viewer/tests/preview.rs`
includes `page.html` and `more.html` and holds F-203's page assertions
(`preview.rs:10542`), which run under `gate test`. Slice 5's checks name
neither, and the Tests table has no vitest row, so the Q1 ruling's exact
`slab` key list has no row that refuses an unknown key. Slices 1 to 3 add
public API with doc comments in `ocelli-volume`, `ocelli-render` and
`ocelli-wasm`, and slice 3 adds `wasm_bindgen` exports, but none runs `gate
docs`, and neither slice 1 nor 2 builds the changed shared crate for
wasm32, which `gate wasm` and `gate native` cover (`bin/ocelli.sh` gate
list).

Amendment: slice 5 checks add `npm run test` (`gate packages`) with new
rows in `volume-worker.test.ts` for the `slab` own-key list, the `slabFacts`
parse and every new `REFUSAL_NAMES` row, new rows in `page-volume.test.ts`
for the plane-or-slab selection and the drawn-index restore, and
`bin/ocelli.sh test folder-viewer` for `preview.rs`. Add AC29: "A `slab`
message with an extra or a missing own key is refused the F-230 way and
nothing is drawn", evidence `volume-worker.test.ts`. Slices 1 and 2 add
`bin/ocelli.sh gate docs` and `bin/ocelli.sh gate native`. Slice 3 adds
`bin/ocelli.sh gate docs` and the wasm32 clippy line slice 4 already runs.

### D7. A user page sentence the plan calls accurate is false for a negative slope

Plan lines 107-110, 809-810, 826-827.

Evidence: `more.html:409` says "MIP, MinIP and average reduce stored samples
and then apply the one existing VOI stage". The shader reduces modality
values, and for a negative slope MIP and MinIP swap against the stored
samples (`slab.wgsl:5-8`, `render-graph.md:356-360`). That is AC4's case,
and the plan's LLD impact keeps the page sentence ("the tier sentence at
`:409` stays accurate"). `docs/lld/volumes.md:378-379` says the same
("reduce the stored samples"), and the plan's claim that the two LLD
statements "reconcile through that last sentence" leaves the volumes text
uncorrected, since LLD impact for `volumes.md` names only the frame
constructors, the exact branch, the pre-count and the inverse.

Amendment: User-facing documentation impact reads "the tier sentence at
`:409` is corrected to 'MIP, MinIP and average reduce modality values, after
the rescale, and then apply the one VOI stage. Tiers A and B draw it. Tier C
refuses by name, because there is no CPU reducer.'" LLD impact for
`volumes.md` adds "`:378-379` corrected to reduce modality values, per
`render-graph.md:356-360`". Replace plan 107-110 with "`volumes.md:378-379`
is wrong for a negative slope and is corrected at step 9. The shader and
`render-graph.md` are right, and AC4 decides the case."

### D8. Two wrong citations, one of which would put a false gap on the More page

Plan lines 755-756, 522, 641-642.

Evidence:
- `present_cpu_plane` (`volume.rs:2973`). Line 2973 is `fn
  present_cpu_slot`. `present_cpu_plane` is
  `crates/ocelli-render/src/ortho.rs:239`.
- AC26 and slice 6 require the More and Use pages to name "the oblique probe
  gap". F-203's probe reads the oblique plane equation
  (`ortho.rs:622-624`, "the volume worker's probe reads it") and
  `more.html:359` documents the probe in every MPR mode. The gap ruling Q5
  creates is the probe on a slab cell at a thickness above 0, so the pages
  would state a gap that does not exist.

Amendment: cite `present_cpu_plane` at `crates/ocelli-render/src/ortho.rs:239`,
and `present_cpu_slot` at `volume.rs:2973` if the slot is meant. Replace
"the oblique probe gap" in AC26 and slice 6 with "the slab-cell probe
refusal against cornerstone (ruling Q5)".

## Smells

### S1. The in-volume reach is geometry, and no owner holds it

Plan lines 335-339, 442-447, 461.

Evidence: `S` is also bounded by "the index distance to the nearer end of
the still axis", and `slab-incomplete` fires when a named slab reaches past
an end. The Owners paragraph gives `ocelli-volume` the count, step, frame
and inverse, and the worker admission order, device limit and byte budget.
The reach is neither, so the worker would compute index geometry from the
frame, a second place for slab arithmetic.

Amendment: `ocelli-volume` gains `pub fn named_slab_reach(volume: &Volume,
name: PlaneName, index: u32) -> Result<u32, VolumeError>`, the largest step
count whose every slot stays inside the still axis, and the Owners
paragraph names it. AC21's fixture moves to `slab_frame.rs` with a hand
value (dims [4, 3, 5], named sagittal index 2 gives reach 1, index 0 gives
0).

### S2. The maximum is undefined when the budget admits no sample

Plan lines 335-339, 508.

Evidence: `S` is `(C - 1) / 2` in integers. `C` is 0 when the plane's
`width * height * B` already exceeds the budget, and `0 - 1` in `u32`
panics or wraps. No AC row covers it.

Amendment: "When `C` is 0 every thickness refuses `slab-budget` and
`maxThicknessMm` is 0." AC12 gains that row with a hand-chosen budget below
`4 * 3 * B`.

### S3. The page has no maximum to show until a slab draws

Plan lines 389-391, 398-401, 508, 517.

Evidence: the page sets the input's `max` from `slabFacts.maxThicknessMm`.
A cell at thickness 0 sends `plane`, whose `facts` reply is unchanged, so no
maximum exists before the first slab. A refusal carries "the cell's drawn
slab record", which a plane cell does not have, yet AC12 and AC21 say the
maximum is reported on refusal. The maximum also moves with the still index
for a named plane, so a stale `max` is shown after each plane request.

Amendment: "A slab refusal that reached the frame carries
`maxThicknessMm` for the requested frame beside the drawn record. A plane
cell shows no maximum until its first slab reply." `slab.mjs` asserts the
refusal's maximum on the past-end row.

### S4. Slices 2 and 3 are each several bounded runs

Plan lines 568-600.

Evidence: slice 2 bundles the `CAMERA_WGSL` extraction, which changes the
shader every stack and plane draw uses (`graph.rs:795-798`), the slab
layout, `set_view`, `set_slab_blend`, `SlabTag` and `held_slab`,
`move_surface`, a doc fix and two GPU readback rows. Slice 3 bundles nine
items, among them recovery steps that took F-203 several review passes.
The coordinator's rule is short extracts per implementer run.

Amendment: split slice 2 into 2a, the camera snippet, binding 4, `set_view`
and the AC3 and AC4 readbacks, and 2b, `set_slab_blend`, `held_slab`,
`move_surface` and D4's counter. Split slice 3 into 3a, admission, codes,
facts and exports, and 3b, recovery, probe and the presented payload. The
estimate does not change.

### S5. The LLD correction targets a sentence that is right and misses one that is wrong

Plan lines 811-814.

Evidence: `render-graph.md:374-375` reads "`uploads` does not increase.
Equal slab bytes and the same blend do not allocate again", which is true
and says nothing about dirt. The stale "do not mark dirt" text is only the
`show_slab` doc comment (`graph.rs:4393-4394`), which slice 2 fixes.
Meanwhile `render-graph.md:365-367` says "The colour attachment uses
`LoadOp::Load`. An absent pixel discards before a value load, so the
previous colour stays", which `frame_load_op` contradicts for a bound
surface (`graph.rs:5443-5450`), and only `viewport.md` is listed for that.

Amendment: LLD impact for `render-graph.md` reads "`:374-375` gains 'and
marks data dirty'. `:365-367` is qualified to an unbound target, and a
bound surface clears to black (`graph.rs:5443-5450`)."

## Nitpicks

- N1. Plan 266: "signed to agree with `row x column`" sits beside the
  `SlabPlane` fields `column` and `row`, whose cross product
  `[0,0,-1] x [0,1,0]` is `[1,0,0]`, the opposite of AC5. Write "the
  patient row cosine crossed with the column cosine, `NamedPlane::row x
  NamedPlane::column`". AC5 would catch the slip, so this is wording only.
- N2. Plan 73-91 presents `volumes.md:358-381` as transcribed but omits
  `:360` and `:369-372`. Mark the elisions.
- N3. AC26's "the inventory check" names nothing in the tree. Name
  `preview.rs`'s `more_and_use_are_static_pages` (`:764`) or drop it.
- N4. `BACKLOG.md:443` still reads 4w. Say that `/complete-feature`
  reconciles it to the plan's 6w.
- N5. Plan 729 says the control "already commits on change", but the page
  bullet (394-406) names no event. State that the thickness input commits on
  `change`, not `input`.
