# F-306 review, implementation, pass 4

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `e087b1ab`, staged tree `8d7dee55f74bc5265ebf4fdda4a92e6be40d062a`, 18 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p4/`. No tracked file and no index entry was written apart from this record.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write passes 1 to 3.
**Result**: 0 defects, 3 smells, 2 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24), the census's exit 1 on them without `--allow-pending`, the `packages` arm passing the flag, and `/release` preflight 12 running it without the flag.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five comments and the five visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, "5 placeholders allowed" |
| same with `--target /data/projects/dicom-tools/frontend` | exit 0, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 43 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both |
| `guard_probe.py --only guide-census.<id>` for the five probes | each red for its declared reason, each control green |
| `python3 scripts/sync_agent_skills.py --check` | exit 0, 42 Codex and 19 OpenCode adapters match |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line printed |

## Pass 3 findings

| Pass 3 | Status |
|--------|--------|
| D1, preflight renumbering | Closed. Item 12 appended to `.claude/commands/release.md` and `docs/RELEASE.md`, publish step 4 still says preflight 6, which is still `release_wasm.py`, and the catalogue's "preflight item 6" is still right. Adapters re-hashed |
| S1, call-argument exemption | Closed for the cases named. `view.show(makeFrame(index))`, `view.release(key(entry))` and the invented event are refused. See S1 below for the boundary tests |
| N1, visible marker forms | Closed, seven forms are subtests |
| N2, count | Closed, "5 placeholders" |
| N3, receivers | Closed, the guide at `:102-104` now declares `map` and `facts` |

## The census as a whole

The lead asked for a judgement of the design rather than one more escape.

**The design is sound.** The Ocelli cell is fail-closed: every identifier token in a code span must resolve to an export, a declared receiver, or a field of a type the row cites, and each further segment is followed through the member types the TypeScript compiler reports (`guide_census_ts.mjs`, reading the module symbol, so re-exports and aliases resolve). Everything that passes unresolved does so through one of three small named sets (`NOT_API`, 7 exact spans, `PLACEHOLDERS`, 10 names in argument position, `LEGACY_TERMS`, 2 names) or the cited-field rule. A new guide row that cites an unknown name is refused by default, and admitting it needs a visible edit to a named set. That is the right shape and it is small enough to maintain. Splitting the work between a Python owner of every refusal and a Node helper that only reads is also right, because the type resolution is the compiler's and not a regular expression.

**Two parts are weaker than the rest.** The tests pin what is refused but not where each exemption ends (S1), and two input paths fail open rather than closed, without the guide saying so (S2).

## Findings

### S1. Smell. The unit tests do not bound the exemptions, so six widening edits stay green

**Where**: `scripts/guide_census.py:208` (`NOT_API` exact match), `:239-241` (the placeholder skip), `:242` (`LEGACY_TERMS`), `:249` (the cited-field skip), against `scripts/tests/test_guide_census.py`, whose only boundary test is `:414`.
**Trigger**: each mutation applied to a copy of `guide_census.py` with ROOT pointed at the worktree, then the unit suite run:

| Mutation, each widens an exemption | Unit suite |
|------------------------------------|-----------|
| `LEGACY_TERMS` skip at any depth, so `scale.invented` passes | 43 OK, not caught |
| cited-field skip at any depth, so `frameBudgetBytes.invented` passes | 43 OK, not caught |
| placeholder skip without the `after` check, so a called placeholder such as `key(entry)` passes | 43 OK, not caught |
| placeholder skip without the `before` check | 43 OK, not caught |
| placeholder skip wherever the token appears, so a bare `` `indices` `` passes | 43 OK, not caught |
| `NOT_API` as a substring test, so `view.purge(f32)` passes | 43 OK, not caught |
| visible marker, table form disabled | caught |
| visible marker, list form disabled | caught |
| comment match made case-sensitive | caught |
| chain followed only to its first member | caught |
| checked `Type.member` test disabled | caught |
| event check disabled | caught |
| "nothing" with a reason check disabled | caught |
| legacy cell check disabled | caught |

Each of the six cases in the first rows is refused by the unmutated census today (run on a scratch guide: `view.purge(f32)`, `view.release(key(entry))`, `frameBudgetBytes.invented`, `indices` alone and `view.release(scale.x)`, each exit 1), so the code is right and only the contract is unpinned.
**Expected**: the guide at `:39-43` states each exemption's edge ("exactly one of the parameter names ... neither dotted nor called", a short list that names no API), so each edge has a test that a widening turns green, which is what pass 3's mutation asked for and got for one edge only.
**Actual**: one edge of five is pinned. A future edit that loosens any of the other five, for example a contributor making `NOT_API` a substring test to admit a longer span, passes the suite and the gate.
**Contract violated**: the lead's question for this pass, and the guide's own statement of the exemptions.
**Smallest regression**: one refusal subtest per edge, the six spans above, and a test that asserts `NOT_API`, `PLACEHOLDERS` and `LEGACY_TERMS` equal literal sets, so adding a name is a reviewed test edit rather than a silent widening.

### S2. Smell. The checked-names column and string literals fail open, and the guide describes the census as closed

**Where**: `scripts/guide_census.py:84` and `:181-189` (`CHECKED_NAME` and `checked_names`), and the string skip in `span_problems` (a quoted token that is not a dotted event name is passed), against `docs/guides/legacy-cornerstone.md:33-43` and `:100-101` ("'Checked names' are the exports, or `Type.member` pairs of exported types, that `guide_census.py` closes against the built declarations").
**Trigger**: each on a scratch copy of the guide, run with `--allow-pending --guide`:

| Mutation | Result |
|----------|--------|
| C18 checked names gain `` `StackView.facts.windw` `` | exit 0 |
| V4 checked names gain `` `StackDisplay.inverted()` `` | exit 0 |
| V4 checked names gain an unquoted `StackDisplay.inverted` | exit 0 |
| F4 `view.facts.kind === "rgb"` to `=== "colour"` | exit 0 |
| F5 `facts.window.source === "percentile"` to `"percentiles"` | exit 0 |
| C7 `view.release()` to `view["purge"]()` | exit 0 |

**Expected**: the column whose header says "checked" is the one place a name must never pass unread. A span in it that is not `Name` or `Name.member` is refused, not skipped. A string literal is either checked (a literal union member of the type on the other side of `===`) or listed in the guide among what the census does not read.
**Actual**: `CHECKED_NAME` matches only one or two segments with nothing else in the backticks, and `checked_names` drops anything else without a word, so the "checked" column fails open while the Ocelli cell beside it fails closed. A non-dotted string literal and a bracket access are never resolved, and the guide's description at `:35-43` lists neither among its exemptions. Every span the committed column holds today parses (checked by script over all 31 rows), and `"rgb"` and `"percentile"` are real today, so this is latent.
**Contract violated**: AC2, and the guide's own description of what the census closes.
**Smallest regression**: in `map_problems`, refuse any code span in the checked column that `CHECKED_NAME` does not fully match, and any text outside spans other than commas. For literals, either resolve a quoted literal after `===` against the literal union the helper can report for the member's type, or add "string values and bracket access are not checked" to `:39-43`. Tests: the six rows above.

### S3. Smell. The guide never names the wrapper's exported purge entry points, so two of their callers have no step

**Where**: `docs/guides/legacy-cornerstone.md:383-397` ("Purge, late loads and session clear") and `:469-480` ("Where the application mounts viewers").
**Trigger**: a developer porting `frontend/src` from the guide. The legacy calls of C7 and C8 (`cornerstone.ts:146`, `:151`) run inside `purgeImageCaches`, which the wrapper exports and reaches through `enterStudy`, `forgetStudy` and `reloadImages`. Their callers outside the three library files are `pages/StudyPage.tsx:213`, `:215`, `:595`, `pages/ReleaseViewerPage.tsx:145`, `:157`, `:166`, `:179`, `pages/refine/RefineStudyPage.tsx:102`, `:104`, `:263`, `session/clear.ts:74` and `session/SessionProvider.tsx:130`. `onReload` (`cornerstone.ts:226`) is how `StackViewport.tsx:151-153` learns of a Reload.
**Expected**: a port step for each entry point. Study change and session clear are covered (`:393-397`, `:399-424`). The other two callers are the Reload button, whose purge renews the token the guide tells the port to drop, and `SessionProvider.tsx:130`, which purges on a `pagehide` that goes into the back-forward cache, commented "its images dropped and the page hidden as it is stored". That is the other PHI-hygiene purge, and in Ocelli it becomes `release()` and `releaseBodies()`, worker round trips, where the legacy purge drops main-thread references synchronously.
**Actual**: none of `purgeImageCaches`, `enterStudy`, `forgetStudy`, `reloadImages`, `onReload` or `SessionProvider` appears in the guide, the name list or the plan. "Reload" appears once, at `:389`, about the token. `:477-480` says the three library files are the only ones that touch the library, which is true, but a port also has to keep these six exports' contracts, and the guide does not say which Ocelli calls each one's body becomes or that the view set the page keeps (`:396-397`) is what they iterate.
**Contract violated**: the guide's purpose, a step a migrating developer can act on, plan section "Purge, late loads and session clear", and CLAUDE.md's rule that a PHI path is the one that must not go quietly wrong.
**Smallest regression**: one paragraph under "Purge, late loads and session clear" listing the six exports with their callers and the Ocelli body for each, `purgeImageCaches` as release on every held view and then `releaseBodies()`, Reload as that plus a re-`show`, and the `pagehide` caller noted as unable to await the release before the page is stored, so the port must not rely on the promise there. No census change is needed, since these are application names and not cornerstone ones.

## Nitpicks

- **N1.** `docs/guides/legacy-cornerstone.md:28-30` writes the list's counts in prose, "31 names ... 21 calls, globals and schemes, 6 image fields and 4 viewport fields", beside the file that holds them, the shape CLAUDE.md records going stale repeatedly. Correct today (C1 to C21, F1 to F6, V1 to V4). The census could assert them from `kind`, or the sentence could drop the numbers. The target counts at `:445` (14 test files) and `:471` (nine places in six files) were re-counted at `a885d19a` and are right, and are dated by the HEAD the guide names.
- **N2.** The census reads only the call map, which is AC2's scope, so the guide's prose code is unchecked: the `openStackDecodePool` example at `:65-77`, `toAppMap` at `:280-296`, `view.useFileVoiLut(false)` at `:337`, `voi-lut-active`, `INCUMBENT_PET_WINDOW`'s three values at `:212-213`, and `defaultWindow` `"auto"` and `"range"`. Checked by hand this pass against `packages/core/dist` and `src`: `STACK_WORKER_OPTION_KEYS` holds every key the example uses, `StackPixelMap` has `rows`, `columns`, `scale` and `affine`, `StackView.useFileVoiLut(enabled)` exists, `stack-view.ts:657` dispatches `voi-lut-active`, `INCUMBENT_PET_WINDOW` is `{ 0.995, 200_000, 10 }`, `DefaultWindowRule` is `"auto" | "range"`, and the frame budget default is 134217728. All correct today. The first code block a porter copies is the one a rename would break unseen, so a sentence at `:30` saying the census covers the call map only would set the reader's expectation.

## Guide read for a migrating developer

Checked for accuracy, beyond the census:

- The zoom clamp algebra at `:248-250`. `clampScale` at `StackViewport.tsx:72-75` matches the quote. Dividing by `f` gives `[min(0.05/f, 1/20), max(20/f, 32)]`, which is `[1/20, 32]` exactly when `0.625 <= f <= 1`. Correct.
- The LINEAR and LINEAR_EXACT values at `:167-168`: `255 * (0.5/399 + 0.5) = 127.8195`. Correct.
- The PET display row at `:225`, two cells recomputed (0.5 gives 19.6154, 6 gives 235.3846). Correct.
- The colour identity at `:196-200`. Correct.
- `toAppMap` against the target's `PixelMap` (`StackViewport.tsx:644-652`): every field the type requires is set, `affine` is optional and set, and `toElement` and `toImage` (`:675-690`) read `affine` first as `:298-299` says. Correct.
- C6's default `min(hardwareConcurrency or 1, 4)` against `stack-workers.ts:146`. Correct.
- The pan conversion `pan = translation * scale` against `StackViewport.tsx:422`'s `dx / scale`. Correct.

Completeness against the target: the `--target` run closes every access through the wrapper's five types, and a grep of non-test `frontend/src` for `cornerstone`, `Cornerstone`, `wadouri`, `CsImage` and `CsViewport` finds nine files. Six reach only the wrapper's own exports, and that is S3. No `as any` access exists under `viewer/`.

Actionability: every call-map row names a concrete replacement or says nothing with a reason, and the four behaviour items a port could get quietly wrong (VOI function, default window, PET bytes, zoom across resize) each carry a number and its source. The session-clear section gives two concrete steps. S3 is the one place the guide leaves a port without a step.

## Not exercised

- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
- Whether a dedicated worker processes a `release` message posted from a `pagehide` handler before the document is frozen, which S3 leaves to the port rather than asserting.
- A `/release` dry run. Preflight 12 was read, not executed.
- The LUT difference table, checked row by row in pass 2 and unchanged.
