# F-306 review, implementation, pass 3

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against HEAD `e087b1ab`, staged tree `8137a021f9a1ae2a4a6c10c6d98ecc564c72dd2d`, 17 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p3/`. No tracked file and no index entry was written apart from this record.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write pass 1 or pass 2.
**Result**: 1 defect, 1 smell, 3 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24), the census's exit 1 on them without `--allow-pending`, and the `packages` arm passing the flag.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five comments and the five bold paragraphs, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, "10 placeholders allowed" |
| same with `--target /data/projects/dicom-tools/frontend` | exit 0, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 37 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both |
| `guard_probe.py --only guide-census.<id>` for the four probes | each red for its declared reason, each control green |
| `python3 scripts/sync_agent_skills.py --check` | exit 0, adapters match |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line printed with 10 placeholders allowed |

## Pass 2 findings

| Pass 2 | Status |
|--------|--------|
| D1, no flagless run | Closed in `.claude/commands/release.md`, preflight 6, adapters re-hashed. The renumbering it caused opens D1 below |
| S1, placeholder variants | Closed for the five variants pass 2 named, each now a subtest. Four further visible forms escape, N1 |
| S2, Ocelli cell forms | Closed for every form in pass 2's table, each now a subtest. The placeholder exemption it added opens S1 below |

## Findings

### D1. Defect. Inserting preflight 6 left two references to the old item 6 pointing at the census

**Where**: `.claude/commands/release.md:95`, and `scripts/guards/catalogue.py:16884` with its render at `docs/runbooks/guard-verification.md:1087`. The parallel list in `docs/RELEASE.md:128-170` was not changed.
**Trigger**: `/release` executed as written after this change.
**Expected**: publish step 4 names the preflight that ran `release_wasm.py HEAD` and kept the verified `.tgz`, which is now item 7.
**Actual**: publish step 4 still reads "Publish the exact `.tgz` that preflight 6 verified", and preflight 6 is now the guide census, which verifies no tarball. The `release-wasm` guard's limit says the cold build runs "when `/release` runs the script at preflight item 6", the same stale number (F-298's pass 1 records that both references were renumbered last time the list moved). `docs/RELEASE.md` "The preflight, and why each item is there" opens "`/release` refuses before any tag or push if one of these fails" and still lists eleven items with `release_wasm.py` at 6 and no census, so the policy and the command now disagree on both the content and the numbering.
**Contract violated**: the release procedure must name the check it relies on, microscope section 3, and the plan note at `.claude/plans/F-306-design.md:264` that says the release path refuses a placeholder (the policy document a release operator reads does not say so).
**Smallest regression**: change `:95` to "preflight 7" and the catalogue limit to "preflight item 7", re-render the runbook, and add the census to `docs/RELEASE.md`'s list in the same position, or name items by their opening words, as F-209's plan chose for the use book. A grep that every `preflight N` in `release.md`, `catalogue.py` and the runbook names an item whose text matches.

### S1. Smell. The new call-argument exemption lets an invented function through, and no test bounds it

**Where**: `scripts/guide_census.py:219-221`, the `parens > 0 and braces == 0 and len(segments) == 1 and token[0].islower() and before in ("(", ",")` skip, against the guide's claim at `docs/guides/legacy-cornerstone.md:34-39` ("every identifier path in a code span ... A span it cannot resolve is refused, apart from a short list") and the plan note at `:266`, neither of which mentions the exemption.
**Trigger**: on scratch copies of the guide, each run with `--allow-pending --guide`:

| Mutation | Result |
|----------|--------|
| C11 `view.show(index)` to `view.show(makeFrame(index))` | exit 0 |
| C21 `useStackPixelMap(view)` to `useStackPixelMap(createPixelMapStore())` | exit 0 |
| C9 `releaseFrame(wasm, key)` to `releaseFrame(wasm, frameKeyOf(entry))` | exit 0 |
| C21 `useStackPixelMap(view)` to `useStackPixelMap(createPixelMapStore)`, shaped like `createStackView` | exit 0 |
| C20 `viewport.resized` to `"viewport.refit"`, an invented event in quotes | exit 0 |
| C20 `viewport.resized` to `viewport.resizd` or `stack.resized` | exit 1, refused |
| C4 `f32` to `f64`, C12 `_cb` to `_cbx` | exit 1, refused |
| C1 `{ render, decode }` to `{ render, decoder }`, or an added `cacheBytes` key | exit 1, refused |
| C9 `view.releaseFrame(index, { purgeAll })` | exit 1, refused |
| V1 `view.fitScale().ratio` | exit 1, refused |

**Expected**: a lower-case identifier followed by `(` is a call, not a parameter placeholder, and is resolved or refused. An event name is checked against `OCELLI_EVENTS`, which `dist/events.d.ts:15` exports, rather than held in `NOT_API`.
**Actual**: the first three rows pass, so an invented function nested in an argument is not resolved. The allow-list entries are exact-span matches and none of the shape-alike names escaped, so the allow list itself is sound. A quoted event name is never read, and `viewport.resized` is accepted from `NOT_API` whatever `OCELLI_EVENTS` holds. Mutation on a scratch copy: widening the skip to every token inside parentheses (`or parens > 0`) leaves all 37 tests green, so the exemption's boundary is untested. Every name the committed cells use is real today, so this is latent.
**Contract violated**: AC2 and the guide's own description of the census.
**Smallest regression**: exclude a token whose next token is `(` from the placeholder skip, and either resolve quoted dotted names against `OCELLI_EVENTS` or say in the guide and the plan note that string literals and call parameters are not checked. Tests: `view.show(makeFrame(index))` refused, and `useStackPixelMap(view.invented)` refused, which the widened mutation turns green.

## Nitpicks

- **N1.** `VISIBLE_PENDING` (`scripts/guide_census.py:56`) allows only spaces, tabs and `>` before `**Pending`. `- **Pending F-304.**`, `| x | **Pending F-304** |`, `__Pending F-304.__` and `*Pending F-304.*` all exit 0 with the comment absent. The comment remains the primary marker, so this is a gap in the second net pass 2 asked for, not in the primary one.
- **N2.** The success line counts each placeholder twice, "10 placeholders allowed by --allow-pending" for five placeholders, because `pending_problems` returns one line for the comment and one for the paragraph. "5 placeholders (10 markers)" or a count of comments would match the guide.
- **N3.** The plan note at `.claude/plans/F-306-design.md:266` says the receivers are ones "the guide declares (`view`, `pool`, `display`, `map`, `facts`)". The guide at `:97-98` declares `view`, `pool` and `display` only. `map` and `facts` are receivers in `RECEIVERS` (`guide_census.py:59-60`) without a sentence in the guide saying what they are.

## Mutations run

On a copy of `guide_census.py` and its test under `review-F-306-p3/mut/`, ROOT pointed at the worktree:

| Mutation | Unit suite |
|----------|-----------|
| object-literal key check disabled | 4 failures, caught |
| path segment check disabled | 4 errors, caught |
| `LEGACY_TERMS` skip applied to every token | 6 failures, 1 error, caught |
| placeholder skip widened to every token inside parentheses | 37 OK, not caught (S1) |

## Release step renumbering

`grep` over the repository for `step N`, `preflight N`, `preflight item N` and `precondition N` beside `release`. Hits that refer to `.claude/commands/release.md`'s preflight list by number after this change: `release.md:95` and `catalogue.py:16884` (D1). `catalogue.py:11266` ("`/release` step 5 runs it", the redistribution check) is still correct. `.claude/commands/release.md:53` ("HEAD is the commit step 2 tags") and `:98` refer to publish steps, which did not move. Hits in `.claude/reviews/` and older plans are historical records and were not counted. `docs/RELEASE.md` item numbers and the `docs/sprints/` F-237 story text cite RELEASE.md's own list, which this change left as it was.

## Not exercised

- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
- The LUT difference table, checked row by row in pass 2 and not changed since.
- A `/release` dry run. The step was read, not executed.
