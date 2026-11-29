F-203 slice E pass 5: 1 defects, 1 smells, 1 nitpicks.

Verdict: not clean.

Reviewed commit 86bf4fd8 in `ocelli-wt/f203e` (`git diff 86bf4fd8^ 86bf4fd8`) against the lead rulings after pass 4 at `.claude/plans/F-203-design.md:2122-2126`, then the whole slice once more. Nothing in the tree was changed except this report. Six mutations were applied to `tools/bench/src/viewer_mpr_work.mjs`, each restored with `git checkout` of that file. `git status` shows only the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were there before. No `ocelli-mpr-*` directory is in `$TMPDIR` after the runs and no `target/` exists at the worktree root.

## Pass 4 findings, closure

| Pass 4 | State | Evidence |
|---|---|---|
| D1 step reason names the cause | closed | `takeStep` returns the event that ended the wait (`viewer_mpr_work.mjs:351-356`) and passes it at `:370`. `stepFailureOf` names a refusal or a stale reply from it. The four rows assert the full message. M3 (ignore `ended`) turns 4 rows red, M4 (one reason for both kinds) turns 2 red |
| D2 stale reply outside a window | closed | `stepSamplesOf` counts it beside the refusal (`:473-480`). M2 (drop the count) turns the "before the plane post" row red |
| S1 withRun source-order row | closed as ruled | The comment states the ESM limit and where the order is proven |
| N1 partial-directory row leak | closed | `finally` removes `made[0]` |
| N2 `volumeBytes` | closed | Returns `MPR_VOLUME_BYTES`. M5 (back to `bytes`) turns the new row red |
| Pass 2 S5 | not a finding | Closes at the slice D merge |

## Defects

**D1. The recorded `viewer.mpr_plane_step` run throws a TypeError after it computes its figure, so the end-of-sprint batch can never record that subject.**
- `viewer_mpr_work.mjs:705-706` sums `sample.counts.refusals` and `sample.counts.stale` over `run.samples`. Step samples from `stepSamplesOf` carry `start`, `end`, `ms`, `valid` and `reason` and no `counts`, and `samplesOfRunTier` only spreads them. The line is copied from `runFirstPlane` (`:642`), where `firstPlaneSampleOf` does carry `counts`.
- Driven in node, two valid step samples through `samplesOfRunTier` and `figureFromSamples` give the figure 1, and the same reduce then throws "Cannot read properties of undefined (reading 'refusals')". The line runs only after `figureFromSamples` succeeds, so it fails on exactly the run that should record a number.
- Failure scenario. The end-of-sprint batch runs `viewer.mpr_plane_step` and every page succeeds. The runner throws a TypeError instead of returning the figure, so the subject records nothing and the error names neither the subject nor a cause. The self test never reaches this path. It reads `audited.counts` at `:771-772`, which is why both self tests are green and pass 4 did not see it. The guard limit at `scripts/guards/catalogue.py:19184-19191` says the self tests reach "only the accepting path". It does not say that the recorded path, `runFirstPlane` and `runPlaneStep`, is reached by nothing.
- Fix. Sum the per-page `audited.counts` from `pageResults` (`pageResults.reduce((t, r) => t + r.counts.refusals, 0)` and the same for `stale`). Then extract the detail builder of each recorded run as a pure function over samples or page results and give it a unit row, so restoring `sample.counts` goes red. Add one clause to the guard limit saying the recorded runs are reached only by the end-of-sprint batch and their pure halves by these rows.

## Smells

