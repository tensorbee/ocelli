F-253 slice 5 pass 3: 0 defects, 1 smell, 1 nitpick.

Reviewed: F-253 slice 5 fix round 2, cd1620d0, on work/f-253-s5-glm-s49. Checked against pass 2 (`.claude/reviews/F-253-slice5-pass-2.md`), the "Lead rulings after slice 5 review pass 2, 2026-12-02" in `.claude/plans/F-253-design.md`, and the implementer report at the tail of `t-253an/log.txt`.

## Checks run on HEAD cd1620d0

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume`, `npm run build --workspace @ocelli/core` | all exit 0 |
| `npm run test` | exit 0, 2050 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0, 196 passed |
| `slab.mjs`, two runs | exit 0 on both. A third full run, started by accident alongside the probe and so under extra load, also asserted every row |
| `mpr.mjs`, `cursor.mjs` | exit 0 on each |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0, no duplicate top-level declaration |
| fixed sleeps in slab.mjs | none. The only `waitForTimeout` calls are the two 150 ms intervals inside the bounded `pollBytes` and `pollFingerprint`. `setTimeout` and `sleep` appear only in comments |

`CARGO_TARGET_DIR` was exported for every run. No `target/` was left at the worktree root. Every viewer was stopped by its PID. The tree is clean apart from the pre-existing untracked `.venv` and the two `node_modules` directories.

## Mutations

Each mutation was restored with `git checkout` of its own file, and the tree was confirmed clean afterwards. The rows ran through a copy of the current slab.mjs's own rows, `.claude/scratch/glm/rev-253-s5-p3/rows.mjs`.

| # | Mutation | Rows | Result |
|---|---|---|---|
| MA | the no-record branch's stamp index restore removed | tierRestore | red, "the index left at the refused 7" (D1) |
| D2g | the named gate keyed on the thickness alone | maxQuiet | red, the mode-switch re-read wait timed out after the drag section passed (D2) |
| D2g | the same, unit | page-volume.test.ts | red at the sagittal mark |
| D2r, D2m, D2h | residency, mode or horizontal angle dropped from the stamp | page-volume.test.ts | red on each |
| D2v | the vertical angle dropped from the stamp | page-volume.test.ts | **green**, N1 |
| S1 | cycle 4's 10 and 0 commits in one flush, so its slab request is never sent | reuse | red, "cycle 4 sent one slab request, got 0". Unmutated row green |
| M5 | `other.mprMaxDirty = true` removed | ownership, maxQuiet | red on both |
| M6 | the generation and mode guard removed from `volumeSlabReply` | ownership | red, "the late reply was discarded before any restore" |
| M6b | only the generation half removed | ownership | red, "the stale reply named no sentence" |
| M8 | the worker refuses the slab at index 7 and 10 mm | refusal | red, the retry's ok reply never came |

## The probe

`.claude/scratch/glm/rev-253-s5-p3/probe.mjs` is pass 2's probe on the current slab.mjs, plus a drag counter and a plane-refusal row.

- **The 27 pixel rows of pass 2 pass again**, GPU and tier C, all hand values from PS3.3 C.11.2.1.2.1 LINEAR.
- **N3 is not re-introduced.** With cell 0 holding a 10 mm slab next to an axial cell 1, a 60-step window drag on cell 0 in axial, then in sagittal, then in coronal each presented 61 named events at 10 and sent cell 0 only 61 `window` messages and cell 1 nothing. Each mode switch at 10 mm sent cell 1 its re-read `plane`.
- **Pass 2's `n3` row now reads** presented `[10, 10]` and one `plane` to cell 1.

## The rulings

- **D1.** Done. `observeTierRestore` commits 10 mm and scrolls to 7 in one commit frame. It asserts the one `slab` at index 7 refuses `tier-c-unavailable` with no `drawn` record, that the index is back on 6 at thickness 0, and that the canvas fingerprint is the index 6 plane's. Red under MA.
- **D2.** Done. The gate compares residency, mode, both angles and thickness for a named event, and an unnamed (`NO_PLANE_MODE`) event keeps the thickness rule without touching the stored identity. The browser row's sagittal switch at 10 mm requires the neighbour's `plane` after the re-presented 10, and asserts the sagittal sample count of 11 (floor(10 / 1.0) + 1, which recomputes). Both rows are red under D2g. The new field is reset in the factory, at the MPR exit and in the trap.
- **D3.** README, use.html and more.html now describe the restore, and the slab-refusal half is true against the page. The plane half of the sentence is not (S1 below).
- **S1.** Done. The log clears each cycle, each cycle asserts one slab request and no `slab-capacity`, and the total of 11 is asserted. Red when a cycle's request is dropped.
- **Nitpicks.** The ownership assertions now say "the late reply". `gpu_env.mjs` carries the `installed` and `absent` explanation.

## Smells

**S1. The documents say a refused plane puts the still position back, and the page does not.**

- more.html's Slab paragraph says "a refused slab and a refused plane alike keep the last usable view, and the Thickness input, the Blend select and the still position go back to the drawn slab's values, or to thickness 0 and the shown plane when no slab is held".
- README line 515 says the same in general terms: "a refusal names its reason and restores the whole drawn state ... and to thickness 0 and the shown plane when no slab is held".
- use.html's tier C sentence says "every refusal returns ... the still position to the shown plane".

Only `volumeSlabReply` calls `volumeSlabRefusalRestore`. `volumePlaneReply`'s refusal branch names the sentence and returns, so `mprIndex` stays on the refused index.

Driven on the GPU with the worker refusing the plane at index 7 (`runPlane`, restored afterwards), from the axial plane at index 6 with thickness 0: the page's index after the refusal is 7, while the shown stamp still reads `{mode: 1, index: 6}`.

Fix: scope the three sentences to a refused slab request, and say what a refused plane does. Or, if the lead rules the plane refusal should restore too, make the page do it and add a row.

## Nitpicks

- **N1.** The unit row's "an oblique angle move ... marks too" moves only `horizontal`. Dropping `event.vertical` from the stamp leaves page-volume.test.ts green (D2v). One more equal-thickness event that moves only `vertical` would cover the other angle the ruling names.
