F-253 slice 5 pass 2: 3 defects, 1 smell, 2 nitpicks.

Reviewed: F-253 slice 5 fix round 1, part A 8c48184b and part B 6593f784, with the slice 6 merge 804a2a6d, on work/f-253-s5-glm-s49 at HEAD 804a2a6d. Checked against pass 1 (`.claude/reviews/F-253-slice5-pass-1.md`), the "Lead rulings after slice 5 review pass 1, 2026-12-02" in `.claude/plans/F-253-design.md`, and the implementer reports in `t-253aj/log.txt` and `t-253al/log.txt`.

## Checks run on HEAD 804a2a6d

The volume module was rebuilt fresh before any suite ran. `crates/ocelli-render/shaders/slab.wgsl` was last changed in 5fb73508 (slice 2a), and `git diff 6593f784~3 HEAD -- crates/` is empty, so part B's temporary shader edit left nothing behind.

| Check | Result |
|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume`, `npm run build --workspace @ocelli/core` | all exit 0 |
| `npm run test` | exit 0, 2049 passed |
| `npx tsc --build --force` | exit 0 |
| `npm run lint` | exit 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` | exit 0, 196 passed |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Volume 4,408,481 bytes against a ceiling of 4,583,005 |
| `slab.mjs`, three runs | exit 0 on all three |
| `mpr.mjs`, `cursor.mjs`, `view-tools.mjs` | exit 0 on each |
| `tools/bench` `npm test` | exit 0 |
| `python3 scripts/prose_check.py` | exit 0 |
| duplicate declaration scan of page.html | exit 0, no duplicate top-level declaration |

`CARGO_TARGET_DIR` was exported for every run. No `target/` was left at the worktree root. Every viewer was stopped by its PID.

## Mutations

Each mutation was restored with `git checkout` of its own file, and the tree was confirmed clean afterwards. The rows ran through a copy of slab.mjs's own rows in `.claude/scratch/glm/rev-253-s5-p2/rows.mjs`.

| # | Mutation | Rows | Result |
|---|---|---|---|
| M5 | `other.mprMaxDirty = true` removed | ownership | red, the re-read wait timed out |
| M6 | the generation and mode guard removed from `volumeSlabReply` | ownership | red, "the late refusal was discarded before its restore" |
| M6b | only the generation half removed (`if (!mprCell(vp)) return;`) | ownership | red at the series replace, "the stale reply named no sentence" |
| M8 | the worker refuses the slab at index 7 and 10 mm (volume-worker.js) | refusal-retry | red, the retry's ok reply never came |
| MA | the no-record branch's stamp index restore removed | tier C, tier-restore | **green**, D1 |

## The pixel checks, driven by a reviewer probe

The probe is `.claude/scratch/glm/rev-253-s5-p2/probe.mjs`. It uses slab.mjs's own fixture and helpers, and it polls three fitted axial points until they reach the hand byte. All values use PS3.3 C.11.2.1.2.1 LINEAR. **27 of 27 rows passed.**

- **GPU, 150/400.**
  - At index 6 (slices 0, 30, 300): composite 51, MIP 224, MinIP 32, average 102.
  - After a scroll to index 5 (slices 0, 0, 30): average 10 reads 38, MIP 51, MinIP 32, composite 32.
- **GPU, after a window change to 60/200.** The hand bytes are 0 to 51, 10 to 64, 30 to 90, 110 to 192 and 300 to 255. None of them sits near a .5 rounding edge.
  - At index 5: composite 51, MIP 90, MinIP 51, average 64.
  - After a scroll back to index 6: average 192, composite 90, MIP 255, MinIP 51.
  - After a scroll to index 7: MinIP 51, composite 255, average 192.
- **Tier C.**
  - The plane reads 51 at index 6. After a scroll to index 5 it reads 32, and after the window change to 60/200 it reads 51.
  - Each of the four blends at 10 mm refuses `tier-c-unavailable`. The state returns to thickness 0 at index 5 and the plane keeps reading 51.
  - A 10 mm commit and a scroll to 7 in one frame send `slab` at index 7, which refuses. The page's index returns to 5 and the canvas still reads 51. The code is right, but no suite row drives this case (D1).

No slab is drawn under the wrong window, the wrong blend or the wrong index.

## Defects

**D1. The ruled tier C case, "a scroll at a slab thickness leaving the page's index on the drawn plane", has no browser row, and its index half can be deleted with the suite green (MA).**

The rows touch tier C restores in three places, and none of them can see the index half:
- `observeTierRestore` and `observeTierSlab` commit 10 mm at the still index 6 and then assert `index === STILL`. The index never moved, so that assertion holds whether or not the restore runs.
- The S8 loop's index assertion is vacuous for the same reason.
- `observeTierRestore`'s scroll happens after the restore already set thickness 0, so it sends a plane. That is not a scroll at a slab thickness.

