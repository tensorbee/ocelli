# F-313 review, impl pass 2

**Reviewed**: staged tree `5e1abdc526bc9f8cf8e0d853fa7950a04fca87e0` from `git write-tree` in `/data/projects/ocelli-f313`, HEAD `4b762db2` plus the staged change set. No unstaged tracked changes. As the lead allowed, mutations were applied to `examples/folder-viewer/src/page.html` in that worktree from a scratch copy of the staged file. Each run rebuilt the release viewer. After every mutation the file was restored and `cmp` against `git show :examples/folder-viewer/src/page.html` reported it identical. The release viewer was then rebuilt from the staged page and `target/*/incremental` was cleared.
**Author / reviewer**: the author is the F-313 implementer. The reviewer is a fresh, independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents and did not take part in pass 1.
**Result**: 0 defects, 1 smell, 2 nitpicks

## What was checked

- **Pass 1 D1, AC1 ordering.** `refusalHandled` now waits for `response.finished()` and then for `vp.segStaleWait.index` to equal the wanted index, or for the refusal text in the notice. `vp.segStaleWait` is set only inside `pumpMain`'s catch, so the reply is released only after the page has handled the refusal under the old revision. Removing the retry went red at line 1966 in 4 of 4 runs. Removing both fixes went red at AC1 (line 1965, `currentPaint(2)` never satisfied) in 2 of 2 runs. Pass 1 had measured 2 of 6 green and 1 of 1 green for the same mutations.
- **Pass 1 S1, the redraw filter.** `redrawSegSession` now filters on `segEditKeyed`, and `segEditRevision` uses the same predicate, so the set of redrawn cells is exactly the set whose key names an edit revision. Filtering on `segEditorReason` again went red at the S1 block (line 2109) in 2 of 2 runs. The LLD paragraph and the code comment now match the code.
- **Pass 1 N1, the retry flag.** `staleRetried` holds the refused key. Restoring a once-per-run flag went red at line 1966 in 2 of 2 runs, because the second slice's refusal then reaches the notice. So the AC4 block pins the per-key behaviour.
- **Pass 1 N2, the unbounded wait.** `segStaleWait` ends on abort of `vp.mainAbort`. Every navigation path (`showIndex`), `closeFolderVideo`, `releaseVideoCell` and the folder replacement abort it. Removing the abort listener went red in the AC4 block in 2 of 2 runs (the second preview never goes out, and the pending `actionReply("label")` from line 1954 times out first). Because AC4 fails first, the N2 block (AC6) is not independently shown red by this mutation. The plan says that AC4 and AC6 share the listener.
- **AC2.** Restoring the `stillVisible() || historyStep` gate passed AC1 (the retry repaints) and went red at AC2 (line 2014) in 2 of 2 runs. `holdEditReply(true)` holds the request before `route.fetch()`, so the ordering is forced.
- **Question 3, races between settle, abort and timeout.** `finish` is idempotent: the first outcome resolves the promise, it always clears the timer and the listener, and it clears `vp.segStaleWait` only when the field still holds its own wait. A later `settled` after a timeout or an abort is a no-op apart from the identity check. The early `signal.aborted` return never sets the field. No path leaves `vp.segStaleWait` set. Only one pump runs per viewport, so two waits cannot interleave on one field. When `redrawSegSession` runs before `settled.resolve()`, its `showIndex` aborts the old controller, so the wait ends "released" and the pump continues under the new key. That is one request, not two. When pagehide aborts without renewing the controller, the pump continues, `fetchGrey` throws `AbortError` and the catch breaks on `vp.mainAbort.signal.aborted`. No spin. On the settle and abort paths, the loop re-reads the key, so no notice is shown for a slice that is no longer wanted. The timeout path is the exception, see N1.
- **Question 2, whether 30 s is sound.** No other page timeout bounds `/seg-edit` or `/preview`. The only other timers are the 300 ms debounces and `sleepAbortable`. On the native side the bounds are `READ_TIMEOUT` 15 s and `WRITE_TIMEOUT` 60 s per send in `serve.rs`, and nothing bounds how long an edit computes. Since abort now ends the wait on any navigation, the bound only guards an edit fetch that never returns, and 30 s is a reasonable value for that. An edit that legitimately runs past 30 s, such as interpolation over a long series, ends in a refusal notice that outlives the later repaint, see N2.
- **Edges by reading.** Another series' edit never parks the pump (`job.session === segEditSessions.get(image.seriesKey)`). A retired session's job is nulled in `segEditJob`, so a later refusal shows its notice without waiting. A failed edit settles with the revision unchanged, the retry is refused again under the same key, and `staleRetried === key` shows the notice. No loop is possible.
- **Duplicate declarations.** `segEditKeyed`, `segStaleWait` and `SEG_STALE_WAIT_MS` are each declared once at top level.
- **Prose.** The `use.html` sentence and the LLD paragraph match the behaviour. `prose_check.py` is clean.

## Smells

### S1, the AC7 timeout branch is untested although the existing harness can observe it

