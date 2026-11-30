F-203 slice E pass 3: 2 defects, 1 smell, 2 nitpicks.

Verdict: not clean.

Reviewed commit 37ae45f6 in `ocelli-wt/f203e`, branch work/f-203-e-glm-s49, and the slice as a whole against `4b1f6bc0`. The governing text is the lead amendment at `.claude/plans/F-203-design.md:2070` and the lead rulings after pass 2 at `:2104-2112`. Nothing in the tree was changed except this report. Five mutations were applied to `tools/bench/src/viewer_mpr_work.mjs`, each restored with `git checkout` of that file, and `git status` shows only the untracked `.venv` and `node_modules` that were already there. No `target/` exists at the worktree root.

## Pass 2 findings, closure

| Pass 2 | State | Evidence |
|---|---|---|
| D1 tier | closed | `samplesOfRunTier` (`viewer_mpr_work.mjs:477-490`) takes the first sample's tier, invalidates a differing one with a named reason and leaves an already invalid sample alone. `detail.tier` and `instrument: { chromium, tier }` are scalars at `:563`, `:571`, `:626`, `:634`, `:659`, `:666`, `:703`, `:710`, the shape `browser_session.mjs:202-203` uses. `run.mjs:324-327` reads only `instrument.chromium` and keeps `detail`, so the tier reaches the record through `detail`. The rows, notes and `benchmarks.md:717-722` say a headless run fills only C. Both self tests here reported tier C |
| D2 budget | closed in the module, see S1 for its proof | `refuseOverResidencyBudget` (`:203-210`) is called first in `ensureMprWorkload` (`:194`), before `mkdtemp`. Its message is the `claims` regex at `catalogue.py:19162-19163` |
| S1 live counting | open, see D1 | Both waits now end at once on a refusal or a stale discard, but the message they throw misnames or miscounts the cause |
| S2 withRun | partly closed, see D2 | The viewer and the browser are released on every path after they exist. The series is still created outside every `try` |
| S3 hook test | closed | Mutation M1 below goes red |
| S4 budget from source | closed | The test parses `crates/ocelli-wasm/src/volume.rs:98`, `256 * 1024 * 1024`, and mutation M5 goes red. The ruling names `crates/ocelli-volume/src/volume.rs`, which is not where the constant lives, and the test reads the right file |
| S5 oblique labels | not a finding here | Closes when slice D merges |
| N1 imports | closed | Imports at `:15-33`, before `withRun` |
| N2 more.html | closed | `more.html:359` ends "because the remote route is phase 2" |
| N3 claims driven | closed | A `limit` is added, and the generator's two refusals are driven at `viewer_mpr_work_test.mjs:86-97` |

## Defects

**D1. A live early end names the wrong cause or reports a false zero count, so S1's "a live run counts them" does not hold.**
- First plane. `waitForFirstFacts` (`viewer_mpr_work.mjs:305-309`) hands the events to `firstPlaneSampleOf`, whose checks run stage, then consumed, then refusals, then stale (`:397-408`). An early end happens precisely because no consumed reply has arrived, so the reason is always "the page consumed no facts reply". Measured in node: events `[stage out, status in ok false]` give `reason: "the page consumed no facts reply"` with `refusals: 1`, and `[stage out, consumed ok true consumed false]` give the same reason with `stale: 1`. The thrown message carries only the reason, so a refused route and a stale discard both read "the first plane never completed: the page consumed no facts reply", with no count. The comment at `:306-307`, "the classifier's reason names the failure and its count", is false on both halves.
- Step. `takeStep` (`:350-355`) reports `audited.counts`, but `stepSamplesOf` adds `stale` only inside `close` (`:425-444`), and a stale discard never closes a window, because the matching consumed reply never arrives. Measured in node: `[plane out id 5, consumed ok true consumed false id 5]` gives `samples: []` and `stale: 0`. So the step that ended because of a stale reply throws "the step's sample is invalid: no step sample was classified, 0 refusals and 0 stale replies". A refusal status whose `id` is not the post's is the same: it is pushed into the open window and counted nowhere (`[plane out id 5, status ok false id 6]` gives `refusals: 0`).
- The outcome is right, no figure, but the one diagnostic the ruling asked for is false in the two cases it exists for.
- On the implementer's claim that these branches are proven by the live self tests: they are not. Both self tests run the accepting path only (`first_plane_ms` 339.9 and steps 144.2, 77.1, 75.1 ms on this host, `refusals: 0`, `stale: 0`). Neither enters a refusal or stale branch, so a live self test cannot prove them, and this defect is what that gap let through. The catalogue `limit` (`catalogue.py`, `bench.viewer-mpr-work`) reads as if the live half were proven by them.
- Fix. Move the message into pure functions, for example `firstPlaneFailureOf(events)` and `stepFailureOf(events, baseline)`, called by the two waits. In `firstPlaneSampleOf`, test refusals and stale before "consumed no facts reply". In `stepSamplesOf`, count a stale reply and any refusal inside a window that never closes, at the end of the loop where `unmatchedPosts` is counted. Unit test both functions with the four event shapes above and assert the reason and the counts, so mutating either ordering goes red. Narrow the `limit` to what the self tests actually reach, the accepting path.

