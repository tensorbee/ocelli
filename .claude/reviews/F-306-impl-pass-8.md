# F-306 review, implementation, pass 8

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `914d20f589386b3f3982088be18eb1f4b05af9da`, 18 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. No tracked file and no index entry was written apart from this record. No browser test was run.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 7.
**Result**: 0 defects, 1 smell, 0 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24) and the census's exit 1 on them without `--allow-pending`. Not re-derived, as passes 4 to 7 settled them and pass 7's change does not touch them: the census design, the product claims in `packages/core/src`, the purge-caller table against the target, and every page lifecycle path except Reload.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the placeholder comment and the five visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0 and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 54 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each exit 0 |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN |

## Pass 7 fix, verified

The `onReload(fn)` row (`docs/guides/legacy-cornerstone.md:424`) now has each listener, when its stack is not empty, call `view.setStack(entries)` and then `view.show` of the viewport's `index` prop, inside a `try`.

- **Promise rejection.** `show()` never rejects. Its promise is settled only through `settleShow` (`stack-view.ts:850-855`), and `runShow` wraps its whole body in a `try` whose `catch` settles `refused` or `destroyed` for every error (`:986-1074`). The synchronous throws are `checkIndex` (`:1266`, `:1199-1203`) and `setStack`'s `live()` and list check (`:1251-1254`), and the `try` the row asks for covers both. No unhandled rejection is left.
- **Show during a superseding `setStack`.** `setStack` settles any show in flight `superseded` (`:859`, `:1259`), drops the epoch and starts `ensureStack`. The listener's `show(index)` then finds nothing showing, does not take the resident shortcut because `shownEpoch` was reset (`:1271-1280`, `dropEpoch` at `:840-847`), and `runShow` awaits `ensureStack` before it fetches. So the listener's show fetches the page's slice afresh, as the recipe implies.
- **The three pass 7 cases, as drawn.** First slice failed: `index` is in range, so no throw, and slice 0 is fetched and drawn. A later slice failed: the page's slice 6 is fetched, not the last shown 5. A slow load: the port's own show of 6 resolves `superseded` and the listener's show of 6 draws it. In all three the right slice is drawn, and one listener's throw no longer stops `reloadImages`'s loop (`viewer/cornerstone.ts:221-225`). Pass 7's S1 is closed as to what is drawn. What the page shows around the drawn slice is S1 below.

## Findings

### S1. Smell. The Reload listener's `show` result goes nowhere, so after a Reload that succeeds the port keeps "The image did not load" over the redrawn slice

**Where**: `docs/guides/legacy-cornerstone.md:424`, the `onReload(fn)` row, "calls `view.setStack(entries)`, then `view.show` of the slice the page is on, the viewport's `index` prop, as the target's show effect does".
**Trigger**: a port that follows the row in the case the failure text exists for. The target's listener does not load anything itself. It sets the spinner and bumps `ready` (`viewer/StackViewport.tsx:151-159`), so the show effect (`:208-266`) re-runs, and that effect owns every outcome: `setFailed(false)` on success (`:232`), `setFailed(true)` on failure (`:255`), the spinner with the Reload minimum of 350 ms (`:217-226`), and the cine clock's `shownRef.current(index, ...)` (`:250`, `:257`). `DicomViewport`'s listener clears `failed` itself (`viewer/DicomViewport.tsx:35-41`). The recipe moves the reload's `show` into the listener and says nothing about its `ShowResult`.
**Expected**: after Reload of a slice that failed, the failure overlay clears when the slice draws, the spinner shows while it loads, and a refused reload sets the failure again, as in the target.
**Actual**: the port's `failed` state is set by its show effect and cleared only by that effect's `shown` path. A listener that calls `show` and drops the result, as the row reads, draws the slice under the overlay `{failed && ...}` (`viewer/StackViewport.tsx:549-553`), still saying "The image did not load. Press Reload to try again." The spinner never appears, because `loading && !failed` (`:537`) is false and no one set `loading`. In the slow-load case the effect's own show resolves `superseded`, which the guide names nowhere, so a port that maps the target's `.then` and `.catch` onto `shown` and everything else marks the slice failed just before the listener draws it.
**Contract violated**: `:415`, "each keeps its contract in the port". The target's Reload clears the failure and shows the spinner. Also the guide's purpose as F-307's port steps.
**Smallest regression**: have the listener call `view.setStack(entries)` and then re-run the port's own show effect, as the target does by bumping `ready`, so the effect's handling of `shown` and `refused` applies to the reload, and say that a `superseded` result is neither shown nor failed. Keep the `try` and the reason a re-`show` alone reloads nothing.

## Whole-guide read for a migrating developer

Read end to end, lines 1 to 530. Loading, the call map, the behaviour sections, multi-frame URLs, purge and session clear, 401 handling, tests and the mount list read as actionable steps, and nothing outside S1 sends a port wrong. `ShowResult` is named in C11 and `refused` `http` at `:482`, but `superseded` appears only in `packages/core/README.md:163`, which is the gap S1's slow-load case falls into.

## Challenged beyond the author's tests

- The Reload recipe's result handling against the target's overlay and spinner conditions, S1. Pass 7 traced only which slice is drawn.
- `show()` for an unhandled rejection, read through `runShow`'s catch, none.
- `show` immediately after `setStack` on the same stack, which cannot take the resident shortcut because the epoch was reset.

## Not exercised

- Any browser run. The Reload path and S1 were traced in source only.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