- **Path**: `examples/folder-viewer/src/page.html:1963`, `page.html:7369`, `page.html:9132-9134`. `.claude/plans/F-313-design.md:66`.
- **Trigger**: the AC7 row's evidence column says "external observation unavailable". The only obstacle is the constant's value. With `SEG_STALE_WAIT_MS = 1`, the unchanged AC1 block observed the timeout outcome in 2 of 2 runs: the named `seg-stale` refusal stayed in `#seg-edit-status` and the run went red at line 1966. So the outcome is externally observable through the page's own notice. Three cheap routes exist without a 30 s hold:
  - Playwright 1.62.1, which the oracle tree pins, has `page.clock`.
  - The suite already uses `page.addInitScript` in more than ten places to instrument page globals. A wrapper could shorten only a 30000 ms `setTimeout`.
  - `page.html:1551-1561` has an armed test-flag mechanism, `REMOTE_TEST_FLAG_NAMES` under `OCELLI_TEST_ARMING`, that this constant could join.
- **Expected**: a branch that implements the operator's rule ("no stale picture stays on screen without either a repaint or a named fault") has a test that turns red when it is broken.
- **Actual**: the whole editing workflow takes about 7 s, so no run reaches the timer. Any mutation of the timeout branch stays green. Examples are `continue` on timeout (silent forever-wait) and a missing notice. The plan's reason is cost, and the cost is avoidable.
- **Contract violated**: WORKFLOW's mutation column, and microscope's rule that an untested branch whose test is affordable is a smell. The AC7 row misstates its evidence as unobservable.
- **Smallest regression**: make the bound overridable for tests by one of the routes above. Then add one case that parks a pump on a held edit past the shortened bound, and asserts that the named refusal shows and that `vp.segStaleWait` is null. Confirm that it goes red with `if (await segStaleWait(...)) continue;`. Correct the AC7 row.

## Nitpicks

- **N1.** `page.html:9132-9135`. After a `"timeout"` outcome, the catch shows the notice and breaks without checking `moved()`. Some state changes reach the pump without aborting `vp.mainAbort`: `chooseInterpolation` (`pumpMain` at about line 9294), `honourOwedDraw` and `syncDisplayDraw`. Their `pumpMain` call returns the parked pump's tail, so the parked pump owes them the draw. If such a change lands during the wait and the bound then expires, the page names a refusal for a key it no longer shows and drops the owed draw. Adding `if (moved()) continue;` before the notice on the timeout path closes this. The retry for the new key gets its own single wait. This is only reachable past 30 s, so it is a nitpick.
- **N2.** `page.html:7414` with `page.html:9134`. When an edit runs past the bound, the timeout writes the `seg-stale` refusal to the editor notice. When the edit later lands, `redrawSegSession` correctly repaints the slice, but `runSegEdit` rewrites the notice only when `stillVisible()`, which is false after a slice change. So a correct picture sits under a refusal notice. This errs toward a visible fault, not a quiet wrong pixel. Clearing a notice that names `seg-stale` when the redraw repaints the active cell would remove the contradiction.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `segmentation.mjs --editing`, staged page | staged tree | now, 4 runs | 0, 0, 0, 0, about 7 s each |
| `segmentation.mjs` default mode, staged page | staged tree | now | 0, `{"acquiredOverlay":true,"actions":6}` |
| Mutant `noretry`: `if (false && error.code === "seg-stale" ...` | staged page plus mutation | now, 4 runs | 1 in 4 of 4, line 1966 `doesNotMatch /seg-stale/` |
| Mutant `noretry+nogate`: both fixes removed | staged page plus mutations | now, 2 runs | 1 in 2 of 2, AC1 `currentPaint(2)` timeout at line 1965 |
| Mutant `nogate`: `stillVisible() \|\| historyStep` gate restored | staged page plus mutation | now, 2 runs | 1 in 2 of 2, AC2 `currentPaint(1)` timeout at line 2014 |
| Mutant `noabort`: abort listener removed in `segStaleWait` | staged page plus mutation | now, 2 runs | 1 in 2 of 2, AC4 block (second preview never sent, `actionReply` at line 1954 times out) |
| Mutant `reasonfilter`: `redrawSegSession` on `segEditorReason` | staged page plus mutation | now, 2 runs | 1 in 2 of 2, S1 block timeout at line 2109 |
| Mutant `perrun`: once-per-run retry flag | staged page plus mutation | now, 2 runs | 1 in 2 of 2, line 1966 |
| Mutant `timeout1`: `SEG_STALE_WAIT_MS = 1` | staged page plus mutation | now, 2 runs | 1 in 2 of 2, line 1966, the named refusal is observable |
| `cmp` page.html against the index after every mutation and at the end | worktree | now | identical |
| `cargo test -p ocelli-folder-viewer` | worktree | now | 0, no FAILED |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | worktree | now | 0 |
| `npm run lint` | worktree | now | 0 |
| `python3 scripts/prose_check.py` | worktree | now | 0 |

## Not exercised

- `gate viewer-browser`, as the brief directed.
- AC6 independently of AC4. No single mutation breaks the folder-replacement release without first breaking the second-slice release, because both use the same abort listener.
- N1 and N2 were reasoned from the code and not driven, because each needs the 30 s bound to expire.
- A presentation-state or Linear second cell. The S1 block drives only 1:1. The predicate is the same for all three, by reading.
