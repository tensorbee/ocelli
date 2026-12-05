F-253 slice 5 pass 5: 3 defects, 1 smell, 0 nitpicks.

Reviewed: F-253 slice 5 fix round 4, 87c00726, against pass 4 (`.claude/reviews/F-253-slice5-pass-4.md`), the "Lead rulings after slice 5 review pass 4, 2026-12-02" in `.claude/plans/F-253-design.md`, and the implementer report at the tail of `t-253ap/log.txt`.

## Checks run on HEAD 87c00726

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core` | all exit 0 |
| `npm run test` | exit 0, 2051 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0 |
| `slab.mjs` three times | exit 0, exit 0, exit 0 |
| `mpr.mjs`, `cursor.mjs`, `view-tools.mjs` | exit 0 on each |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0, no duplicate top-level declaration |
| fixed sleeps in slab.mjs | none. The only `waitForTimeout` calls are the poll interval inside `pollBytes`, `pollFingerprint` and the new `pollFingerprintAway`, each looping on an observable comparison against a deadline. The only `setTimeout` is the wrapper's task hop for the refusal it answers |

`CARGO_TARGET_DIR` was exported for every run. No `target/` at the worktree root. Every viewer was stopped by its PID through `stopByPid`. The tree is clean apart from the pre-existing untracked `.venv` and the two `node_modules` directories. Probes and the row runner are in `.claude/scratch/glm/rev-253-s5-p5`.

## The ruling's shape

- **Write points.** `mprShownSnap` is written in exactly five places: `null` in `blankViewport`, `volumeLeaveCell` and the trap reset, and `{ ...drawn, facts }` in the accepted branches of `volumeSlabReply` and `volumePlaneReply`. `volumeSendPlane` builds the drawn record into the closure and writes nothing. `volumeSetMode` does not clear it.
- **One restore.** `volumeSlabRefusalRestore` is gone from the tree (git grep finds no caller or test). Both refusal branches call `volumeRefusalRestore(vp)` and nothing else writes cell state on a refusal.
- **The property row.** `f-253-snapshot-restore` drives thickness, blend, scroll, mode (case C), the plane over a held slab (case A) and both angles (case B and the vertical). Each case went red under its own mutation in a browser run of the row alone, every mutation restored by `git checkout` of page.html:

| Mutation in `volumeRefusalRestore` | Row result |
|---|---|
| `vp.mprIndex = snap.index` removed | red at the scroll case |
| `vp.mprThicknessMm = snap.thickness` removed | red at the thickness case |
| `vp.mprBlend = snap.blend` removed | red at the blend case |
| `vp.mprMode = snap.mode` removed | red at case C |
| `vp.mprHorizontal = snap.horizontal` removed | red at case B |
| `vp.mprVertical = snap.vertical` removed | red at the vertical case |
| `vp.mprFacts = snap.facts` removed | red at case C's letters |
| `volumeSetMode` clears `mprShownSnap` | red at case C |

Sequences the row does not drive and that hold: two refusals in a row, a refused slab after a window change on a held slab (the corner keeps the reader's window, the canvas is unchanged), the stack return clearing the snapshot and a refused first plane on re-entry leaving the state alone, and a refused slab queued behind a mode switch whose first draw was still pending (the worker answers in order, so the restore lands on the new mode's fresh snapshot).

## Defects

**D1. A refusal restores over a newer request still in flight, so a later accepted draw leaves the controls on the old snapshot.**

The restore reads the snapshot when the refusal lands, whatever the cell sent after the refused request. Driven with the real worker: a held 10 mm slab, then 60 and 20 committed in two flushes before either reply. The worker refuses 60 and draws 20 in order. The refusal puts the thickness and the field back to 10, then the accepted 20 writes a snapshot of 20 and the canvas, the readout ("5 samples, max 50.00 mm, drawn 20.00 mm") and the presented payload all say 20, while `mprThicknessMm` and the field say 10. The next scroll sends a slab at `thicknessMm: 10`. The same holds for any refused request followed by an accepted one sent before the refusal lands, a scroll reversing direction across a slab-incomplete index among them. That leaves the cell in exactly the state the ruling forbids, a control unequal to what the canvas shows. README line 516 "restores the whole drawn state" and the more.html line 400 sentence are false in this case. With two real animation frames between the commits on the 12-slice fixture the refusal arrived inside the first frame, so the window is the worker's latency. A refusal whose request is not the cell's newest in-flight plane or slab request must not restore, the newer reply writing the truth when it lands, and a row should drive the two-flush sequence.

**D2. A refusal on an acquired snapshot leaves `viewIndex` at the refused position, and the stack return and the next scroll read it.**

`volumeRefusalRestore` skips `viewIndex` when the snapshot is acquired, and the unit row pins that skip ("An acquired snapshot leaves viewIndex alone ... viewIndex names the stack image the cell left with"). That sentence is wrong. In acquired mode `showIndex` writes `viewIndex` and `positions` on every scroll, and `volumeLeaveCell` keeps `viewIndex` as the stack image when leaving an acquired cell. Driven on the GPU:

- Acquired at image 0, a scroll to image 1 refused. After the restore `mprIndex` is 0 and the canvas shows image 0, but `viewIndex` is 1. The next wheel step sends staged index 2, skipping image 1.
- Acquired at image 0, a switch to axial refused. After the restore the cell reads acquired at 0, but `viewIndex` is 6, the axial centre `volumeSetMode` wrote. Stack then opens on image index 6, not the image the acquired plane showed.

The acquired snapshot needs the stack image it drew (or the restore maps the staged index back to it), and the unit row's acquired case should assert it.

**D3. A refused mode switch loses the reader's planar turn, so the held picture is shown differently with no draw.**

`volumeSetMode` writes `vp.rotation = 0` before the request goes out, and the restore does not put it back. Driven: an axial cell turned 90 degrees (wrap transform `matrix(0, 1, -1, 0, 0, 0)`), then a switch to sagittal refused. After the restore the mode is axial and the canvas holds the axial picture, but `rotation` is 0 and the wrap's transform is `none`, so the held plane shows unturned. more.html line 400 says a refused plane keeps "the last usable view", and use.html line 970 documents the planar turn on an MPR cell. The rotation is cell state the refused request changed, so it belongs in the snapshot or must not be cleared until the new mode's reply is accepted.

## Smells

**S1. `f-253-max-quiet`'s first wait is satisfied by a request already in the log, so the row can go red without a defect.** This is the flake the implementer saw in run 1.

The row does not clear the log before `setThickness(page, 0, 10)`, and `waitOutMatch(page, "plane", { viewport: 1 })` resolves on any cell 1 plane message. Cell 1's own entry plane request is already there, so the wait returns at once. In seven probe runs the matched request was cell 1's entry plane, logged before the presented 10, four times. The re-read the comment describes was a later request each time. When that re-read goes out after `clearLog`, inside the drag, `toOne` holds it and the row reports "sent the neighbouring MPR cell no request" red. The comment "The wait for its reply ends the marked window, so the drag's count starts clean" is false in those runs. The row's own second half already requires the plane to follow the presented 10 (the `findLastIndex` wait), and the first half needs the same ordering. The row predates this round, and slab.mjs was green three times here.
