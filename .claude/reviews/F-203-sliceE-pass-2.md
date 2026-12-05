F-203 slice E pass 2: 2 defects, 5 smells, 3 nitpicks.

Verdict: not clean.

Reviewed commit 56f1ea71 in `ocelli-wt/f203e`, branch work/f-203-e-glm-s49. Its parent 4b1f6bc0 is the merge of sprint/s49, so `git diff 56f1ea71^ 56f1ea71` is the slice's own change and nothing else. The governing text is the lead amendment to Approach step 8 at `.claude/plans/F-203-design.md:2070-2102`, with the extract `.claude/scratch/F-203-sliceE-extract.md`. Nothing in the tree was changed except this report. One mutation was applied to `tools/bench/src/viewer_mpr_work.mjs` and restored with `git checkout` of that file, and `git status` shows only the untracked `.venv` and `node_modules` that were already there.

## Pass 1 findings, closure

| Pass 1 | State | Evidence |
|---|---|---|
| D1 workload | closed | 128 by 256 by 256 by 2 is 16,777,216 bytes against `VOLUME_RESIDENCY_BYTES` 268,435,456 (`crates/ocelli-wasm/src/volume.rs:98`). `geometricCtPart10` writes (0020,0032), (0020,0037), (0020,0052) and (0028,0030) in ascending order. Both self tests reached a consumed facts reply on this host (below) |
| D2 events | closed | The first `stage` post is synchronous inside `volumeSetMode` then `volumePrepareCell` (`page.html:15534`, `15629-15694`), before `ensureInstance` imports the glue (`volume-worker.js:369-393`). The end is the page's own `volumePlaneReply` consuming a `facts` reply (`page.html:15917-15931`) |
| D3 runners | closed | F-203 is `in-progress` at `docs/sprints/BACKLOG.md:432`, both runners exist, `bench_check.py` is OK |
| D4 volumes.md | closed | `docs/lld/volumes.md:331-335` names `ObliquePlane::pixel_world(column, row)` (`crates/ocelli-volume/src/ortho.rs:626`), read by the probe at `volume.rs:2184`. Last updated bumped |
| S1 tier dimension | closed in the row, open in the runner, see D1 | |
| S2 sample validity | stated, partly implemented, see D1 and S1 | |
| S3 ledger status in prose | closed | Both notes and `benchmarks.md` dropped "pending", and the test at `viewer_mpr_work_test.mjs:290` asserts it |
| S4 oblique angle hidden | open in this tree, see S5 | |
| N1 phase 2 | closed for `more.html:166` and `:357`, residue N2 | |
| N2 double hold in the row | closed | `more.html:166` now states it |

No figure was recorded: `ci/bench-baseline.json` is untouched by the commit and carries no MPR subject.

## Defects

**D1. The tier half of sample validity is claimed and not implemented.** `tools/bench/subjects.json:263` and `:275`, and `docs/lld/benchmarks.md:716-720`, say a sample is valid only "on the tier the row names" and that "a tier other than the row's" invalidates it "and the runner counts them".
- The runner has no row tier to compare against. `run.mjs:318-321` passes only `outDir` and `build`, and neither `measureMprFirstPlane` nor `measureMprPlaneStep` takes a requested tier.
- No tier mismatch is counted. `runFirstPlane` (`viewer_mpr_work.mjs:479-481`) and `runPlaneStep` (`:540-542`) throw when the pages disagree with each other, after every page ran, and the detail block has no tier count.
- The figure names no tier. `detail.tier_observed` is an array, and `instrument` carries only `chromium`. `browser_session.mjs:202-203`, the precedent for the tier rows, records a scalar `tier` in both. A tier C figure and a later tier B figure on one host class would land in the same baseline cell, which is the S1 smell pass 1 routed through the amendment, still open in the record.
- Measured: both self tests on this host reported `"tier_observed": "C"`, because `launchBrowser` (`viewer_work.mjs:547-553`) is headless with no WebGPU switch. So the A and B cells of a row that declares A, B and C are unreachable by this runner, and nothing says so.
- Fix. Take the tier the run records as an input, defaulting to the tier the launch can reach. Count each page whose `observeTier` differs as an invalid sample in a `tier_mismatch` count. Record a scalar `detail.tier` and `instrument.tier` the way `browser_session.mjs` does. Either way, state in each row's note which tiers this runner's launch can reach, so A and B are named as unmeasured rather than implied.

