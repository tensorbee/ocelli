F-253 slice 5 pass 6: 1 defect, 0 smells, 0 nitpicks.

Reviewed: F-253 slice 5 fix round 5, 3c4f0b7f, against pass 5 (`.claude/reviews/F-253-slice5-pass-5.md`), the "Lead rulings after slice 5 review pass 5, 2026-12-02" in `.claude/plans/F-253-design.md`, and pass 4's ruling above it (one drawn snapshot restored on every refusal).

## Checks run on HEAD 3c4f0b7f

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core` | all exit 0 |
| `npm run test` | exit 0, 2052 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0, 196 passed |
| `slab.mjs` three times | exit 0, exit 0, exit 0 |
| `mpr.mjs`, `cursor.mjs`, `view-tools.mjs` | exit 0 on each |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0, no duplicate top-level declaration |
| fixed sleeps in the new slab.mjs code | none, the diff adds no `waitForTimeout`, `setTimeout` or sleep |

`CARGO_TARGET_DIR` was exported for every run. No `target/` at the worktree root. Every viewer was stopped by its PID through `stopByPid`. The tree is clean apart from the pre-existing untracked `.venv` and the two `node_modules` directories. Probes, the row runner and the mutation script are in `.claude/scratch/glm/rev-253-s5-p6`.

## Mutations, each restored by `git checkout` of page.html

| Mutation | Unit file | Browser row |
|---|---|---|
| refusal restores unconditionally (send sequence check dropped) | red | `f-253-superseded-refusal` red at the Thickness field |
| acquired restore leaves `viewIndex` alone (old branch) | red | `f-253-acquired-restore` red at the refused scroll |
| `vp.rotation = vp.mprDrawnRotation` dropped | red | `f-253-turn-restore` red at the one refused switch |
| turn recorded on every switch | red | `f-253-turn-restore` red at the two switches |

## Sequences driven on the GPU

An in-order refusal hook was used where the order matters: it answers a plane at a chosen index only after every earlier plane or slab request has its reply, the order the real worker keeps. The suite's `__refusePlane` hook answers on the next task, ahead of earlier requests still in the worker.

- **D1, held 10, then 20 and 60 in two flushes.** The real worker draws 20 and refuses 60, the newest. The restore lands on the 20 snapshot. Field, state, readout and snapshot all 20, `snapshotMismatches` empty. Holds.
- **D1, 20, 60, 30, the middle refused.** The 60 refusal is not the newest and restores nothing, and 30 draws. Everything 30. Holds.
- **D1, 20, 60, 70, two refused.** The 70 refusal is the newest and restores the drawn 20. Holds.
- **D1, a refused scroll whose refusal lands after the stack return bumped the generation.** The refusal is discarded by generation, and the stack opens at image 0 with rotation 0. Holds.
- **D2.** The row drives the refused acquired scroll and the refused switch away from acquired, and the stack return opens on image 0. Holds, and the mutation turns it red.
- **D3, the brief's sequence.** Turn axial 90, switch to sagittal (accepted), turn sagittal to 100, switch to coronal (refused). The cell comes back on sagittal at rotation 100 with wrap `rotate(100deg)`, the canvas fingerprint unchanged. That is the turn the canvas showed. Holds.
- **S1.** The max-quiet row now waits for a cell 1 plane request logged after the first presented 10. The page's log listener is added in the Worker constructor ahead of the page's own handler, so the presented event is logged before the re-read it triggers is sent. slab.mjs green three times.

## Defects

**D1. The turn restore is keyed on the mode differing from the snapshot, not on the turn the drawn picture was shown at. Two sequences leave the wrap's turn unequal to what the canvas showed.**

`volumeRefusalRestore` puts `mprDrawnRotation` back only when `vp.mprMode !== snap.mode`, and `mprDrawnRotation` is the turn at the last switch from the drawn mode. Neither is tied to the snapshot.

- **Switch away and back before the reply.** Turn axial to 90 (wrap `rotate(90deg)`). In one frame switch to sagittal and back to axial. The first switch records 90 and resets the turn to 0. The second finds the cell off the drawn mode and records nothing. One axial plane at 6 goes out and is refused, and that refusal is the newest. The restore finds `vp.mprMode === snap.mode` ("axial") and skips the turn. Result: `rotation 0`, transform `none`, `mprDrawnRotation 90`, canvas fingerprint unchanged. The held axial picture, drawn and shown turned 90, is now shown unturned with no draw. That is pass 5's D3 by another route. The refused request was a mode switch, and the ruling says a refused switch restores the turn.
- **Accepted switch, then a refused switch sent before its reply.** Turn axial to 90. Switch to sagittal (flush, request sent), then to coronal (flush, request sent) before either reply. Both switches reset the turn to 0, and only the first records it (90). The worker draws sagittal, so the snapshot becomes sagittal, and the sagittal picture is shown at rotation 0. Then coronal is refused in order, and that refusal is the newest. The restore finds `coronal !== sagittal` and writes `rotation = 90`. Result: mode sagittal, wrap `rotate(90deg)`. The sagittal plane is shown turned by the axial plane's 90, a turn it was never drawn or shown at. A held slab in a switch can be refused by the real worker (slab-incomplete), so this order is reachable without the test hook.

The record of the turn has to belong to the snapshot: the turn the wrap showed with the drawn picture, written when the reply is presented and followed by the reader's turns while no switch is pending. A refusal of the newest request after any switch since that snapshot restores it. README lines 519 and 520 and more.html line 400 ("A refused mode switch also puts back the plane's planar turn") are false in both sequences. A row should drive both. The existing two-switch case does not catch this, because sagittal then coronal in one frame never draws sagittal and never returns to the drawn mode.

## Documentation sentences

Apart from the turn sentence above, the README.md and more.html edits are true against the page. "In Acquired the stack image the plane showed" matches `snap.viewIndex` on a refused switch, and on a refused scroll the row also drives. "A refusal of a request the cell has already replaced with a newer one restores nothing" matches the `drawn.seq === vp.mprSendSeq` gate on both reply branches. "60 and then 20 committed before either reply leave 20 in the field when the worker refuses 60 and draws 20" matches the real-worker row and the probe.