The assertion text "red with the index left at the refused 7" describes a request the row never makes.

Fix: commit 10 mm and scroll to 7 in one commit frame, as the probe does. Assert that the outgoing `slab` carries index 7 and refuses by name, that the page's index is back on 6, and that the canvas still reads the index 6 plane.

**D2. The N3 gate keys on the drawn thickness alone, so a held slab that changes at an equal thickness re-reads no other cell's maximum.**

`volumeEvents` marks the re-read only when `drawn !== vp.mprDrawnThickness`. But the shared charge is the slab stamp's width times height times sample count (`cell_held_bytes`, `slab_stamp_bytes`), and that changes at an equal thickness on:
- a mode change inside MPR, axial 48 x 32 x 3 against sagittal 32 x 12 x 11
- an oblique angle change
- a series replace

Driven on the GPU (probe row `n3`): with cell 0 holding axial 10 mm next to an axial cell 1, switching cell 0 to sagittal presents `[10, 10]` and sends cell 1 no request. The ruling says the re-read runs "when a cell's held slab changes". A mode change is such a change, and the pre-N3 code covered it. The other cell's input maximum then stays at a value computed against the old charge, which is wrong whenever the host budget binds.

Fix: gate on the held slab's identity or its charge, for example the mode, the angles, the residency and the sample count along with the thickness, not on the thickness alone. Add a row where a mode change at an equal thickness re-reads the neighbour, next to the existing drag row that sends nothing.

**D3. The user documents do not describe the restore that slice 5 now does.**

- README line 516 and more.html's Slab section say only that "a refusal keeps the drawn picture and names its reason" and "leaves the held picture and its geometry alone".
- use.html's tier C paragraph says a thickness above 0 refuses by name and "the controls stay available". It does not say the Thickness input returns to 0.
- No document says that a refusal puts the Thickness input, the Blend select and the still position back to the drawn slab's values, or to thickness 0 and the shown plane when no slab is held.

That restore is now the reader-visible behaviour: type 60, see 10 come back. The documents must say it, under the standing rule that README, Use and More stay current with every story.

## Smells

**S1. The reuse row's waits are satisfied by earlier cycles, and the count it claims is never asserted.**

`observeReuse` never clears the log inside its loop. So from the second cycle on:
- `waitOutMatch(slab, {thicknessMm: 10, index: STILL})` and `waitOutMatch(plane)` return at once on the first cycle's entries.
- `waitReply` then waits on whichever matching id is last, which may be the previous cycle's.

Under load, a 10 and a 0 commit can land in one flush and send only the plane. The row would then exercise fewer slab registrations than the eight slots it means to exceed, and still read "eleven slab requests over eight graph slots". Clear the log per cycle, or match each request by an id newer than the last, and assert that the count of outgoing `slab` messages is 11.

## Nitpicks

- **N1.** The ownership row's stack-return assertions say "the late refusal was discarded" and "the late refusal named no sentence", but that row waits for and receives an ok reply (`waitReply(page, pending.id, true)`). Say "the late reply".
- **N2.** Moving `GPU_COUNT_WRAP` into `gpu_env.mjs` dropped mpr.mjs's explanation of the `installed` and `absent` marker: a realm the prefix never instrumented prints nothing and is red, rather than reading as a null adapter (the D1 pass 5 and N1 pass 6 rulings). The shared module's comment should carry it.

## The rulings, one line each

- **D1, the whole drawn state.** The page code is right: the record case restores index, thickness and blend, and the no-record case restores thickness 0 and the stamp's index. The GPU rows for the 60 mm refusal followed by a scroll that draws, and for the refused MIP leaving the select on the held blend, are present and able to fail. The tier C scroll row is missing (D1 above).
- **D2 and S1.** No fixed sleep remains. The only `waitForTimeout` calls are the 150 ms intervals inside the bounded `pollBytes` and `pollFingerprint`, and `setTimeout` does not appear. M5, M6 and M8 each go red, and the generation half alone goes red too (M6b). The reuse loop still has stale waits (S1 above).
- **D3.** The AC20, AC21 oblique byte 0 and AC24 rows are present. The AC21 hand values 103, 68, 49 and 42 recompute. The implementer showed AC20 and AC24 red under their mutations, and AC21 red with the shader's absent discard removed.
- **Smells.** S2 (byte 38 under 100/200), S3 (the sagittal at count 3), S4 (index 8, byte 32), S6 (MIP held across the trap), S7 (no bare 60 to 67 code) and S8 (all four tier C blends) are done. S5 is done apart from S1 above.
- **Nitpicks.** N1 (shared `gpu_env.mjs`, mpr.mjs green) and N2 (the trap clears the drawn slab, with unit rows) are done. N3 is done for the drag, with a row counting requests over a drag, but its gate is too narrow (D2 above).
- **Slice 6 merge.** The documents describe slice 5's behaviour except the restore (D3 above).
- **Duplicate declaration scan.** Clean.