**D2. A failure while the series is being written leaks the partial workload directory, and the `withRun` comment says no early failure does.**
- `withRun` calls `ensureMprWorkload()` at `viewer_mpr_work.mjs:46`, outside every `try`. Inside it, `mkdtemp` runs at `:195` and the 128 `writeFile` calls at `:197-205` have no `try` of their own. A write that fails part way, a full disk being the likely case on this host, leaves `ocelli-mpr-*` with up to 127 files and nothing removes it.
- The comment at `:38-42` says "no early failure leaks the workload directory". The ruling S2 says `withRun` creates the series inside its `try`. Neither holds for this path.
- The viewer and browser halves are right by reading: a `startViewer` throw removes the series, and a `launchBrowser` throw stops the viewer and removes the series.
- Fix. In `ensureMprWorkload`, wrap the write loop in a `try` whose `catch` removes `dir` with `rm(dir, { recursive: true, force: true })` and rethrows. Or have `withRun` own `mkdtemp` and pass the directory in, so creation is inside its outer `try`.

## Smells

**S1. Nothing proves `ensureMprWorkload` calls the budget refusal, or calls it before writing.** The ruling asks for "a unit row" that proves the module refuses before it writes a file. The rows at `viewer_mpr_work_test.mjs:77-84` drive `refuseOverResidencyBudget` directly. Mutation M2 deleted the call at `viewer_mpr_work.mjs:194` and the suite stayed 20 pass, 0 fail. Moving the call after `mkdtemp` would also stay green. The `claims` regex still matches the helper's text, so the census cannot notice either.
- Fix. Give `ensureMprWorkload` an injectable size or a `{ bytes, mkdtemp }` option with the real values as defaults, and add a row that passes an over-budget size with a recording `mkdtemp`, asserting the throw and that `mkdtemp` was never called.

## Nitpicks

**N1. `tierMismatches` is computed and never read.** `samplesOfRunTier` returns it (`viewer_mpr_work.mjs:489`), and neither `runFirstPlane` (`:553`) nor `runPlaneStep` (`:615`) uses it. The count does reach the operator, as `figureFromSamples`' "has N invalid samples" (`:502-505`), because every other invalid cause throws earlier. Either drop the field or put it in the detail or the error, so a reader does not assume it is reported.

**N2. The budget boundary is untested.** Mutation M3, `bytes > VOLUME_RESIDENCY_BYTES` to `>=`, stayed green. The worker's own check is `>` (`crates/ocelli-wasm/src/volume.rs:789`), so add `assert.doesNotThrow(() => refuseOverResidencyBudget(VOLUME_RESIDENCY_BYTES))` to pin the agreement.

## The rest, checked true

- **Docs and notes.** `benchmarks.md:701-726` states the events, the step rule, the workload, the validity rule and the headless tier truly, apart from "the runner counts them" in D1. The two rows' definitions and notes say the same, and the test at `viewer_mpr_work_test.mjs:392-399` asserts the new sentences and the absence of "a tier other than the row's". `launchBrowser` (`viewer_work.mjs:547-554`) is headless with no WebGPU switch, which is what the headless sentence rests on.
- **volumes.md:331-335.** `ObliquePlane::pixel_world` is at `crates/ocelli-volume/src/ortho.rs:626` and the probe reads it at `crates/ocelli-wasm/src/volume.rs:2184`.
- **more.html.** Line 166 states the double hold and phase 2, line 357 says phase 2, line 359 now matches. The phase 2 term is the design's own (`F-203-design.md:535`, `:1016`).
- **Waits.** Unwrapping the `JSHandle` with `jsonValue()` fixes a real bug: before this commit `outcome.refused` and `outcome.start` were read off a handle and were always `undefined`. A plane refusal is a `kind: "status", ok: false` reply (`volume-worker.js:520-538`), which the `volumeReply` hook records, and an accepted plane reply always assigns a fresh `vp.mprFacts` object (`page.html:15923`), so the hook's identity comparison is sound.
- **Guard entry.** The claims match the module's messages, the `limit` is mirrored in the runbook, and the census reports 0 watched by nothing.
- **Workload.** No workload directory remained in `$TMPDIR` after either self test.

## Commands

| Command | Result |
|---|---|
| `(cd tools/bench && npm test)` | 473 tests, 467 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2135 files |
| `npx eslint` on the four MPR bench files | exit 0 |
| `viewer_mpr_first_plane.mjs` self test, release, `CARGO_TARGET_DIR=…/target-f203e` | exit 0, 339.9 ms, tier C, 0 refusals, 0 stale |
| `viewer_mpr_plane_step.mjs` self test, same | exit 0, 144.2, 77.1, 75.1 ms, tier C |
| node, the classifiers on refusal-only, stale-only and foreign-id refusal events | D1's outputs above |
| M1, hook `!== before` to `=== before` | 1 red, restored |
| M2, budget call removed from `ensureMprWorkload` | 0 red, restored, S1 |
| M3, budget `>` to `>=` | 0 red, restored, N2 |
| M4, `samplesOfRunTier` `=== tier` to `!== tier` | 1 red, restored |
| M5, JS `VOLUME_RESIDENCY_BYTES` to 268435457 | 1 red, restored |
