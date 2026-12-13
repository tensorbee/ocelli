---
description: Close a sprint. Validates readiness, merges to main, creates the sNN tag, and opens the next sprint. Never publishes.
---

# /close-sprint S{NN} --next S{MM}

The operator's command. `/run-sprint` deliberately stops short of it.

**This creates an `sNN` history tag. It does not create a release tag and it
never publishes.** Publication is `/release`, and it is gated on a milestone,
not a sprint. See `docs/RELEASE.md`.

## Preflight

Refuse if any fails:

1. Every story in the sprint is `done`, or is explicitly carried forward with a
   recorded reason under `## Carried forward from SNN` in
   `CURRENT_SPRINT.md`. Record the latter in run state with
   `python3 scripts/sprint_workflow.py mark-feature F-XXX --state carried`.
2. `python3 scripts/sprint_workflow.py close-preflight SNN` passes. It requires
   the scratch feature set to equal the sprint allocation, every completed
   story to be `done` in the backlog, a carried story to keep its recorded
   reason, the latest sprint-scope review to be clean at the current HEAD
   tree, the latest sprint-profile verification to pass at that same tree,
   and a clean working tree.
3. `bin/ocelli.sh gate --sprint` is green at the current HEAD with
   [equipped viewer verification](../WORKFLOW.md#equipped-viewer-verification).
   It runs the same gates as `--all`. The S01 pre-oracle skip that used to be the one
   difference was removed by F-010, which built the oracle.
   When sprint verification reports `UNAVAILABLE native-video`,
   `close-preflight` compares HEAD with its merge base with local `main`.
   If the sprint changed a native video path from F-321, rerun equipped-native
   sprint verification on that same tree before closing. If the sprint left
   those paths intact, preflight accepts the receipt under D-38. Name the
   unavailability in the close summary.
4. `python3 scripts/verify_ledger.py check-commit HEAD` passes.
5. `/sync-status` reports no drift.
6. No handoff file remains in `.claude/handoffs/`.
7. No worktree remains for this sprint's workers.
8. The `## Unreleased` CHANGELOG section covers every user-visible change.

## Close

1. Merge the sprint branch into `main` with `--no-ff`.
2. Create the annotated tag `sNN` with a message naming the milestone, the
   stories closed and the gate result.
3. Push `main` and the tag.
4. Run `/sync-sprint SMM`.

## Milestone boundary

If this sprint completes a milestone, say so explicitly and report:

- the milestone, its stories, and its total estimated engineer-weeks
- the **measured** total from `SPRINT_TRACKER.md`, and the ratio
- whether a release is due per the table in `docs/RELEASE.md`

**Recalculate capacity after S03 and S06** and write the result into
`SPRINT_PLAN.md` under "Capacity calibration". Do not recalculate off one
sprint, and do not recalculate off S01 to S03 alone when forecasting the port
work: foundations and oracle work is not representative of it.
