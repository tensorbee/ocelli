F-253 slice 6 pass 2: 0 defects, 3 smells, 3 nitpicks.

Commit 7b3f9b97 (`git diff HEAD^ HEAD`), worktree ocelli-wt/f253s6, against pass 1 and the lead rulings after it, the bench precondition and the tier C self-test outcome included.

## Smells

**S1. The per-sample tier row stays green when mixed tiers pool, the case the S3 ruling names.**
- The row "the step runs classify each sample's tier and the slab run never steps the plane route" is a source pin on the text `samplesOfRunTier(samples, tiersPerSample)`.
- Mutation M6 leaves that call as written and labels every sample with the first page's tier in `runSlabStep`, `result.samples.map(() => tiers[0])` in the `tiersPerSample` builder. Samples from mixed tiers then pool into one figure. All 48 rows stay green. M7, the same change in `runPlaneStep`, also stays green.
- The row's comment says that replacing the call "with tiers[0] named for every sample, goes red here". That is true only when the call text changes. It is not true for the builder that feeds the call.
- Fix: pin the builder too, for example `result.samples.map(() => tiers[index])` in both runs. Or move `tiersPerSample` into a pure helper and give that helper a row over two pages that resolve different tiers.

**S2. Nothing pins the rethrow that keeps the slab self test from passing a subject that did not run.**
- `measureSlabStep`'s self test catches the commit failure. It then reports the named outcome only when `slabSelfTestOutcomeOf` returns one, and otherwise runs `throw commitFailure`.
- Mutation M15 replaces that line with `return { selfTest: true }`. Any failure other than tier C would then exit 0, with no figure and no outcome. The tier C outcome row stays green, because its source pin checks only the helper call, `applies: outcome.applies` and the absence of `step_ms`.
- The row's comment says "a self test that swallows the commit failure inline ... goes red here". That sentence is not what the row checks.
- Fix: also assert `if (outcome === null) throw commitFailure;` on the same slice.

**S3. The catalogue limit says pure rows prove the first plane wait's refusal and stale branches. Nothing does.**
- The new limit text, rendered into the runbook, reads: "the first plane's refusal and stale branches are the pure rows'". The pure rows drive `firstPlaneFailureOf`, the builder. They do not drive the wait.
- Mutation M17 makes `waitForFirstFacts` return false in place of `{ refused: true }`. Mutation M18 does the same for `{ stale: true }`. Both stay green. In a live run, either one turns an at-once named end into a 180 s wait.
- The ruling asks that the limit "say what each wait's rows prove". The new waitForFirstFacts row already has `stubFactsPage`, so two more stubs, one with a refusal status and one with a stale consumed reply, would close this cheaply. The alternative is to say plainly that these two branches of the live wait are reached by no row.

## Nitpicks

**N1.** The `waitForFirstFacts` docblock says "the cell's fault paragraph and the status line carry page.html's volumeTrap sentence, and either means the worker is gone". Both waits read only `.fault` nodes. The status line, set through `volumeSentence`, is never read. Name the fault paragraph alone.

**N2.** `tools/bench/src/runners/viewer_slab_step.mjs` lines 10 and 11 still say the self test "proves one serial slab step at the held thickness reaches its matching slabFacts reply". On tier C it now reports the does-not-apply outcome instead. That is the only result this host produces.

**N3.** Mutation M16 drops the hook's recorded `name` (`name: null`) and the bench suite stays green. The tier C outcome reads that field, so the self test would throw the commit failure in place of the named outcome. That fails safe. No hook row asserts the field, however, and the hook's comment says the outcome "reads the name off this record".

## Checked and found correct