**S1. No row proves that `takeStep` passes the event that ended its wait, so the ruling's "takeStep passes that event to stepFailureOf" is unguarded.**
- M1, which deletes `outcome.ended` from the call at `viewer_mpr_work.mjs:370`, leaves all 30 rows green. With that mutation a live stale reply in an open window throws "no step sample was classified, 0 refusals and 1 stale replies", the false reason pass 4's D1 exists to remove.
- The guard limit at `catalogue.py:19189-19191` says "the refusal and stale branches of a live wait are proven by the pure rows alone". For this handoff they are not.
- `takeStep` takes `page` as a parameter, so it can be driven without a browser. A stub with `evaluate(fn, arg)` and `waitForFunction(fn, arg)` that run `fn` in node against a stand-in `globalThis.window.__mprEvents`, the pattern the `installMprHooks` row already uses, a `keyboard.press` that appends the events, and a handle whose `jsonValue()` returns the result, would let one row assert the thrown message for a stale reply and one for a refusal. `waitForFirstFacts` can take the same stub.

## Nitpicks

**N1. `stepFailureOf`'s fallback reason is false when a valid sample exists.** `viewer_mpr_work.mjs:542` gives "no step sample was classified" for `[plane 5, consumed true 5]` with no `ended`, although one valid sample was classified. `takeStep` cannot reach this, because a wait with no event ends in Playwright's timeout error and never calls the builder. So the fallback is dead code that states something untrue. Say "the step wait ended on no event", or drop the fallback and require `ended`.

## Shapes driven in node

| Events after `baseline`, `ended` | Counts | Message reason |
|---|---|---|
| closed window with a stale reply, then an open one with a stale reply, the first stale | refusals 0, stale 2, unmatched 1 | ended on a stale reply |
| one open window with a stale reply and a refusal of another id, the refusal | 1, 1, 1 | ended on a refusal status |
| stale reply then same-id refusal closing the window, the stale | 1, 1, 0 | ended on a stale reply, which is right when the poll ran between the two |
| stale reply at exactly index `baseline`, then a post, the stale | 0, 1, 1 | ended on a stale reply. `slice(baseline)` includes it in the wait and the classifier alike |
| stale reply at `baseline - 1`, then a completed step | 0, 0, 0 | excluded from both, as it should be |
| refusal before the post, stale reply after it, the refusal | 1, 1, 1 | ended on a refusal status |

Every shape counts the event that ended the wait. The wait's predicates at `:351-356` match the classifier's at `:473-480` and `:494-498`.

## Mutations

| Mutation | Result |
|---|---|
| M1, `outcome.ended` dropped from the `stepFailureOf` call | 30 green, S1 |
| M2, outside-window stale count removed | 1 red, restored |
| M3, `ended` ignored in `stepFailureOf` | 4 red, restored |
| M4, refusal reason replaced by the stale one | 2 red, restored |
| M5, `volumeBytes` back to `bytes` | 1 red, restored |
| M6, `runPlaneStep`'s detail reduce replaced | no row reaches it, D1 |

## The rest of the slice, checked true

- The two subjects in `tools/bench/subjects.json`, their definitions, notes, dimensions and tiers match amendment step 8 and the pass 2 D1 tier ruling. `docs/lld/benchmarks.md:701-725` says the same thing. Because of D1, the step subject's "the runner counts them" holds today only for the early-end messages.
- The `bench.viewer-mpr-work` guard's claims match the census, which reports 0 watched by nothing. The two fallback-identity ordinals still hold after the edit, and the runbook check passes. Apart from the limit sentence S1 and D1 name, the refusals text is true.
- `docs/lld/volumes.md`'s `pixel_world` paragraph and `more.html`'s MPR table row and section are unchanged by this round and still true.

## Commands

| Command | Result |
|---|---|
| `(cd tools/bench && env -u NODE_OPTIONS npm test)` | 483 tests, 477 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2137 files |
| `env -u NODE_OPTIONS npm run lint` | exit 0 |
| `viewer_mpr_first_plane.mjs` self test, `with-timeout.sh 600`, `CARGO_TARGET_DIR=…/target-f203e` | exit 0, 324.5 ms, tier C, 0 refusals, 0 stale |
| `viewer_mpr_plane_step.mjs` self test, same | exit 0, tier C, 0 refusals, 0 stale |
| `ls -d $TMPDIR/ocelli-mpr-*` after both | none |
