F-203 slice E pass 4: 2 defects, 1 smell, 2 nitpicks.

Verdict: not clean.

Reviewed commits 15ba13ad and 97fd52fd in `ocelli-wt/f203e` (`git diff 15ba13ad^ 97fd52fd`), and the slice as a whole, against the lead rulings after pass 3 at `.claude/plans/F-203-design.md:2114-2120`. Nothing in the tree was changed except this report. Nine mutations were applied to `tools/bench/src/viewer_mpr_work.mjs`, each restored with `git checkout` of that file, and `git status` shows only the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` exists at the worktree root. No `ocelli-mpr-*` directory is left in `$TMPDIR` (see N1 for the one a red mutation run left, which this review removed by its exact name).

## Pass 3 findings, closure

| Pass 3 | State | Evidence |
|---|---|---|
| D1 early-end messages | partly closed, see D1 and D2 | `firstPlaneFailureOf` (`viewer_mpr_work.mjs:503`) is right on every shape driven. `stepFailureOf` (`:519`) gives true counts for the unclosed window and the foreign-id refusal, but its reason never names the cause for those shapes, and a stale reply outside a window is still counted as zero |
| D2 partial directory | closed | `ensureMprWorkload` is called inside `withRun`'s outer `try` and its own `catch` removes `dir` and rethrows. Mutation M4 (drop that `rm`) goes red |
| S1 budget through `ensureMprWorkload` | closed | The row passes an over-budget `bytes` with recording makers and asserts no directory and no write. M5 (delete the call) and M6 (move it after `makeDir`) both go red |
| N1 `tierMismatches` | closed | Dropped from the return and from the tests. The doc comment says the reader's count is the figure's invalid-sample count, which `figureFromSamples` reports |
| N2 budget boundary | closed | `doesNotThrow` at exactly `VOLUME_RESIDENCY_BYTES`. M7 (`>` to `>=`) goes red |
| Pass 2 S5 | not a finding | Closes at the slice D merge |

## Defects

**D1. `stepFailureOf` never names the cause when no invalid sample exists, which is every unclosed window, so the ruling's "names the cause, refusal or stale reply" does not hold for a step.**
- `viewer_mpr_work.mjs:522` falls back to "no step sample was classified" whenever `samples` holds no invalid sample. An unclosed window produces no sample at all, so both shapes the ruling names give that reason. Driven in node:
  - `[plane id 5, consumed ok true consumed false id 5]` gives "the step's sample is invalid: no step sample was classified, 0 refusals and 1 stale replies".
  - `[plane id 5, status ok false id 6]` gives "... no step sample was classified, 1 refusals and 0 stale replies".
  - `[plane id 5, consumed ok true consumed true id 5, status ok false id 9]` gives "... no step sample was classified, 1 refusals ..." although one valid sample was classified, so the reason is false outright.
- The first plane's builder names the cause in its reason ("the span carries a stale reply"), and the step's carries it only as a number at the end of a sentence whose reason says something else. The guard text added at `catalogue.py:19145-19147` and mirrored at `guard-verification.md:956`, "an early end ... of a step whose cause and counts the pure failure builders name", is therefore false for the step.
- The new step rows (`viewer_mpr_work_test.mjs:375`, `:391`) assert only `/^the step's sample is invalid:/` and the counts, never the reason, which is why this passed. The ruling asked the rows to "assert the message".
- Fix. When no invalid sample exists, derive the reason from the counts, for example "the step window never closed and carries a stale reply" when `counts.stale > 0`, "... carries a refusal status" when `counts.refusals > 0`, keeping "no step sample was classified" only when both are zero. Assert the full reason in both rows, and add a row for a same-id refusal through `stepFailureOf` so the closed-window refusal shape the ruling lists is pinned on the builder too.

**D2. A stale reply outside a window ends the step wait and is counted as zero, so the message reports "0 refusals and 0 stale replies" for the exact event that ended the wait.**
- The wait in `takeStep` (`viewer_mpr_work.mjs:346-353`) ends on any refusal or stale reply after `baseline`, before it looks for the post, and it checks both before the matching consumed reply. `stepSamplesOf` counts a refusal outside a window (`:462-468`) but drops a stale reply there, and counts a stale reply only inside an open or closing window. The wait and the classifier therefore disagree on scope.
- Driven in node:
  - A stale reply after `baseline` but before the plane post, `[consumed ok true consumed false id 4]` or `[that, plane id 5]`, gives "no step sample was classified, 0 refusals and 0 stale replies".
  - A stale reply arriving after the step's matching reply in the same poll, `[plane id 5, consumed true id 5, consumed false id 4]`, makes the wait throw (stale is checked first) and gives "no step sample was classified, 0 refusals and 0 stale replies", although the step completed.
