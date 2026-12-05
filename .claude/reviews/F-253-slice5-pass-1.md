F-253 slice 5 pass 1: 3 defects, 8 smells, 3 nitpicks.

Reviewed: commit f08aeb6e, slice 5 of F-253, on work/f-253-s5-glm-s49 at HEAD 12dd42d1 (merged with the reviewed cursor-on-slab fixes). Against the extract `.claude/scratch/F-253-slice5-extract.md`, the brief `t-253ag.body` with its nine obligations, and the implementer's report in `t-253ag/log.txt`.

## Checks run on HEAD 12dd42d1

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume` | all exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Volume 4,408,481 bytes against a baseline of 4,364,767 and a ceiling of 4,583,005 |
| `npm run test` | exit 0, 2049 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0, 196 passed |
| `slab.mjs`, three runs | exit 0 on all three |
| `mpr.mjs`, `cursor.mjs`, `view-tools.mjs` | exit 0 on each |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0 |

## The pixel checks, driven by a reviewer probe

The probe is at `.claude/scratch/glm/rev-253-s5-p1/probe.mjs`. It uses slab.mjs's own fixture and helpers. It polls the three fitted axial points until they reach the hand byte or 6 s pass. All values use PS3.3 C.11.2.1.2.1 LINEAR. Every pixel row passed:

- **GPU, window 150/400:**
  - index 6: composite 51, MIP 224
  - after a scroll to index 5, where slices 4, 5 and 6 hold 0, 0 and 30: MIP 51, MinIP 32, average 10 giving 38
  - index 7, slices holding 30, 300 and 0: average 110 giving 102
  - index 8, slices holding 300, 0 and 0: average 100 giving 96
- **GPU, after a window change to 100/200 on the slab cell:**
  - index 6: average 141 (140.95), MIP 255, composite 38 (38.44)
  - after a scroll to index 7: composite 255
  - So the slab is not drawn under the wrong window, the wrong blend, or the wrong index after a scroll.
- **Tier C, MIP and MinIP at 10 mm:** each refuses `tier-c-unavailable` by name and the plane keeps reading 51. AC11 holds, and no CPU reducer exists.
- **AC9 on the anisotropic sagittal:** composite at count 3 (2 mm) is byte-identical to the plane. The code is right. See S3 for the row.
- **Cursor on a slab moved to index 8:** the worker's target names mode 1 and index 8, the slab's centre plane, not the entry plane at 6. The code is right. See S4 for the row.
- **Two slab cells left idle for 2 s:** no requests leave the page, so the pass 6 re-read does not loop between two slab cells.

## Mutations

Each mutation was restored with `git checkout` of its own file.

| # | Mutation | Row | Result |
|---|---|---|---|
| M1 | `slab` sent at thickness 0 (`true \|\|` in the selection) | tier C row | red (waitFacts timeout, the entry plane never answers facts) |
| M2 | drawn-index restore dropped | f-253-refusal-retry | red, "the page restored the drawn still index" |
| M3 | extra `slab` own key admitted | vitest AC29 row | red |
| M4 | committed value clamped to the input's max | vitest N2 row | red, 3.2 vs 6.4 |
| M5 | `other.mprMaxDirty = true` removed (pass 6 re-read never marked) | f-253-ownership | **green**, D2 |
| M6 | the generation and mode guard removed from `volumeSlabReply` | f-253-ownership | **green**, D2 |
| M7 | the trap resets `mprBlend` to 0 | f-253-trap | **green**, S6 |
| M8 | the worker refuses every slab after the second refusal, so the retry is refused | f-253-refusal-retry | **green**, D2 |

## Defects

**D1. A refused slab leaves the controls disagreeing with the canvas and wedges the cell.**

`volumeSlabReply` restores only the index. `mprThicknessMm` and `mprBlend` keep the refused values, so every later request repeats the refused thickness. Driven on the GPU (probe row P3):

- The cell holds 10 mm composite at index 6. The reader commits 60, which refuses `slab-incomplete`.
- A scroll to index 7 sends `[7, 60]`. It refuses, and the index snaps back to 6. **The cell cannot scroll until the reader lowers the thickness.**
- Picking MIP sends 60 with MIP and refuses. The select shows MIP while the canvas shows the composite 51. The readout then says "drawn 10.00 mm" beside a thickness field that reads 60.

On tier C (probe row T1), at 10 mm every scroll refuses `tier-c-unavailable`. No drawn record comes back, so `vp.mprIndex` moves to 7 while the canvas keeps the index 6 plane (bytes 51, where index 7 would read 224).

This breaks slice 4 pass 1's D3 ("the worker, the controls and the canvas agree"). It is also the AC19 rejected shape: controls naming a blend the canvas is not drawing. The refusal row codifies the 60 explicitly ("the control keeps the typed thickness").

**Fix:** a refusal restores `thicknessMm`, `blend` and `index` from `reply.drawn`, which already carries all three. When no slab is held (`drawn` absent), it restores thickness 0 and the shown stamp's index, so the cell returns to the plane it shows. If the plan's "restores the drawn still index" is meant to exclude this, it needs a lead ruling, because as written the plan and D3 conflict.

**D2. Three browser rows cannot fail on what they claim.** Each was confirmed by a mutation that stays green.

- **Pass 6 re-read (obligation 1's browser half), M5.** `observeOwnership` checks for any outgoing `plane` message for viewport 1. The log is never cleared, so cell 1's own entry plane request satisfies the check.
  - Fix: clear the log after both cells have drawn, then require a `plane` for viewport 1 after cell 0's slab presented event.
- **AC17 discard, M6.** Dropping the guard entirely stays green. The row never asserts that the 25 mm slab left before the stack return. The commit is batched on rAF and `selectOption` races it.
  - Fix: wait for the outgoing `slab` with `thicknessMm` 25 before the mode change, and hold its reply. Request interception or a worker-side delay would do it, the pattern S49's interception fix uses. Then assert the reply arrives and is discarded. Also add a case the mode guard does not cover: an axial to sagittal change, or a series replace, while the slab is pending. That case exercises the generation half.
- **AC14 "a valid retry draws", M8.** A refused retry stays green. `waitSlabReply` is satisfied by the earlier reply, and the 800 ms sleep is followed by a fingerprint that equals `heldFp` whether or not anything drew.
  - Fix: assert a new ok `slabFacts` for the retry's id. Also make the retry change the picture, for example 10 mm MIP reading 224 or index 7, so the bytes prove the draw.

**D3. AC rows the slice owns have no browser row.** Slice 6 (plan lines 780-795) owns no `slab.mjs` rows, so these are slice 5's:

- **AC20:** a probe on a slab cell refuses `slab-probe` and the readout names it. At 0 mm the probe is F-203's.
- **AC21:** the oblique slab leaving the volume reads byte 0 at a hand-chosen absent pixel on the bound surface. The past-end refusal half is present.
- **AC24:** on a DICOMweb cell the slab controls are absent or disabled and nothing is sent.

`grep -n -i 'probe\|oblique\|dicomweb' slab.mjs` finds only the trap-probe build.

## Smells

**S1. Fixed sleeps, and a wait helper that stops waiting after the first slab.**

`waitSlabReply` waits on `mprFacts.sampleCount >= 1`. That stays true from the first slab reply onward, so every later call is a bare 400 ms sleep:
- primary's three blend changes
- the refusal retry
- the trap row
- the surface row's second slab

The primary blend rows are not vacuous, because each blend has its own hand byte, but under load they go red falsely.

The fixed sleeps, by line, and what each should wait on:

- **Inside helpers:** `openPage:315` (800), `pickSeries:343` (800), `waitFacts:382` (+400), `waitOut:387` (+600), `waitSlabReply:394` (+400).
- **Before a fingerprint or byte read:** 491, 705, 722, 730, 738 (400), 754 (600), 771 (800), 782 (600), 811 (400), and 877 (the raised 800, vacuous as D2 says). Each can flake red under load, and 877 can also pass green on no redraw. Each should wait on:
  - a new reply matched by request id after `clearLog`,
  - a presented event with the expected `slabThickness` arriving after that reply,
  - and, for bytes, a poll until the hand byte with a deadline, as the probe does.
- **Settle sleeps before reading state:** 511 and 517 (300 and 400). 511 should wait on the labels' `hidden` and 517 on facts.
- **Waits for the next step:** 905 and 965 (800 and 600) should be the presented wait. 967 (200) waits for the cursor toggle and should wait on the toggle's state. 1019 (400) should wait for `state().thickness === 10`.
- **Negative windows:** 555 (600, after thickness 0, already followed by a presented wait, so redundant), 567 (1000, no request after a blend change at thickness 0) and 921 (1500, no late adoption). A quiet window is legitimate, but each should start after a sentinel round-trip, so a slow page cannot pass by not having flushed yet.
- **Retry loops:** 524-527, 822-825, 850-853 and 971-974 poll every 250 ms with a bound. They are acceptable.

**S2. The window-change rows assert byte 0, which is also the clear colour.** A blank canvas passes both "the slab cell redraws under the new window" and "the plane at thickness 0 draws under the new window too". Use a window that puts 30 strictly inside the ramp. With 100/200, 30 gives 38.44, byte 38, as the probe drove.

**S3. AC9 is driven on the isotropic axial (1 mm by 1 mm).** The plan says "on the anisotropic sagittal of F-203's fixture spacing". An aspect-dropping slab camera passes on axial. The probe shows sagittal at 2 mm (count 3) matching the plane, so the row only needs moving.

**S4. The cursor row's slab sits at the entry plane's index 6.** The row therefore cannot tell the slab's centre plane from "a plane the cell drew earlier", which is the merge review's D1 red. Move the slab to another index first. The probe's index 8 case answers index 8.

**S5. The page's bind count stands in for "reuse of the registered slab row" (obligation 5, AC15).** It cannot see a worker-side re-registration. AC15 asks for the worker's registration count. One option: toggle 0 and 10 mm more times than `CAPACITY` 8 and assert that no `slab-capacity` refusal appears. Not mutation-checked here, because it would need a volume module rebuild.

**S6. The trap row leaves the blend at its default Composite.** A trap that drops the blend goes unseen (M7 green). Set MIP before the trap and assert `blend: 1` on the first slab after the construct, and the select showing it.

**S7. Obligation 7 says names, never bare codes 60 to 67, in slab.mjs.** `slab.mjs:830` asserts `refused.m.code, 66`. The name is already asserted beside it, so drop the number.

**S8. The tier C row drives only Composite.** AC11 says every blend. The probe shows MIP and MinIP refusing by name with the plane kept, so add them, and Average.

## Nitpicks

- **N1.** `GPU_ARGS` and `GPU_COUNT_WRAP` are copied into slab.mjs rather than shared with mpr.mjs. The values are identical today and can drift.
- **N2.** `volumeTrap` resets `mprMaxDirty` but not `mprDrawnSlab` and `mprDrawnThickness`, which `volumeLeaveCell` does reset. It is harmless because the next presented event overwrites them, but the two reset lists disagree.
- **N3.** `volumeEvents` marks every other MPR cell for a re-read on every presented event from a slab cell: window drags, resizes and blend changes, not only held-slab changes. A window drag on a slab cell therefore sends an equal request for every other MPR cell every frame. Gating it on the drawn thickness or the record changing would keep the pass 6 rule and drop the load.

## Obligations, one line each

1. Re-read: the logic is present and the vitest row is sound. The browser half is vacuous (D2).
2. No clamp: holds (M4 red, refusal row).
3. Drawn thickness from the payload: holds, readout "drawn 10.00 mm".
4. The refusal maximum is present (0.0 and 50) and absent on tier C: holds.
5. Surface behaviours: the moves, resize and window reach are driven. The move back on refusal holds. The row reuse proxy is weak (S5).
6. cursor.mjs, view-tools.mjs and mpr.mjs: green.
7. Names in the page hold. One bare 66 in slab.mjs (S7).
8. Cursor on a slab: correct in code. The row is weak (S4).
9. The two volume.rs doc comments: done.

The fixture is built in the test, nothing from the corpus is in git, and the GPU rows use mpr.mjs's GPU_ARGS values and adapter counter.
