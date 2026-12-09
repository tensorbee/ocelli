# F-306 review, implementation, pass 6

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `e8f49ada0e76c9a6336f9c204e5a55756ffc1670`, 18 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p6/`. No tracked file and no index entry was written apart from this record.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 5.
**Result**: 0 defects, 1 smell, 1 nitpick

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24) and the census's exit 1 on them without `--allow-pending`. Not re-derived, as passes 4 and 5 settled them: the census design, the four product claims in `packages/core/src`, and the purge-caller file:line entries.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five visible markers and their comments, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0 and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 54 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each OK, one refusal red for its declared reason, one control green |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line and the 54 tests printed |

## Pass 5 fixes

| Pass 5 | Status |
|--------|--------|
| S1, purge body | The table now matches the wrapper's structure: `purgeImageCaches` keeps a per-study body and the three funnelling exports stay unchanged. Checked against each caller below. The new body brings one new hazard, S1 of this pass |
| S2, `LEGACY_TERMS` | Closed. `guide_census.py:312` gates the skip on `LEGACY_TERM_ROWS`, the guide at `:44-45` names it. Mutation on a copy, the row gate removed: 2 failures |
| N1, header | Closed, "Callers outside `viewer/cornerstone.ts`" |
| N2, literal-set clause and loose comparison | Closed. Mutation `elif expect is None:` on a copy: 1 failure. `!=` and `=` in F4 refused, `!==` with an admitted value accepted, `!==` and `===` with an unadmitted value refused |
| N3, docstring | Closed, `:10-36` now lists every refusal and the flag |

### The per-study body against each caller

- **`enterStudy`** (`StudyPage.tsx:212-214`, `RefineStudyPage.tsx:101-103`, `ReleaseViewerPage.tsx:145`, `:157`, `DicomViewport.tsx:31-33`). The target purges so the next study's loads start clean. `release()` then `releaseBodies()` does that and keeps the views alive, which the new study's `setStack` needs. In `StudyPage` the viewports mount only after `useFiles` resolves and `seriesUid` is set by a later effect (`:220-226`), and `DicomViewport` declares its `enterStudy` effect before its enable effect, so "before the new study's first `show`" holds for the callers read. `createStackView` is synchronous (`stack-view.ts:439`), so a port that shows in the same commit as the key change would lose that, which the "Study change" paragraph already warns about.
- **`forgetStudy`**. On unmount and on a release-view error, the target only drops cached bytes. The per-study body is that. Its session-clear caller is S1.
- **`reloadImages`** then `onReload`. `purgeImageCaches` posts `release` and `releaseBodies`, then each listener reads `view.index` (unchanged by `release`), calls `setStack(entries)` and `show(index)`. Each `show` is posted after the releases, so the staged body is gone and the fetch goes to the network. This matches the Reload recipe and the "Study change" order.

### The `pagehide` paragraph and the restore

`:433-445` still covers it. The handler destroys every held view and closes the pool in place of `purgeImageCaches()`, the target's `flushSync` to `checking` unmounts the tree, and on `pageshow` with `persisted` the target runs `clear('restored')` (`SessionProvider.tsx:134`), which bumps `generation` and remounts, so new views are built, and the guide says a module-scope pool must be reopened there. `releaseBodies()` on the closed pool resolves 0 (`stack-workers.ts:441`), so the restore's own `forgetStudy` does not fail on the pool.

## Findings

### S1. Smell. The new purge body calls `release()`, which throws on a destroyed view, and two of the guide's own recipes destroy views before a purge reaches them

**Where**: `docs/guides/legacy-cornerstone.md:420` and `:426-427`, against `:462-467` (session clear step 1), `:436-437` (`pagehide`) and `:408-409` (the page's own set of views).
**Trigger**: a port that follows the guide as written. Session clear: the target's `clearBrowserState` runs every reset (`session/clear.ts:67-72`, each in a `try`), then `forgetStudy()` at `:74` outside any `try`. The guide tells the reset hook at `StackViewport.tsx:182` to call `view.destroy()`. The page's set of views is kept "as it keeps their reset handlers", which the target removes on unmount (`:183-186`), not on destroy, so the destroyed view is still in the set when `forgetStudy` calls `purgeImageCaches`, whose body is `view.release()` on every held view. `release()` calls `live()` first (`stack-view.ts:1371-1373`, `:1195-1197`), which throws `OcelliError("InvalidOptions", "the stack view is destroyed")` synchronously. The package's own test pins it (`stack-view.test.ts:2424-2426`). StackView exposes no destroyed state for the page to test.
**Expected**: the clear runs to `blankCanvases`, `blankDocuments`, `revokeAllObjectUrls`, `clearStudyKeys`, the history reset and the broadcast.
**Actual**: the throw escapes `clearBrowserState` at `:74` and stops the PHI-hygiene path, the same failure the guide's session-clear section exists to prevent with `blankCanvases`. On `pagehide` the same composition applies: the handler destroys every held view, the target's `flushSync` unmounts the tree, and React runs the deleted subtree's passive cleanups parent first, so `StudyPage`'s `forgetStudy()` (`:215`) reaches `release()` on the destroyed views before each viewport's cleanup can drop them from the set. In pass 5 the body was `destroy()`, which is idempotent, so this composition is new with S1's fix.
**Contract violated**: the guide's purpose, a step a migrating developer can act on, and the session-clear section's own guarantee that the port lets the clear finish.
**Smallest regression**: one clause in the `purgeImageCaches` row or in the `:408-409` sentence. Either the page drops a view from its set when it destroys it (in the reset hook and in the `pagehide` handler), or the body is `release()` on every held view not destroyed. Wrapping each `release()` in a `try` is the other form.

## Nitpicks

- **N1.** A single `=` before a string (`view.facts.kind = "rgb"` in F4) is refused with "compares `rgb` with `==` or `!=`". Fail closed and right to refuse, only the message names the wrong operator.

## Challenged beyond the author's tests

- `release()` after `destroy()` read in source and confirmed by the package's own test, then composed with the target's clear order and the React deletion order, S1.
- Viewport mount timing against `enterStudy` in `StudyPage`, `DicomViewport` and `RefineStudyPage`, so the "before the new study's first `show`" claim holds for the callers read.
- Five comparison variants in F4 on a scratch copy of the guide, N2 of pass 5 and N1 here.

## Not exercised

- A browser run of the session clear or `pagehide` path with an Ocelli view. Both traced in source only. The React parent-first cleanup order is from React's commit phase, not observed in this target.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
