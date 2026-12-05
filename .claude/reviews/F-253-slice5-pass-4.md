F-253 slice 5 pass 4: 3 defects, 0 smells, 1 nitpick.

Reviewed: F-253 slice 5 fix round 3, 703a6a97, against pass 3 (`.claude/reviews/F-253-slice5-pass-3.md`), the "Lead rulings after slice 5 review pass 3, 2026-12-02" in `.claude/plans/F-253-design.md`, and the implementer report at the tail of `t-253ao/log.txt`.

## Checks run on HEAD 703a6a97

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core` | all exit 0 |
| `npm run test` | exit 0, 2050 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0 |
| `slab.mjs`, `mpr.mjs`, `cursor.mjs`, `view-tools.mjs` | exit 0 on each |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0, no duplicate top-level declaration |
| fixed sleeps in the new row | none. The refusal is dispatched on a `setTimeout(..., 0)` inside the wrapper, which is the reply's own task hop and not a wait. Every wait in `observePlaneRestore` is a `waitOutMatch`, `waitReply` or `waitPresented` |

`CARGO_TARGET_DIR` was exported for every run. No `target/` at the worktree root. Every viewer was stopped by its PID through the runner's `stopByPid`. The tree is clean apart from the pre-existing untracked `.venv` and the two `node_modules` directories.

## Mutations

Each restored with `git checkout` of its own file, tree confirmed clean afterwards. Browser rows ran through a copy of the current slab.mjs, `.claude/scratch/glm/rev-253-s5-p4/rows.mjs`.

| Mutation | Rows | Result |
|---|---|---|
| `volumeSlabRefusalRestore` and `syncVolumeBar` removed from `volumePlaneReply`'s refusal branch | f-253-plane-restore | red, "the index left at the refused 7". Unmutated green four times in a row |
| `event.vertical` dropped from the `volumeEvents` stamp | page-volume.test.ts | red at line 1122, the new vertical-only step. Unmutated green |

S1's 7-after-6 row and N1's unit row both do what the ruling asked. F-203's suites stay green, and the unit harness change (the real restore extracted, `syncVolumeBar` stubbed) keeps the D9 row's meaning.

## The three cases the brief asked to drive

All three use the wrapper's own `__refusePlane` interception, the committed row's mechanism, on the GPU.

- **A, a cell holding a 10 mm slab, thickness committed to 0, the plane at 6 refused.** Before: thickness 10, drawn thickness 10, stamp `{mode 1, index 6}`. After: `mprThicknessMm` 0, the Thickness field "0", the readout still "3 samples, max 50.00 mm, drawn 10.00 mm", and the canvas fingerprint still equals the held slab's. The next scroll sends a `plane` at 7, not a slab.
- **B, oblique at index 0, horizontal angle 0 changed to 20, the plane refused.** After: index 0, `mprHorizontal` 20, the angle field "20", and the canvas unchanged from the 0-degree plane.
- **C, axial at 6, mode switched to sagittal, the plane at 24 refused.** After: mode `sagittal`, index 24, `mprShownStamp` null, and the canvas unchanged from the axial plane.

So the restore returns the cell to what the canvas shows only in the no-slab, same-mode, same-angle case the committed row covers.

## Defects

**D1. A refused plane on a cell that holds a slab drops the thickness to 0 while the slab stays drawn.**

The plane refusal carries no `drawn` record, so `volumeSlabRefusalRestore` takes its no-record half and writes thickness 0. The page already knows the cell holds a slab (`mprDrawnSlab` true, `mprDrawnThickness` 10), but the restore does not read it. Case A above: the field says 0 while the canvas and the readout say 10 mm. more.html line 400 says "a refused slab and a refused plane alike ... go back to the drawn slab's values, or to thickness 0 and the shown plane when no slab is held". A slab is held here and the field does not go back to 10, so the sentence is false in this case, and README line 515's "restores the whole drawn state" is false with it. The fix is to restore from the drawn slab the page holds when the reply carries no record, and to add a row: commit 0 over a held 10 mm slab, refuse the plane, and assert 10 in the field.

**D2. A refused oblique angle change leaves the refused angle on the cell and in the field.**

The ruling says the refusal "restores the cell's drawn index, mode and angles from the shown stamp". The implementer's note says the angles agree because "a refusal leaves them standing". That is not so. The angle `change` handler writes `vp.mprHorizontal` before the request is built, so the request carries the new angle and a refusal leaves the new angle standing on the cell, not the drawn one. Case B: the cell and the field read 20 and the canvas shows 0. The next scroll sends 20 as if it were drawn. The stamp holds only `{mode, index}`, so the restore has no angle to return to. README's "restores the whole drawn state" is false here, and the drawn state is what the ruling names.

**D3. A refused plane after a mode switch leaves the new mode and its entry index on the cell.**

`volumeSetMode` sets `mprShownStamp = null` before the request goes out, so the refusal's stamp half restores nothing: the index stays on the new mode's centre and the mode stays new. Case C: the cell reads sagittal at 24, the canvas shows axial at 6, and the letters and corners are repainted for sagittal. The ruling names mode explicitly. As with D2, the shown identity has to outlive the mode switch until a reply replaces it, or be saved for the refusal to restore.

D2 and D3 share a root cause: the restore reads a stamp that does not hold the angles and does not survive a mode change. Both need a row of their own, each red with its half of the restore removed. If the lead rules that angle and mode refusals are out of scope, the README and more.html sentences need scoping to the index and thickness instead.

## Nitpicks

- **N1.** The final assertion of `observePlaneRestore`, `notEqual(await fingerprint(page, 0), planeFp)`, reads the canvas once, straight after `waitPresented`, with no poll. In the first run of this pass's runner, where the row was the first row against a fresh viewer, it went red with "the plane at index 7 drew, the picture changed". It was green in the full slab.mjs run and in four later runs. The presented event can arrive before the bitmap reaches the canvas, so the row can go red without a defect. Polling until the fingerprint differs, in the shape of `pollFingerprint`, would close the race.