**D2. The new guard entry claims a refusal the module does not have.** `scripts/guards/catalogue.py:19149-19150`, the `refuses` text of `bench.viewer-mpr-work`, ends "and a workload series the residency budget cannot hold".
- `viewer_mpr_work.mjs` has no such refusal. Its sixteen `throw` sites are listed by `grep -n throw`, and none compares `MPR_VOLUME_BYTES` with `VOLUME_RESIDENCY_BYTES`. The only comparison is an assertion in the test (`viewer_mpr_work_test.mjs:57`). The `claims` tuple has no matching string either, so the census cannot notice.
- Fix. Either delete the phrase, or add the refusal to `ensureMprWorkload`, a throw when the assembled bytes exceed the budget, with its sentence in `claims` and a test that drives it.

## Smells

**S1. A stale discard or a refusal ends a live run as a timeout, not as a counted invalid sample.**
- `takeStep` (`viewer_mpr_work.mjs:289-301`) waits only for a consumed reply with the post's id. If the page discards that reply as stale (`page.html:15918-15921`), nothing further arrives and the wait fails after 60 s as a Playwright `TimeoutError`. `waitForFirstFacts` (`:263-272`) does the same after 180 s.
- A refusal throws before `firstPlaneSampleOf` or `stepSamplesOf` sees the events, so the `refusals` and `stale` fields in the detail block are 0 whenever they are reported at all. The counting exists only in the pure functions.
- The outcome, no figure, is right. The "counts them" sentence holds only for the unit tests.
- Fix. End each wait on a consumed event with `consumed: false` and on a refusal, return the events, and let the pure function classify and count them in the thrown error's message.

**S2. An early failure leaks the workload and the viewer.** `withRun` (`viewer_mpr_work.mjs:25-41`) creates the 128-file directory and starts the viewer before its `try`. If `startViewer` or `launchBrowser` throws, the directory stays, and after a `launchBrowser` failure the viewer process stays too.
- Two 128-file `ocelli-mpr-*` directories from 14:47 and 14:48 remain in `$TMPDIR`. This review's two runs at 15:0x removed theirs, so those two came from earlier runs, an early failure or an interrupted run. They are not this review's and were left in place.
- Fix. Nest each acquisition in its own `try` and `finally`, in reverse order of release.

**S3. The hook that classifies consumed against stale is untested.** `installMprHooks` (`viewer_mpr_work.mjs:229-240`) decides `consumed` by whether `vp.mprFacts` changed. The test (`viewer_mpr_work_test.mjs:254-260`) matches only the function's source text.
- Mutation run: `vp.mprFacts !== before` changed to `=== before`, then `node --test tests/viewer_mpr_work_test.mjs`, gave 16 pass and 0 fail. Restored with `git checkout`. Under that mutation every accepted reply reads as stale and every live run hangs to its timeout, and the floor stays green.
- The other mutation, dropping `event.id === post.id` from `stepSamplesOf`'s close test, went red as it should.
- Fix. Call `installMprHooks` in node against a stand-in `globalThis.window` holding three recording functions. Assert that an accepted reply records `consumed: true`, a left-generation reply records `consumed: false`, and a status with `ok: false` is recorded with its id.

**S4. The residency constant is checked against itself.** `VOLUME_RESIDENCY_BYTES` is a literal at `viewer_mpr_work.mjs:65`, and the test asserts it equals the same literal (`viewer_mpr_work_test.mjs:56`). If `crates/ocelli-wasm/src/volume.rs:98` changes, nothing goes red, and the "well inside" claim in the rows and notes stops being checked.
- Fix. Have the test read `volume.rs`, parse the `VOLUME_RESIDENCY_BYTES` expression and compare it with the JS constant. That is the shape a prose number beside its source needs.

**S5. Pass 1 S4 is still open in this tree.** `page.html:1032-1033` keep `hidden` on the `.mpr-angle` labels, and `page.html:16054-16055` toggles only the inputs, so Oblique's angle inputs cannot be shown. `more.html:359`'s "where Oblique shows two angle inputs" and the row at `more.html:166` depend on that.
- The fix exists on f203c at 3e84d09c (its `page.html:16054-16061` toggles the labels), and `git merge-base --is-ancestor 3e84d09c HEAD` says it is not in this branch.
- It closes when that slice integrates. Slice E's docs should be re-read against the integrated tree.

