# F-306 review, implementation, pass 5

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `2c2a774be6f1c47abc27f45676039c44406ecf34`, 18 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p5/`. No tracked file and no index entry was written apart from this record.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 4.
**Result**: 0 defects, 2 smells, 3 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24) and the census's exit 1 on them without `--allow-pending`.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five comments and the five visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0 and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 51 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code and not through a pipe |
| `guard_probe.py --only guide-census.<id>` for the six probes | each red for its declared reason, each control green |
| `python3 scripts/sync_agent_skills.py --check` | exit 0, 42 Codex and 19 OpenCode adapters match |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line and the 51 tests printed |

## Pass 4 fixes

| Pass 4 | Status |
|--------|--------|
| S1, exemption edges | Closed. `ExemptionEdges` holds one subtest per edge, and the three sets are pinned to literal sets. The six widening mutations of pass 4 now go red (not re-run one by one, the subtests name each) |
| S2, values, bracket access, checked column | Closed for what it names. Mutations on copies: checked-span fullmatch off, outside-span check off, bracket check off, value membership off, literal set followed as a member chain, operator skip widened, event check off, key check off, each turns the suite red. One clause stays unpinned, N2 |
| S3, purge entry points | Closed in substance. The table is new and its file:line entries are right (below). One row invites a wrong port, S1 |
| N1, N2 | Closed. The counts are gone from `:28-30`, and `:57-62` states that the census reads the call map only |

### The four new product claims, against `packages/core/src`

- **`view.destroy()` removes the canvas and terminates the render worker before it returns.** True. `stack-view.ts:1395-1420` removes the canvas, settles the pending show and every waiter, then `unmount()` (`:776-797`) calls `worker?.terminate()` synchronously. `mount()` assigns `worker = started` before its first `await` (`:737-738`), so a destroy during the bind also terminates it.
- **`pool.close()` is safe at `pagehide`, and reopening on a restore works.** True. `stack-workers.ts:429-439` is synchronous, and `pool.ts:69-75` deletes the owner from `openPools` and terminates every handle, so `openStackDecodePool(window, ...)` with the same owner succeeds afterwards. `listen` ignores messages once `state.closed`, so no trap respawns a worker.
- **`release()` keeps the on-screen frame, and a `show` of it resolves at once.** True. `release()` (`:1371-1374`) clears only `kept`, and the fast path in `show` (`:1270-1281`) reads `shownIndex`, `shownEpoch` and `shownFacts`, which `release` does not touch. The render worker's `onRelease` (`stack-render.worker.ts:1056`) leaves the committed frame drawn. The interface comment adds "with no other `show` in flight", which the guide omits and which does not change the Reload recipe.
- **`setStack` drops the epoch and the shown frame, so `setStack(entries)` then `show(index)` refetches.** True. `setStack` calls `dropEpoch()` (`:838-848`), which sets `shownIndex = -1` and clears `kept`, the render worker's `onStack` clears its own `kept` under the new epoch, so its `onShow` answers `resident: false` and `runShow` dispatches a fetch (`:1013-1022`). The decode worker would answer a fetch of the staged URL from its staged body without a network request (`stack-decode.worker.ts:28`), and the recipe's `pool.releaseBodies()` drops that body first, so the fetch goes to the network with `cache: "no-store"`. `view.index` returns `shownIndex` (`:1238-1240`), so the listener must read it before `setStack`, which is the order the guide gives.

### The purge-caller table against the target at `a885d19a`

Every caller was found by `grep -rnE "\b(purgeImageCaches|enterStudy|forgetStudy|reloadImages|onReload)\b"` over non-test `frontend/src`, including the `onClick={reloadImages}` references. All 17 entries match, the export lines `:142`, `:201`, `:207`, `:221`, `:227` match, and no caller is missing. `SessionProvider.tsx:128-132` purges only when `e.persisted`, as the table says, and `:180` returns `null` in the `checking` phase, so the target's own `flushSync` at `:131` unmounts the page tree right after the purge. The restore's `clear('restored')` bumps `generation` (`:96`), which remounts the tree, as the guide says at `:440-441`.

## Findings

### S1. Smell. The table gives `purgeImageCaches` a body that destroys the views, while three other rows' exports call it

**Where**: `docs/guides/legacy-cornerstone.md:410-418`, against the target's `viewer/cornerstone.ts:204`, `:209` and `:223`.
**Trigger**: a port that follows the table row by row. In the wrapper, `enterStudy`, `forgetStudy` and `reloadImages` do their work by calling `purgeImageCaches()`. The table assigns `purgeImageCaches` the body "`view.destroy()` on every held view and `pool.close()`" and says at `:413` that "each keeps its contract in the port". The natural port edits the one function the other three funnel through, and the guide never says that the three must stop calling it.
**Expected**: either the three rows say their body replaces the call to `purgeImageCaches`, or `purgeImageCaches` keeps its target contract ("Drops every decoded image and every cached DICOM file", `cornerstone.ts:135-138`), release on every held view then `releaseBodies()`, and the `pagehide` caller in `SessionProvider.tsx` gets the destroy and close itself.
**Actual**: a port that keeps the wrapper's structure destroys every view and closes the pool on every study entry. In `StudyPage.tsx:211-213` the `enterStudy` effect is the parent's, and React runs the child `StackViewport`'s mount effect first, so each study page would destroy the views it has just created, and every later view fails its mount on the closed pool. That is loud rather than quiet, but it is exactly the step F-307 will take, and "its contract" is not what the row describes.
**Contract violated**: the guide's purpose, a step a migrating developer can act on, and its own sentence at `:413`.
**Smallest regression**: one sentence under the table, "`enterStudy`, `forgetStudy` and `reloadImages` no longer call `purgeImageCaches`, their bodies replace that call", or move the destroy and close into the `pagehide` handler and give `purgeImageCaches` the release body.

### S2. Smell. `LEGACY_TERMS` passes a bare `scale` or `translation` in every row, and the guide does not list that exemption

**Where**: `scripts/guide_census.py:82` and `:286-287`, against `docs/guides/legacy-cornerstone.md:42-46` and the plan's implementation note ("with `scale` and `translation` in the V1 and V2 formulas").
**Trigger**: on a scratch copy of the guide, run with `--allow-pending --guide`: C21's cell gains `` `scale` ``, exit 0. V4's cell gains `` `translation` ``, exit 0.
**Expected**: the guide says a span the census cannot resolve is refused "apart from a short list that names no API ... and a call argument that is exactly one of the parameter names". A bare `scale` is neither. It is also a real Ocelli name, `StackPixelMap.scale` (`packages/core/dist/stack-view.d.ts:116`), so in C21, the pixel-map row, a bare `scale` reads as API and is never resolved. The plan scopes the exemption to the V1 and V2 formulas.
**Actual**: the skip is unconditional on the row, and the guide's description of the exemptions is false for these two names. Pass 4's edge test pins the depth (`scale.x` refused) but not the row.
**Contract violated**: AC2, the guide's statement of what the census refuses, and the plan's note.
**Smallest regression**: apply the skip only when the row ID is V1 or V2, name it in the sentence at `:42-46`, and add a subtest that a bare `scale` in a C row is refused.

## Nitpicks

- **N1.** The table header at `:416` says "Callers outside the library files", and its rows list `viewer/DicomViewport.tsx:32`, `:37`, `:100` and `viewer/StackViewport.tsx:153`, two of the three files `:518-520` names as the ones that touch the library. "Callers outside the wrapper" is what the rows hold.
- **N2.** One clause of the value check is unpinned. With `elif expect is None or not _is_literal_set(exports, expect):` mutated to `elif expect is None:`, the 51 tests stay green. The unmutated census refuses `` `view.facts === "window"` `` (checked, exit 1), and the mutation would pass it because `window` is a field of `FrameFacts`. Narrow, since it needs a string that equals a field name. Also, `==` passes where the guide says `===` (`` `view.facts.kind == "rgb"` ``, exit 0), harmless since the value is still checked.
- **N3.** The module docstring of `scripts/guide_census.py:10-20` lists what default mode refuses and omits the placeholders, the Ocelli cell spans, events, string values, bracket access and the checked column's form, and its usage block omits `--allow-pending`. The guide and `--help` are right, so only the docstring is behind.

## Challenged beyond the author's tests

- The Reload recipe traced through both workers, including the decode worker's staged-body short cut, which is the one way a `setStack` then `show` could have answered without a network fetch. The recipe's `releaseBodies()` closes it.
- Same-owner reopening of the pool after `close()`, read in `pool.ts`, the one thing that would have made the bfcache restore throw "this owner already holds a stack decode pool".
- A reversed comparison `"rgb" === view.facts.kind` is refused (fail closed), and a string equal to a field name of an object member is refused.

## Not exercised

- Whether a dedicated worker's `terminate()` from a `pagehide` handler frees its memory before the page is frozen. The guide claims only that the workers are terminated, which is what the code does.
- A browser run of the `pagehide` path or the Reload recipe. Both were traced in source only.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- A `/release` dry run. Preflight 12 was read, not executed.
- The `--target` run at any HEAD other than `a885d19a`.
