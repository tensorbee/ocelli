# F-306 review, implementation, pass 10

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `b5a7ccc8` (F-304), staged tree `2490bb9c81eb12f8db0fc55aa0d7496aaceb4e5b`, 18 files. The F-306 changes against pass 9's tree `f12cc4a1` are the guide (`docs/guides/legacy-cornerstone.md`), one Implementation note in `.claude/plans/F-306-design.md` and one test in `scripts/tests/test_guide_census.py`, confirmed with `git diff f12cc4a1 2490bb9c`. The rest of that diff is F-304's commit. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. No tracked file and no index entry was written apart from this record. No browser test was run.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 9.
**Result**: 1 defect, 0 smells, 2 nitpicks

Known and accepted, not counted: the two placeholders owed outside this story, F-301 AC24 and F-304 AC16, and the census's exit 1 on them without `--allow-pending`. Not re-derived, as passes 4 to 9 settled them: the census design, the product claims in `packages/core/src`, the purge-caller table, every page lifecycle path, `ShowResult` and `superseded`, and the whole-guide read.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the two placeholders and the two visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 example anchors, 2 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0, and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `--example` on a scratch copy of `main.tsx` with one anchor mutated (`===` to `==`) | exit 1, "example anchor `if (view === null) views.delete(pane)` is not in ..." |
| `--example` on an unmutated scratch copy, and on an absent path | exit 0, and exit 1 "cites 5 example anchors and ... does not exist" |
| `Pending.test_main_refuses_a_placeholder_and_the_flag_allows_it` with `EXAMPLE` pointed at the mutated copy | red, green on the unmutated copy |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 54 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each exit 0 |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `node packages/core/browser/stack-consumer.mjs --self-test` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN |

## Changes since pass 9, verified

**1. The `onReload` row (`:434`).** The target's listeners are `viewer/StackViewport.tsx:151-159`, which sets `reloadedAt.current`, calls `setLoading(true)` and bumps `ready`, and `viewer/DicomViewport.tsx:35-41`, which calls `setFailed(false)` and bumps `token`. The row now names exactly those bodies and keeps them, with `setStack` in a `try` added before. Pass 9's S1 is fixed. `setStack` before the body settles the old show `superseded` in a microtask, after the body's synchronous state updates, which under the settled C11 sentence neither marks the slice failed nor reports to the cine clock.

**2. F-304's evidence.** Checked against `packages/core/browser/stack-consumer.mjs`, the template files, F-304's plan rows AC4, AC6, AC10, AC12, AC16 and its Implementation notes, and `docs/lld/typescript-packaging.md`, "The browser consumer proof".

- Loading item 4. The pins match the template's `package.json` and the target's `package.json` ranges, `base: '/app/'` matches both `vite.config.mjs` files, the copy to `/vendor/ocelli-wasm/` matches the runner (`:983-985`). "No configuration" and "no `optimizeDeps.exclude`" are cited to the LLD, which says both, and the template's config carries no `optimizeDeps`. AC6's byte-identity is asserted (`:842-843`). The dev-server policy sentence matches the LLD and the runner's AC6 message. One sentence is wrong, D1.
- AC10 (`:398-403`). The URL, the file `synthetic/ct_multiframe_perframe.dcm` (`:70`), the single request without `frame=` (`:738`), frame 1's rule passing and frame 0's failing (`:743-744`) are all asserted. The template's `entryFor` keeps `_cb`, as stated, and C12 does say a port drops it.
- AC12 (`:484-488`). The runner waits for the server to see the slow request, calls `clear()`, then releases the answer (`:695-698`), waits 500 ms and checks every pixel of view 1 against the background (`:701-706`), then asserts `InvalidStateError` on `canvas.width = 0` (`:707-715`). The target's `blankCanvases` does set `c.width = 0` (`session/clear.ts:36`).
- Worked example. The five anchors are in `main.tsx` at `:24`, `:33`, `:80`, `:87` and `:98`, and each sentence beside one matches the line. `StrictMode` matches the target's `main.tsx:24` and F-304's Implementation note, which also records the `--mutate missing-destroy` run.
- The F-304 AC16 placeholder says the observations are from Linux runs, which F-304's AC16 row requires.

**3. The rebase.** In the staged diff, `README.md`, `packages/core/README.md`, `bin/ocelli.sh`, `scripts/guards/catalogue.py` and `docs/RELEASE.md` have additions only. F-304's 29 `README.md` lines are in HEAD and untouched. `ci/guard-probe-budget.json` changes only the `prose_check.py:INCLUDE_PREFIXES` digest and adds the `guide-census` budget. The runbook is regenerated and `--check-runbook` passes. F-304 added no guard, so nothing of it could be lost there.

**4. Anchors resolved.** See the commands table. The census refuses a mutated anchor, and the `Pending` test, which now runs on the default example path, goes red against the mutated copy. The red there is an error rather than a failure only because the census's message calls `EXAMPLE.relative_to(ROOT)` on my scratch path, N2.

## Findings

### D1. Defect. The guide says the runner checks the glue files and modules answered 200 under the `/app/` base, and they are served under `/vendor/ocelli-wasm/`

**Where**: `docs/guides/legacy-cornerstone.md:111-113`, "Its runner checks that the app, both glue files, both modules and both workers are each answered 200 under that base (F-304's AC4)". "That base" is the `base: '/app/'` two sentences earlier.
**Trigger**: a port that reads the sentence as a statement of where the seven files live.
**Expected**: the runner's AC4 loop (`packages/core/browser/stack-consumer.mjs:757-769`) matches the app at `/app/?`, the two workers at `/app/assets/`, and the two glue files and two modules at `/vendor/ocelli-wasm/` and `/vendor/ocelli-wasm/decode/`. F-304's AC4 row says the same, "served at `/app/`, loads the glue and both `.wasm` files from `/vendor/ocelli-wasm/`".
**Actual**: four of the seven files the sentence places under `/app/` are not under it, so the sentence states a check the runner does not make.
**Contract violated**: the lead's instruction for this pass, a claim the runner does not assert is a finding, and microscope's "a claim in prose that is false".
**Smallest regression**: replace "under that base" with "at those paths", or name the two prefixes.

### N1. Nitpick. Loading item 4 is a description in a numbered list of steps

`docs/guides/legacy-cornerstone.md:102`. Items 1 to 3 are things a port does, introduced by "With Ocelli:". Item 4 describes F-304's template. A paragraph after the list would read better.

### N2. Nitpick. The anchor messages always name the default example path

`scripts/guide_census.py:377`, `:381`, `:385` print `EXAMPLE.relative_to(ROOT)`, not the `--example` path the run read, so a run with `--example` elsewhere names the wrong file, and an `EXAMPLE` outside the repository raises instead of reporting.

## Challenged beyond the author's tests

- A mutated anchor in a scratch copy of `main.tsx`, through the CLI and through the `Pending` test. Refused.
- The AC4 sentence against the runner's path patterns. D1.
- The AC12 order of events, whether `clear()` truly precedes the answer. It does, the server holds the answer until `slow.open()`.
- `setStack` placed before the listener body against the order of React state updates and the `superseded` microtask. Correct.

## Not exercised

- Any browser run, including F-304's runner beyond its `--self-test`.
- F-304's AC16 and F-301's AC24, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