## Nitpicks

**N1. Imports in the middle of the module.** `viewer_mpr_work.mjs:43-56` imports from `./paths.mjs` and `./viewer_work.mjs` after `withRun` is defined. ES imports are hoisted, so it works, but it reads as if the order mattered. Move them up beside the node imports at `:15-18`.

**N2. `more.html:359` still ends "because the remote route is not available yet".** The status line two lines above now says phase 2. Say "because the remote route is phase 2" so the section uses one term.

**N3. The covered_by test does not drive most of the entry's claims.** Of the sixteen `claims` in `bench.viewer-mpr-work`, the test drives two, through `figureFromSamples`. `geometricCtPart10`'s two refusals are pure and cheap to drive, and nothing calls them with a bad index or a short block. The page-side claims need a browser, which is the `bench.viewer-work` precedent, but a `limit` saying so would match the catalogue's other entries.

## The rest, checked true

- **Workload.** The UIDs `2.25.2169000103${index}` are distinct, since a fixed prefix plus a decimal index without padding is injective. Positions run 0 to 127 mm at 1 mm, in-plane spacing is 0.5 mm, and there is one series and one Frame of Reference UID. The series is generated in `mkdtemp` and removed in `finally`, and no workload bytes are tracked.
- **Hooks reach the route.** `page.html:1214` is a classic `<script>`, so `volumeSend`, `volumeReply` and `volumePlaneReply` are writable global-object properties. Every caller reaches them by name: `volumeWorker.onmessage` at `:16079` and the plane continuation at `:15907`. The drain `status` the flush posts each frame is never answered with a status (`runStatus`, `volume-worker.js:507-515`), so it cannot be miscounted as a refusal.
- **Step.** ArrowDown goes through `showIndex` (`page.html:12413-12416`, `6580-6628`), which sets `mprPlaneDirty` and posts one `plane` on the next frame. `typingTarget` excludes the case where focus sits on the select, and the runner never focuses it. The axial start index is `floor(128 / 2)`, so 12 steps end at 76, inside the extent. Serial issue plus the `unmatchedPosts` refusal keep any coalescing out of a sample.
- **Tier read.** `observeTier` imports the same `GLUE_URL` the worker used (`volume-worker.js:155`). The repeated `default()` returns the existing instance, and `resolvedTier` returns the stored label (`canvas.rs:1110-1120`).
- **Live self tests.** `node src/runners/viewer_mpr_first_plane.mjs` gave `first_plane_ms` 326, tier C, 0 refusals and 0 stale. `node src/runners/viewer_mpr_plane_step.mjs` gave three steps of 142.8, 75 and 74.1 ms, tier C. Both used the release build and are proof runs, not figures.
- **`bin/ocelli.sh` and `tools/bench/package.json`** each add `viewer_mpr_work_test.mjs` to the bench suite list, which is needed because both lists are explicit. **`eslint.config.js`** adds a per-file globals block matching the `viewer_work.mjs` precedent. `npx eslint` on the five touched bench files exits 0. **`viewer_work.mjs`** only exports `launchBrowser`, `openPage` and `openFolder`.
- **`docs/runbooks/guard-verification.md`** is the regenerated table, one row added and the rest renumbered, and `guard_census.py --check-runbook` exits 0.
- **`benchmarks.md`** states the amended events, the step rule, the workload and the shared module truly, except the tier sentence in D1 and the counting sentence in S1.

## Commands

| Command | Result |
|---|---|
| `(cd tools/bench && npm test)` | 469 tests, 463 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 scripts/guard_census.py` | exit 0, 1813 refusals all claimed, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | exit 0 |
| `python3 scripts/prose_check.py` | clean over 2134 files |
| `node tools/bench/run.mjs --list` | both MPR rows listed |
| both runner self tests, release, `CARGO_TARGET_DIR=…/target-f203e` | pass, tier C, figures above |
| mutation, `stepSamplesOf` id match dropped | 1 test red, restored |
| mutation, hook `!== before` to `=== before` | 0 red, restored, S3 |
| `npx eslint` on the touched bench files | exit 0 |
