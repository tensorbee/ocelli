F-203 slice E pass 6: 0 defects, 0 smells, 2 nitpicks.

Verdict: clean.

Reviewed commit 5512e05f in `ocelli-wt/f203e` (`git diff 5512e05f^ 5512e05f`) against the lead rulings after pass 5 at `.claude/plans/F-203-design.md:2128-2132`. Then the recorded path of both runners was run end to end through `tools/bench/run.mjs` into a scratch output directory. Nothing in the tree was changed except this report. Six mutations were applied to `tools/bench/src/viewer_mpr_work.mjs`, each restored with `git checkout` of that file only. `git status` shows only the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were there before. No `ocelli-mpr-*` directory is in `$TMPDIR`, `git diff ci/bench-baseline.json` is empty, its SHA-1 is the same before and after the recorded run, and no `target/` exists at the worktree root.

## Pass 5 findings, closure

| Pass 5 | State | Evidence |
|---|---|---|
| D1 recorded plane-step run throws | closed | `planeStepDetailOf` (`viewer_mpr_work.mjs:620-636`) sums `pageResults[].counts`, and `runPlaneStep` calls it at `:734`. `firstPlaneDetailOf` (`:596-611`) keeps the sample sum, which is right because first-plane samples carry `counts`. Both are pure with unit rows. M3 (restore the `sample.counts` reduce in the step builder) turns the step-detail row red, and M5 (re-inline a reduce in `runPlaneStep`) turns the source row red. The guard limit at `scripts/guards/catalogue.py:19184-19196` and the runbook at `docs/runbooks/guard-verification.md:1074` say the recorded runs' browser half is reached only by the batch. The recorded run below proves the fix live |
| S1 `takeStep` hand-off unguarded | closed | The stub-page row drives `takeStep` with `evaluate`, `keyboard.press` and `waitForFunction` running the real callbacks against a stand-in window. M2 (drop `outcome.ended` at `:370`) turns exactly that row red. The limit sentence now names the step-wait row and what it pins, which is true |
| N1 fallback reason | closed | `:542` reads "the step wait ended on no event". M1 (restore the old string) turns its row red |

## The recorded path, traced and run

`run.mjs` `main` resolves the positional subject ids through `resolveRun`'s `only` filter. `runSubjects` imports each runner and calls `run({ outDir, build })`, with no `selfTest`, so each runner reaches `runFirstPlane` or `runPlaneStep` through `withRun`. `subjectState` then turns `value` and `detail` into the `measured` entry, and `main` writes `run.json` to `--out`. It writes `ci/bench-baseline.json` only under `--accept`, which was not passed.

Run: `with-timeout.sh 600 env -u NODE_OPTIONS node tools/bench/run.mjs viewer.mpr_first_plane viewer.mpr_plane_step --out <scratch>/review-203e-p6/out`, with `CARGO_TARGET_DIR=…/target-f203e`. Exit 0, "2 measured, 0 unavailable".

| Subject | State | Value | Detail |
|---|---|---|---|
| `viewer.mpr_first_plane` | measured | 307.2 ms | profile release, pages 5, 5 samples, refusals 0, stale 0, tier C, workload 128 x 256 x 256, 16,777,216 bytes |
| `viewer.mpr_plane_step` | measured | 69.55 ms | profile release, pages 5, steps_per_page 12, 60 samples, refusals 0, stale 0, tier C, same workload |

The two recorded runs complete and write a well-formed sample record on this host. That record stays in the scratch directory and is not a baseline.

## Nitpicks

**N1. The step-detail row uses equal `pages` and `stepsPerPage`, so it cannot tell the two fields apart.**
- `tools/bench/tests/viewer_mpr_work_test.mjs`, the `planeStepDetailOf` row passes `pages: 2, stepsPerPage: 2`. M6, `steps_per_page: pages` in `planeStepDetailOf`, leaves all 35 rows green. The row also builds 3 samples, while a recorded run of that shape would hold 4.
- Scenario. A later edit swaps the two fields in the builder. The recorded detail then states the wrong step count for every row, and no test notices.
- Fix. Use distinct values, for example `pages: 2, stepsPerPage: 3`, with sample counts that match.

**N2. `arrivals` in `runPlaneStep` is written and never read.**
- `viewer_mpr_work.mjs:705-707` pushes each `takeStep` result into `arrivals`. The samples come from the audited events at `:709`, which is the right source, so the array is dead.
- Scenario. A reader takes `arrivals` for the figure's source, or a later change reads it and gets a second span that is not audited.
- Fix. Call `await takeStep(page)` without collecting it, as the self test does at `:788`.

## Mutations

| Mutation | Result |
|---|---|
| M1, fallback back to "no step sample was classified" | 1 red, the fallback row |
| M2, `outcome.ended` dropped at the `stepFailureOf` call | 1 red, the `takeStep` stub row |
| M3, step builder sums `run.samples[].counts.refusals` | 1 red, the step-detail row |
| M4, first-plane builder's `stale` sums `counts.refusals` | 1 red, the first-plane detail row |
| M5, `runPlaneStep` re-inlines a counts reduce | 1 red, the source row |
| M6, `steps_per_page: pages` | 0 red, N1 |

## The rest of the slice, checked true

- `tools/bench/subjects.json` for both subjects and `docs/lld/benchmarks.md:701-725` match amendment step 8 and the tier ruling. With D1 closed, "the runner counts them" holds for the recorded detail as well as for the early-end messages.
- The `bench.viewer-mpr-work` guard's limit sentence is now true clause by clause. The step wait is the only live wait driven by a stub. The first-plane wait passes no ending event, so its pure builder rows cover what it throws.
- `run.mjs` keeps only `instrument.chromium` from a runner. The record's tier is in each subject's `detail.tier`, which is the same as every other browser subject and outside this slice.

## Commands

| Command | Result |
|---|---|
| `(cd tools/bench && env -u NODE_OPTIONS npm test)` | 488 tests, 482 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2138 files |
| `env -u NODE_OPTIONS npm run lint` | exit 0 |
| `viewer_mpr_first_plane.mjs` self test, `with-timeout.sh 600` | exit 0, 340.4 ms, tier C, 0 refusals, 0 stale |
| `viewer_mpr_plane_step.mjs` self test, same | exit 0, steps 130.5, 70.2 and 72.3 ms, tier C, 0 refusals, 0 stale |
| `run.mjs` recorded path, both subjects, scratch `--out` | exit 0, both measured, table above |
| `ls -d $TMPDIR/ocelli-mpr-*`, `git diff ci/bench-baseline.json` | none, empty |
