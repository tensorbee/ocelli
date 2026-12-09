# F-306 review, implementation, pass 7

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `03f79e6e00ee13cf1110506ac6f2d149321c5de1`, 18 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. No tracked file and no index entry was written apart from this record. No browser test was run.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 6.
**Result**: 0 defects, 1 smell, 0 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24) and the census's exit 1 on them without `--allow-pending`. Not re-derived, as passes 4 to 6 settled them: the census design, the product claims in `packages/core/src`, the purge-caller table against the target, and the per-study purge body for its three callers.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five comments and the five visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0 and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 54 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each exit 0 |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line and the 54 tests printed |

## Pass 6 fixes

| Pass 6 | Status |
|--------|--------|
| S1, `release()` on a destroyed view | Closed. The `purgeImageCaches` row (`:420`) says the page drops a view from its set wherever it destroys it, session-clear step 1 (`:462-465`) says the reset hook does so, and the `pagehide` paragraph (`:436-438`) destroys every held view, empties the set, then closes the pool in place of the purge. Traced below |
| N1, the message for `=` | Closed. `guide_census.py:282-283` now reads "with `=`, `==` or `!=`", and `test_loose_equality_is_refused` holds a `=` subtest |

## Lifecycle paths, traced against the guide as written

Facts used, read in `packages/core/src`: `release()` calls `live()` and throws only on a destroyed view (`stack-view.ts:1371-1373`, `:1195-1197`), otherwise it waits for the mount and never rejects (`:1091-1103`). `destroy()` is idempotent (`:1396`) and calls `seam.disable()`, after which `enableElement` accepts the same host again (`seam.ts:45-60`). `releaseBodies()` on a closed pool resolves 0 (`stack-workers.ts:441`). A mount on a closed pool fails the view visibly, `failMount` (`stack-view.ts:765-772`).

- **Study entry.** `enterStudy` posts `release()` to live views only, since destroyed ones left the set. A view still binding answers after its mount. Clean.
- **Forget study.** The `StudyPage` unmount purge runs before the child cleanups (React runs a deleted subtree's passive cleanups parent first), so it releases still-live views, then each child destroys and drops its view. `ReleaseViewerPage.tsx:166` purges on an error while the views are live. Clean.
- **Session clear.** Each reset hook destroys and drops its view inside the target's `try`, `forgetStudy` at `clear.ts:74` then sees only live views and an open pool, `blankCanvases` finds no Ocelli canvas, and the `flushSync` unmount repeats `destroy()`, which returns at once. Clean.
- **`pagehide`.** The handler empties the set and closes the pool, the target's `flushSync` unmounts the tree, the parent purges reach an empty set and a closed pool (resolves 0), and the child cleanups repeat `destroy()`. Clean.
- **bfcache restore.** The tree is already unmounted, so no reset is registered. `forgetStudy` in `clear('restored')` reaches an empty set and the closed pool, which resolves 0 whether or not the port has reopened it yet. The remount waits on the asynchronous `check()`, so a pool reopened anywhere in the `pageshow` handler is open before the first `createStackView`. Clean.
- **React StrictMode.** The target is React 18.3 under `<StrictMode>` (`main.tsx:23-27`, `package.json:24-25`). The double invoke runs only for newly mounted fibers, cleanups children first in 18.3. A manual port destroys and drops view A, then creates view B on the same host, which `enableElement` admits. `<OcelliStackView>` renders `view === null` in its first commit, so its `viewRef` and `setDisplay` effects are no-ops in both invocations and the double invoke only destroys A and creates B in `useStackView`. The module-scope pool is untouched. `StudyPage`'s purge effects mount before any viewport, since viewports appear after `useFiles` resolves, so the parent's double invoke meets an empty set.
- **Reload.** S1 below.

## Findings

### S1. Smell. The Reload recipe re-shows the last frame drawn, not the slice the page is on, so a Reload after a failed or slow slice draws the wrong slice or throws

**Where**: `docs/guides/legacy-cornerstone.md:424`, the `onReload(fn)` row, "each listener keeps `view.index`, then calls `view.setStack(entries)` and `view.show` of that index", under `:415`, "each keeps its contract in the port".
**Trigger**: a port that follows the row. `view.index` is the last frame shown, `-1` before the first one (`stack-view.ts:150-151`, `:1238-1240`). A refused show leaves it unchanged (`:1041-1049`), and `setStack` supersedes a show in flight (`:857-860`, `:1259`). The target's listener instead bumps `ready` (`StackViewport.tsx:151-159`), and the show effect, keyed on `[fileUrls, index, ready]` (`:208-266`), loads the `index` prop, the slice the page is on. Its failure text names Reload as the remedy (`:98`).
**Expected**: Reload re-fetches and draws the slice the page is on, as the target does.
**Actual**: three cases, read in source.
1. The first slice fails, `view.index` is `-1`, and `view.show(-1)` throws `InvalidValue` synchronously from `checkIndex` (`:1266`, `:1198-1202`). Inside the target's `reloadListeners.forEach` (`cornerstone.ts:221-225`), that throw stops every later listener, so in Split the other viewport does not reload either. Reload, the button the failure text names, does nothing.
2. The page is on slice 6, which failed, and slice 5 was the last shown. Reload draws slice 5 and resolves `shown`, while the page's index, the slice label and the overlay, which `overlay(map)` draws for the page's slice, still say 6. Nothing re-runs the port's own show of 6, since its `index` did not change.
3. The page steps to slice 6 and presses Reload while slice 6 is still loading, which is when the target's spinner is up. `setStack` supersedes the show of 6 and the listener shows 5, with the same result as case 2.
Cases 2 and 3 are a wrong slice drawn under another slice's label, with no error.
**Contract violated**: `:415`, "each keeps its contract in the port". The target's Reload reloads the wanted slice. Also the guide's purpose, a step a migrating developer can act on, which F-307 takes next.
**Smallest regression**: the listener calls `view.setStack(entries)`, then `view.show` of the index the page is on (the viewport's `index` prop), as the target's effect does, skipping an empty stack. Drop "keeps `view.index`". The rest of the cell, why a re-`show` alone reloads nothing, stays.

## Challenged beyond the author's tests

- The Reload recipe against a failed first slice, a failed later slice and a slow slice, S1. Passes 5 and 6 traced the Reload path only for a view whose last shown frame is the page's slice.
- `<OcelliStackView>` under StrictMode, read in `packages/react/src/useStackView.ts` and `OcelliStackView.tsx`: the first commit sees `view === null`, so the double invoke reaches no destroyed view.
- Re-enabling the same host after `destroy()`, the one thing that would have made a StrictMode remount throw "the host element is already enabled".

## Not exercised

- Any browser run. Every lifecycle path above, and S1, was traced in source only, and React's cleanup order is from React 18.3's commit phase, not observed in this target.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
