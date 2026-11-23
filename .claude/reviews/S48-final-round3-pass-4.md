# S48 final round 3 review, pass 4

**Reviewed**: canonical tree `/Users/atulsharma/Documents/projects/tensorbee/ocelli`, branch `sprint/s48` at HEAD `57008d7d`, plus the uncommitted diff over 25 files, `git diff | shasum -a 256` `7bddc32ecc0bcdffbd6d7cfd2992af11193595dd70306d5811b33c063be71141` at the start and at the end of the pass. Local branch `work/f-277-instrument` at `6af84f0d`.
**Author / reviewer**: the round 3 delta was written by the coordinator under two operator rulings. This pass is by a Claude microscope subagent that wrote none of the diff and none of passes 1 to 3.
**Result**: 0 defects, 1 smell, 1 nitpick

## Scope

Bounded to the round 3 delta: `docs/sprints/BACKLOG.md`, `docs/sprints/allocation.json`, `docs/sprints/SPRINT_PLAN.md`, `docs/sprints/CURRENT_SPRINT.md` (the F-277 bullet) and `.claude/plans/F-277-design.md` ("Carried to S49, 2026-11-23"), plus the pinned branch and the closure of pass 3's S1 and S2.

## Delta identity

Pass 3 reviewed 24 files. The diff now has 25, the new one being `SPRINT_PLAN.md`. The pass 3 record was written at 12:07:58. Every other changed file was last modified between 11:13:50 and 12:05:45, and only the five named files carry later times, 14:10:14 and 14:12:22 (`stat` over `git diff --name-only`). No snapshot of the pass 3 diff exists, so the hash `cf2b3de1...` could not be recomputed from parts. The mtime evidence is that the other twenty files were not touched after pass 3.

## Closures of pass 3

| Pass 3 finding | Status | Evidence |
|---|---|---|
| S1, F-288 unscheduled | Closed | `BACKLOG.md:456` row is `S49`, `allocation.json` F-288 entry is `"sprint": "S49"`, `SPRINT_PLAN.md:820` lists it under S49 with the goal line extended. `BACKLOG.md:67` to `:68` now says "F-288's measured comparison is scheduled in S49". `F-265-design.md:2276` to `:2278` ("carried to S49, owned by F-288") is now true. The S49 wave row `SPRINT_PLAN.md:132` reads 10 stories and 40 weeks, which equals the allocation's S49 M21 set (ten stories, 40 weeks, computed from `allocation.json`), the same rule S50's 7 and 30 follow (F-276 is M14 and not counted). `:758` "28 stories, 113 engineer-weeks" is a generated milestone line and `gen_sprint_plan.py --check` agrees |
| S2, instrument tree unreachable | Closed as stated, see S1 below | `work/f-277-instrument` is `6af84f0d`, parent `fca82d81`, tree `603fae2e31cc5bf43944e982519ad89aeb8905ba`. `git diff --stat fca82d81 work/f-277-instrument` gives five files, 1304 insertions, 1 deletion. All five blobs hash to the SHA-256 values in `F-277-instrument-codex-pass-4.md`'s identity table (runner `bc5d0a32...`, test `27b6f852...`, subjects `7654c294...`, `bin/ocelli.sh` `7bc4a4b1...`, package.json `4402f168...`). `603fae2e` no longer appears in `git fsck --unreachable --no-reflogs`. The prototype sentence is true, no `/private/tmp` entry matches ocelli |

## Evidence

| Command | Executed now | Exit and observation |
|---|---|---|
| `python3 scripts/gen_sprint_plan.py --check` | now | 0, 275 planned F-IDs, 21 milestone summary and 80 goal lines match |
| `python3 scripts/backlog_check.py` | now | 0, 311 F-IDs, 197 done |
| `python3 scripts/prose_check.py` | now | 0, clean over 1960 files |
| `python3 scripts/deviation_check.py` | now | 0, 35 deviations |
| `git rev-parse work/f-277-instrument^{tree}` | now | `603fae2e31cc...` |
| `git fsck --unreachable --no-reflogs` filtered for the two F-277 trees | now | `unreachable tree fa29caa6ae761ba8924d50be24b70610469ac0ae`, `603fae2e` absent |
| `git diff --stat 603fae2e fa29caa6` | now | three files: `F-277-design.md` +97, runner, instrument test |
| `git show 603fae2e:tools/bench/src/runners/viewer_auto_window_peak.mjs`, lines 621 to 629 | now | case order held, file, value, inspect, held |

