F-253 slice 6 pass 3: 0 defects, 0 smells, 1 nitpick.

Commit ff88bb55 (`git diff HEAD^ HEAD`), worktree ocelli-wt/f253s6, checked against pass 2 and the lead rulings after it. Scratch and logs are in `.claude/scratch/glm/rev-253-s6-p3`. Each mutation was applied with `mut.sh` and restored by `git checkout` of that file alone, and the tree was clean afterwards.

## Nitpick

**N1.** The catalogue limit, rendered into the runbook, says "the first plane's refusal and stale branches are its two stub-page rows, each red with its branch removed". They are one row, "waitForFirstFacts ends at once on a refusal status and on a stale discard", which drives two stubs. Each stub goes red with its own branch removed, measured below, so the coverage claim holds. Only the count of rows is wrong. "Its stub-page row's two stubs" would be accurate.

## Pass 2's findings, closed

- **S1.**
  - `tiersPerSampleOf(samples, tiers, perPage)` is now one pure helper in viewer_mpr_work.mjs. `runPlaneStep` (line 890) and `runSlabStep` (line 1026) both call it with `stepsPerPage`.
  - Both runs throw before the call when a page recorded a sample count other than `stepsPerPage`. That keeps the helper's index-over-perPage rule sound, and the helper's docblock states it.
  - The cursor module now imports the same helper instead of keeping its own copy. Its call site is unchanged, and both of its exchange loops refuse a short page.
  - Mutations that went red:
    - P1: the helper returns `tiers[0]`. Red in the new mixed-tier row. Under the same mutation, two cursor rows also go red: "tiersPerSampleOf maps each page's tier" and "a stack page whose route read another tier".
    - P9: the helper indexes by `index % tiers.length`. Red.
    - P2 and P3: either run's call is replaced inline by `samples.map(() => tiers[0])`. Red in the step-runs source row, which now pins the helper call in both runs.
- **S2.** P4 and M15 replace the rethrow with `return { selfTest: true }`. Both go red in the tier C outcome row.
- **S3.**
  - P5 and P6 replace the refusal branch and the stale branch with `return false`. Both go red.
  - P7 and P8 delete each whole branch. Both go red.
  - Making the stub reject on a false return is faithful to Playwright, which keeps polling on a falsy value until its timeout. Without that, a `return false` mutation would have fallen through to the same builder message.
  - `--check-runbook` exits 0, and the census shows 0 watched by nothing.
- **Nitpicks.**
  - The `waitForFirstFacts` docblock names only the `.fault` paragraph.
  - The runner header states both host outcomes, and the slab self test below confirms the tier C one.
  - The hook row asserts a null name and the `tier-c-unavailable` name. M16 (`name: null`) goes red there.

## Pass 1 and 2 confirmations, not regressed

M1 to M5 and M8 to M14 were re-applied, and each went red in the row pass 2 named:

| Mutations | Row |
|---|---|
| M1, M2 | commit pairing |
| M3, M14 | commit refusal and stale |
| M4 | commit trap |
| M5 | first facts trap |
| M8, M9 | step runs |
| M10, M11 | tier C outcome |
| M12, M13 | precondition |

## Self tests

- **plane_step:** exit 0. Tier C, steps of 125.5, 66.3 and 66.9 ms, 0 refusals, 0 stale.
- **slab_step:** exit 0. It reports `applies: false`, `outcome: "does not apply on tier C"`, `refusal: "tier-c-unavailable"` and tier C, with no `step_ms` and no figure.
- After both runs, nothing was written, no folder viewer was left running, and there is no target/ at the worktree root.

## Commands (CARGO_TARGET_DIR=ocelli-wt/target-f253s6, NODE_OPTIONS unset, bounded by with-timeout.sh 900)

| Command | Exit |
|---|---|
| `bin/ocelli.sh wasm` / `wasm-decode` / `wasm-volume` | 0 / 0 / 0 |
| `npm run build --workspace @ocelli/core` | 0 |
| `cargo build --release -p ocelli-folder-viewer` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `bin/ocelli.sh gate bench` | 0 |
| `npm test` in tools/bench (550 tests, 544 pass, 6 skipped) | 0 |
| `python3 scripts/bench_check.py` | 0 |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `python3 scripts/guard_census.py` / `--check-runbook` | 0 / 0 |
| plane_step self test | 0 |
| slab_step self test | 0, the named tier C outcome |
