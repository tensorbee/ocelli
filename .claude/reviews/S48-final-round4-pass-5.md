# S48 final round 4 review, pass 5

**Reviewed**: canonical tree `/Users/atulsharma/Documents/projects/tensorbee/ocelli`, branch `sprint/s48` at HEAD `57008d7d`, plus the uncommitted diff over 25 files, `git diff | shasum -a 256` `5d908aced6dacf590f574833e87da8421baf145dad3eac239332e5e1b9595f9d` at the start and at the end of the pass. Local branch `work/f-277-instrument` at `ef121851`.
**Author / reviewer**: the round 4 delta was written by the coordinator. This pass is by a Claude microscope subagent that wrote none of the diff and none of passes 1 to 4.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Scope

Bounded to what changed after pass 4 (`S48-final-round3-pass-4.md`): the repin of `work/f-277-instrument`, the two merged appendix sections in `.claude/plans/F-277-design.md`, the rewritten "Carried to S49, 2026-11-23" section and F-277 bullet in `docs/sprints/CURRENT_SPRINT.md`, and the F-288 note in `docs/sprints/allocation.json`. Closure of pass 4's S1 and N1.

## Closures of pass 4

| Pass 4 finding | Status | Evidence |
|---|---|---|
| S1, pinned instrument superseded, amended tree unreachable | Closed | `work/f-277-instrument` is `ef121851`, tree `fa29caa6ae761ba8924d50be24b70610469ac0ae`, parent `6af84f0d` (tree `603fae2e`, parent `fca82d81`). `fa29caa6` is the tree named in `F-277-instrument-codex-pass-5.md` ("Reviewed staged tree"). That record has no full identity table, its one file hash is the runner, and `git show fa29caa6:tools/bench/src/runners/viewer_auto_window_peak.mjs \| shasum -a 256` gives `eb49b858...89ab`, equal to it. `git diff --stat 6af84f0d ef121851` is the plan, runner and test only, as pass 5 states. `git fsck --unreachable --no-reflogs` no longer lists `fa29caa6` or `603fae2e`. `S48-run.json` F-277 `instrument_tree` is `fa29caa6ae76...`, and `F-277-amended-instrument-review.tree` and `F-277-instrument-pin.tree` agree |
| N1, F-288 note silent on the ruling | Closed | the note now ends "The operator scheduled it in S49 on 2026-11-23.", consistent with `BACKLOG.md:68` and `:456`. The JSON parses |

## Plan merge identity

| Check | Result |
|---|---|
| Working lines 1 to 1705 against `git show fa29caa6:.claude/plans/F-277-design.md` (1705 lines) | `cmp` identical, so both appendix sections equal the instrument branch bytes |
| Working lines 1 to 1609 against HEAD lines 1 to 1609 | identical |
| Working from `## Carried to S49` against HEAD's carried section | only the second paragraph's sentences differ, reviewed below |
| First 116657 bytes | `ed3232c5...255bd`, the approved prefix hash in `F-277-measurement-sequence-design-codex-pass-1.md` |
| Text up to the blank before the annotation heading | `eeccd2dd...64363`, the plan body hash the approval review and the annotation both cite |

The "UNAPPROVED" heading followed by the root approval annotation is the append-only form the approval depends on. The amendment body is hashed by the approval review, so retitling it would break the cited hash, and the annotation says it "appends to, and does not alter, the approved prefix or the amendment body above". `F-269-design.md:299` uses the same append-only form. A reader reaches the annotation heading directly after the amendment, so the status is not left ambiguous.

## Sentence checks, CURRENT_SPRINT.md F-277 bullet and the plan's carried section

The two texts are the same sentences.

- "No F-277 code is in the S48 tree": unchanged from pass 4, which executed it.
- "The product prototype under /private/tmp no longer exists": no `/private/tmp` entry matches ocelli or S48-F277.
- "the amended benchmark instrument reviewed clean in instrument pass 5 is kept on branch work/f-277-instrument": true, branch tip tree is the pass 5 tree, 0 defects, 0 smells, 0 nitpicks.
- "the plan carries the approved measurement-sequence amendment": true of both the branch's plan and the working plan, by the identity table above.
- "Its baseline measurement was deferred by the operator": unchanged from HEAD, and consistent with `CURRENT_SPRINT.md:141` to `:143`.

The `ef121851` commit message claims match pass 5 and pass 4's diagnosis of the `603fae2e` order.

## Evidence

| Command | Exit and observation |
|---|---|
| `python3 scripts/backlog_check.py` | 0, 311 F-IDs, 197 done |
| `python3 scripts/gen_sprint_plan.py --check` | 0, 275 planned F-IDs, 21 milestone summary and 80 goal lines match |
| `python3 scripts/prose_check.py` | 0, clean over 1960 files |
| `python3 scripts/deviation_check.py` | 0, 35 deviations |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Limitations and handoff

- No code ran beyond the four scripts, git inspection and hashing. Round 4 touched no code, and the instrument tests were not re-executed. Pass 5's test evidence under `/private/tmp` no longer exists to re-read.
- Pass 5 records only the runner hash, so the test and plan blobs were matched by tree identity rather than by per-file hash.
- This pass does not establish sprint readiness. Next owner: the coordinator.