- Failure scenario. A previous step whose page posted twice (the `unmatchedPosts` case) leaves a late reply that the page discards as stale just after the next `baseline`. The run stops with a message claiming no stale reply and no refusal, the one diagnostic the pass 2 and pass 3 rulings exist for.
- Fix. In the `post === null` branch of `stepSamplesOf`, count a stale reply beside the refusal it already counts, so the classifier sees every event the wait ends on. Or narrow the wait to the events from the post onwards and test consumed before stale, so a completed step is returned. Either way, add unit rows for a stale reply before the post and after a closed window, asserting the reason and the count, and confirm deleting the new count goes red.

## Smells

**S1. The withRun row (`viewer_mpr_work_test.mjs:93-104`) proves order by text position, not behaviour.** It takes the first `"try {"` after `async function withRun` and asserts `"await ensureMprWorkload()"` comes after it. Mutation M8, moving the call back before the `try`, does go red. But a later change that adds any earlier `try`, around `ensureVolumeGlueBuilt` for example, and moves the workload back outside the outer `try` stays green, and the test cannot see whether the `finally` removes the directory. Fix: give `withRun` injectable makers in the shape `ensureMprWorkload` now has, or export it with its acquisitions injectable, and drive a failing `startViewer` asserting the workload directory is gone.

## Nitpicks

**N1. The partial-directory row leaks a directory on its own red path.** `viewer_mpr_work_test.mjs:128` asserts removal but nothing cleans `made[0]` when the assertion fails. Mutation M4 left `$TMPDIR/ocelli-mpr-pO3Oqs` with four slices, which this review removed by name. Add a `finally` that runs `rm(made[0], { recursive: true, force: true })` when `made` is non-empty.

**N2. `volumeBytes` reports the injected size, not the series written.** `viewer_mpr_work.mjs:229` returns `bytes`, so a caller passing `bytes` under the budget gets a descriptor claiming a size the 128 written slices do not have. Only the test passes it today. Return `MPR_VOLUME_BYTES` and keep `bytes` for the refusal alone, or name the option for what it is, the size checked against the budget.

## Mutations

| Mutation | Result |
|---|---|
| M1, unclosed window stale count removed | 1 red, restored |
| M2, unclosed window refusal count removed | 1 red, restored |
| M3, `firstPlaneSampleOf` "consumed no facts reply" moved back before refusals | 2 red, restored |
| M4, `rm` in `ensureMprWorkload`'s catch removed | 1 red, restored, N1 |
| M5, budget call removed from `ensureMprWorkload` | 1 red, restored |
| M6, budget call moved after `makeDir` | 1 red, restored |
| M7, budget `>` to `>=` | 1 red, restored |
| M8, `ensureMprWorkload` moved before `withRun`'s `try` | 1 red, restored |
| M9, counts dropped from `firstPlaneFailureOf`'s message | 2 red, restored |

## The rest, checked true

- `firstPlaneFailureOf` on refusal only, stale only, both, refusal before a later consumed reply and stale before the stage post names the right cause and true counts. With no stage post it says so and still carries the counts, which is a true precondition failure.
- The catalogue's two fallback-identity claims (`js-throw #1`, `#2`) match the census, which reports 0 watched by nothing, and the runbook row and limit mirror the catalogue.
- `docs/lld/benchmarks.md:701-725`, the two subjects' definitions in `tools/bench/subjects.json:263`, `:275`, `docs/lld/volumes.md` and `more.html` are unchanged by these commits and still true, apart from the step counting D2 makes false in one shape.

## Commands

| Command | Result |
|---|---|
| `(cd tools/bench && env -u NODE_OPTIONS npm test)` | 480 tests, 474 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2136 files |
| `env -u NODE_OPTIONS npm run lint` | exit 0 |
| `viewer_mpr_first_plane.mjs` self test, `with-timeout.sh 600`, `CARGO_TARGET_DIR=…/target-f203e` | exit 0, 336.9 ms, tier C, 0 refusals, 0 stale, no workload left |
| `viewer_mpr_plane_step.mjs` self test, same | exit 0, 135.2, 75.2, 74.4 ms, tier C, no workload left |
| node, both builders on 17 event shapes | the outputs quoted in D1 and D2 |