## Defects

None.

## Smells

### S1, the pinned instrument is the superseded one, and the approved amended instrument is still an unreachable tree

**Where**: `docs/sprints/CURRENT_SPRINT.md`, the F-277 bullet ("the reviewed benchmark instrument is kept on branch work/f-277-instrument for S49 to resume"), the same sentence in `.claude/plans/F-277-design.md`'s "Carried to S49, 2026-11-23", and the `6af84f0d` commit message ("pinned so S49 resumes from it").
**What**: `603fae2e` is the instrument as independent pass 4 saw it on 2026-11-15. On 2026-11-16 a functional diagnostic found its case order, `/file` then `/value` then `/inspect`, can never satisfy AC1's inspect criterion on a classic single-frame file, because the completed decode retires the encoded bytes and the post-value inspect answers 410. The amendment and its root approval (`.claude/reviews/F-277-measurement-sequence-design-codex-pass-1.md`) reorder the case to inspect while held. The amended runner, test and plan appendix form tree `fa29caa6ae761ba8924d50be24b70610469ac0ae`, reviewed clean in `.claude/reviews/F-277-instrument-codex-pass-5.md` and recorded as F-277's `instrument_tree` in `.claude/scratch/S48-run.json`. That tree is unreachable, and HEAD's `F-277-design.md` holds neither the amendment appendix nor the root approval annotation (`git diff fa29caa6:... HEAD:...` removes 96 lines at `:1610`).
**Trigger**: S49 resumes F-277 from `work/f-277-instrument` as the ledger directs.
**Expected vs actual**: S49 resumes from the latest approved instrument, `fa29caa6`. Actually it resumes from a runner whose measured order is known to fail AC1, while the repaired instrument and its approved plan amendment survive only as an unreachable object and an ignored scratch patch (`.claude/scratch/S48-durable-handoff-20261116/F-277/staged.patch`), and the next `git gc` past prune expiry removes the object. Pass 3's own smallest fix named `603fae2e` and missed `fa29caa6`, so the repair followed an incomplete recommendation.
**Smallest fix**: pin `fa29caa6` on the same branch, for example `git commit-tree fa29caa6 -p 6af84f0d` with a message naming pass 5 and the approved amendment, then `git branch -f work/f-277-instrument` to it. `git diff --stat 603fae2e fa29caa6` shows the same base, so the parent chain stays `fca82d81`. Reword both sentences to name the amended instrument, reviewed clean at its pass 5, with the measurement-sequence amendment and its approval in that branch's plan. If the operator prefers to keep only `603fae2e`, the sentences must say it predates the approved order amendment.

## Nitpicks

- N1, `allocation.json` notes for F-286 (`:6345`) and F-287 (`:6366`) still speak of "the agreed 39w S49 allocation", and `AS_BUILT.md:6266` of S49 remaining at its agreed 39 weeks. Each describes its own filing and stays true of that filing, and `CURRENT_SPRINT.md:61` is in a dated section. With S49 now 40 weeks, the F-288 note could say the operator's 2026-11-23 ruling scheduled it in S49, which the note currently leaves out while `BACKLOG.md:68` says it.

## Verified clean

- Every new sentence in the five files. F-288's row: unique F-ID and E-ID, sprint S49 in both ledgers and the plan, 1w, M21, depends F-265 (E38.60). `| S49 |` grep of `BACKLOG.md` now lists it. The More row for F-265 is unchanged, consistent with `F-265-design.md:2278`.
- "No F-277 code is in the S48 tree": `git ls-files | grep auto_window_peak` returns nothing and `tools/bench/src/runners` has no such runner.
- "The product prototype under /private/tmp no longer exists": no matching `/private/tmp` entry.
- Prose voice in the delta (prose check clean, no em-dash or semicolon by eye).

## Limitations and handoff

- No code ran beyond the four scripts and git inspection. Round 3 touched no code.
- The two operator rulings were not seen by this pass.
- The pass 3 hash could not be recomputed, see Delta identity.
- Next owner: the coordinator, with the operator if S1's choice is to keep `603fae2e`. A fresh bounded pass reviews that repair. This review does not establish sprint readiness.