- **D1.** more.html's tiers paragraph says "a named divergence, not yet measured by the oracle". "Measured" and the D14 citation are gone from the slab text. The 5.8.2 mapping is real: `tools/oracle/node_modules/@cornerstonejs/core` is version 5.8.2, and `planarVolumeSliceBlendMode.js` maps `COMPOSITE` with `AVERAGE_INTENSITY_BLEND` to `SlabTypes.MEAN`. No other slab text in README, use.html or docs/lld claims a measurement.
- **S2 (pass 1).** The matrix row, the TOC mark and the section status are all Partial, and each gives the DICOMweb phase 2 reason, matching MPR.
- **Nitpicks (pass 1).**
  - "At every thickness above 0" is in place.
  - The maximum is "computed by the worker on every read", with the cell keeping the latest reply's number.
  - The refusal's maximum and drawn record are scoped to a resolved frame with a slab held.
  - The `Volume` import is gone.
  - The five-sample comment now says what it pins.
- **Precondition, driven.**
  - I moved `packages/core/dist` aside and ran the plane_step self test.
  - It exited 1 in 0 s with "the volume worker's core module bulk.js is not on disk. Run npm run build --workspace @ocelli/core in the repository".
  - I restored dist and compared it against the shasum list taken before: identical.
  - `VOLUME_WORKER_CORE_MODULES` matches the worker's five `/lib/ocelli-core/` URLs, volume-worker.js:196-200.
- **Mutations that went red, each restored by `git checkout` of that file:**

  | Mutation | Row that went red |
  |---|---|
  | M1, commit's ok check dropped | the commit pairing row |
  | M2, commit waits on a plane post | the commit pairing row |
  | M3, commit's stale branch removed | the refusal and stale row |
  | M4, commit's trap branch removed | the commit trap row |
  | M5, waitForFirstFacts' trap branch removed | the first facts trap row |
  | M8, slab run audits plane posts | the tier and route row |
  | M9, slab run steps plane | the tier and route row |
  | M10, outcome's tier check dropped | the tier C outcome row |
  | M11, outcome's name check dropped | the tier C outcome row |
  | M12, core module loop emptied | the precondition row |
  | M13, one core module removed from the list | the precondition row |
  | M14, commit hands `null` in place of the ended event | the refusal and stale row |

- **Tier C outcome, driven.**
  - The slab_step self test exited 0 in 1 s with `applies: false`, `outcome: "does not apply on tier C"`, `refusal: "tier-c-unavailable"` and tier C. It carried no `step_ms` and no figure, and nothing was written.
  - The outcome is honest. It is produced only when the tier reads C and a status named `tier-c-unavailable` was recorded. The worker's `replyRefusal` sets `name` from `refusalName`, volume-worker.js:647-652. It never reports a figure or a step. Any other failure rethrows, but see S2: that rethrow is unpinned.
- **The plane_step self test passes**: tier C, 129.8, 67.7 and 67.8 ms, 0 refusals, 0 stale. F-203's and F-252's rows are green inside the bench suite.
- **Guard catalogue.** The three new claims match the thrown strings. `--check-runbook` exits 0, and the census shows 0 watched by nothing.
- **No figure, baseline or ledger written.** The tree is clean apart from the pre-existing untracked .venv and node_modules. There is no target/ at the worktree root, and no viewer was left running.

## Commands (CARGO_TARGET_DIR=ocelli-wt/target-f253s6, NODE_OPTIONS unset, bounded by with-timeout.sh 900)

| Command | Exit |
|---|---|
| `bin/ocelli.sh wasm` / `wasm-decode` / `wasm-volume` | 0 / 0 / 0 |
| `npm run build --workspace @ocelli/core` | 0 |
| `cargo build --release -p ocelli-folder-viewer` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `bin/ocelli.sh gate bench` | 0 |
| `npm test` in tools/bench (548 tests, 542 pass, 6 skipped) | 0 |
| `python3 scripts/bench_check.py` | 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` (196 passed) | 0 |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| `python3 scripts/guard_census.py` / `--check-runbook` | 0 / 0 |
| plane_step self test with core dist moved aside | 1, at once, named |
| plane_step self test | 0 |
| slab_step self test | 0, the named tier C outcome |
