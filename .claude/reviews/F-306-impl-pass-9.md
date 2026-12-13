# F-306 review, implementation, pass 9

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `f12cc4a16ee918393f47534eebdb40d04acceeb9`, 18 files. The only change against pass 8's tree `914d20f5` is two lines of `docs/guides/legacy-cornerstone.md`, the C11 cell (`:132`) and the `onReload(fn)` row (`:424`), confirmed with `git diff 914d20f5 f12cc4a1`. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. No tracked file and no index entry was written apart from this record. No browser test was run.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 8.
**Result**: 0 defects, 1 smell, 0 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24) and the census's exit 1 on them without `--allow-pending`. Not re-derived, as passes 4 to 8 settled them: the census design, the product claims in `packages/core/src`, the purge-caller table, every page lifecycle path, `show()` never rejecting, `setStack` superseding in-flight shows, and the whole-guide read.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five placeholders and the two visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0 and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 54 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each exit 0 |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN |

## Pass 8 fix, verified

**C11's superseded sentence.** `ShowResult` in `packages/core/dist/stack-view.d.ts:80-91` and `src/stack-view.ts:109-112` has exactly three statuses, `shown`, `superseded` and `refused`. `superseded` is settled only by `supersede()` (`src/stack-view.ts:857-860`), called from `setStack` (`:1259`), a newer `show` (`:1282`) and `clear()` (`:1378`), so it always means a newer call owns the view and that call's result decides the slice. "Counts as neither shown nor failed, so the port must not mark the slice failed on it" is correct and agrees with `packages/core/README.md:163`. It is also what the target's effect needs: the target has no third outcome, and a `superseded` that the port routed to its `.catch` equivalent would call `setFailed(true)` and the cine clock's `shownRef.current(index, false)` (`viewer/StackViewport.tsx:252-258`) for a slice still loading.

**The `onReload` row in `StackViewport`, the three cases.** The port's listener calls `setStack(entries)` inside a `try` and bumps the effect's dependency. `setStack` settles any show in flight `superseded` synchronously and drops the epoch, so the effect's re-run `show(index)` cannot take the resident shortcut and fetches afresh.

- First slice failed. `failed` is true and the spinner is hidden by `loading && !failed` (`:537`), as in the target. The re-run's `shown` clears `failed` (`:232`) and tells the cine clock `true` (`:250`), its `refused` sets `failed` again and tells it `false` (`:255-257`). Same as the target.
- A later slice failed. The effect shows the `index` prop, the slice the page is on, so the right slice is fetched, with the same two outcomes.
- A slow load. The old run's show resolves `superseded`, possibly while that run's `live` is still true, because the `ready` bump re-renders after the microtask. Under the C11 sentence it neither sets `failed` nor calls `shownRef`, and the old run's cleanup clears its timers when the re-run starts (`:260-263`). The re-run's result then decides the slice. The cine clock waits on the re-run, which reports once.

So in `StackViewport` the effect re-run gives the right failure text and cine behaviour in all three cases, provided the listener keeps the lines of the target's listener that the row does not name, which is S1.

## Findings

### S1. Smell. The row says the show effect handles the failure text and the spinner on Reload, but in the target part of each is the listener's, and in `DicomViewport` the failure text is cleared only by the listener

**Where**: `docs/guides/legacy-cornerstone.md:424`, "It then re-runs the port's own show effect, as the target bumps `ready` (`viewer/StackViewport.tsx:151-159`), and does not call `show` itself, so that effect's handling of every result, the failure text, the spinner and the cine clock, applies to the reload."
**Trigger**: a port that writes each listener as the row describes it, `setStack` in a `try` and a bump of the effect's dependency, and nothing else. The row covers both listeners, `viewer/StackViewport.tsx:153` and `viewer/DicomViewport.tsx:37`, but describes them only by `StackViewport`'s bump, and does not say that the rest of each target listener stays.
**Expected**: Reload behaves as in the target. `DicomViewport`'s listener calls `setFailed(false)` before it bumps `token` (`viewer/DicomViewport.tsx:35-41`), because its show effect never clears `failed` (`:74-86`, the `.then` only draws). `StackViewport`'s listener sets `reloadedAt` and `setLoading(true)` (`viewer/StackViewport.tsx:153-157`), which give the spinner at once and the 350 ms floor in `done()` (`:217-226`), as the comment at `:148-149` says, "so the press is seen even when the images come back fast".
**Actual**: in `DicomViewport`, case one of the three, the first slice failed: the re-run's `shown` draws the slice and nothing clears `failed`, so "The image did not load. Press Reload to try again." (`:107-111`) stays over the redrawn image. That is pass 8's S1 again, on the second viewport the row names. In `StackViewport`, with `reloadedAt` never set, `done()` computes no wait, and the spinner appears only after `LOADING_DELAY_MS` if the fetch is slow and never if it is fast, so a Reload of a shown slice gives no sign it was pressed. The row's "the spinner ... applies" points the port at the effect for behaviour the effect does not own.
**Contract violated**: `:415`, "each keeps its contract in the port", and the guide's purpose as F-307's port steps.
**Smallest regression**: say that each listener keeps its target body and adds `view.setStack(entries)` in a `try` before it: in `StackViewport` it still sets `reloadedAt` and the spinner and bumps `ready`, in `DicomViewport` it still clears `failed` and bumps `token`. Then "that effect's handling of every result" is true as written.

## Challenged beyond the author's tests

- The row against the second listener it names, `DicomViewport`, whose show effect has no success path for `failed`. S1.
- The spinner on a Reload whose fetch is fast, which is the case the target's 350 ms floor exists for. S1.
- A `superseded` result that arrives while the old effect run is still `live`, before the `ready` re-render, against the C11 sentence. Handled.

## Not exercised

- Any browser run. Reload was traced in source only.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
