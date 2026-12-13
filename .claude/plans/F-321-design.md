# F-321, Require native video evidence after native video changes

**Status**: approved
**Epic ref**: E38.89
**Sprint**: S53
**Estimate**: 1w

## Normative source, transcribed

From [HLD §11](../../docs/hld/08-validation-architecture.md#11-validation-architecture):

> Every pull request renders the corpus in CI. Every field bug becomes a permanent fixture.

From [HLD §27.2](../../docs/hld/24-agent-code-standards.md#272-rules),
R6:

> Provenance trailer on every commit

The adopted closure policy is recorded in
[F-310, operator answers item 2](F-310-design.md#operator-answers-2026-12-09):

> Rule (c) is adopted from S53 as its own small story.

## What the specification does not cover

The HLD leaves sprint closure undefined. D-04 moves GPU and corpus evidence to
local verification. D-38 names host capabilities and records unavailability.
F-310's adopted rule (c) defines which closure requires native evidence.

## Problem and reproducer

At S53 base `81d03e14547c`, an otherwise ready sprint with a native video
source change and the latest passing Linux sprint verification receives the
same result as a documentation-only sprint. Both print `UNAVAILABLE
native-video` and exit 0. Reproduce through `python3
scripts/sprint_workflow.py close-preflight SNN` in the guard sandbox, with
the native change committed and both review and verification receipts
naming the resulting tree. Expected exit 1 names the missing equipped
native evidence and the affected paths.

## Scope, API and compatibility

The existing `close-preflight [SNN]` command retains its arguments and
exit convention. It refuses a sprint whose latest sprint verification
records `native-video` unavailable when the sprint's resulting diff changes
one or more paths in the policy set below. Native evidence remains an
existing F-310 receipt field. The rule applies at closure. Release preflight,
verification shape, browser profiles and report generation keep their
existing contracts under D-38.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `/close-sprint` | `sprint_workflow.py cmd_close_preflight` | The active sprint's reviewed HEAD, compared with its merge base with local `main` | Exit 1 naming missing equipped native evidence when the diff matches |
| `cmd_close_preflight` | Latest sprint-profile verification in run state, populated by `cmd_record_verification` from `verify_ledger.py` | Uses the recorded capability of the host that ran verification | Host and invocation appear in the refusal or the accepted unavailability line |
| `/release` and the provenance reader | Existing `verify_ledger.py` and D-38 receipts | Native backend is private to the folder viewer | Existing unavailable capability evidence remains valid for release policy |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---------------------------|----------------|----------------------------|-----------------------------|
| Otherwise ready sprint | Latest sprint receipt lists native video unavailable, with a matching native path change | Exit 1 and direct the operator to equipped native sprint verification | Run state, ledger and Git refs are read-only |
| Otherwise ready sprint | Same receipt, with no matching native path change | Exit 0 and print named unavailability | Existing readiness checks apply |
| Sprint refused for native evidence | Record fresh passing equipped-native sprint verification of the same tree, then repeat preflight | Exit 0 when other preconditions hold | A stale or failed latest receipt keeps its existing refusal |
| Sprint has an unavailable native receipt | The native path diff cannot be determined | Exit 1 naming the Git comparison that failed | Leave existing evidence available for retry after history is restored |

## Ownership, commit and recovery

`cmd_close_preflight` consumes the existing receipt without changing it.
The diff is based on committed HEAD, and the existing clean-worktree,
staged-tree and receipt-tree checks continue to apply. The latest
sprint-profile receipt governs each retry. A release-profile entry or an
earlier native result cannot stand in for it.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A committed native source change plus current matching Linux sprint verification and clean sprint review exits 1 with a reason naming `native-video`, the matched path and the required equipped-native sprint verification | Existing close-preflight test fixture and a real-Git `sprint-lifecycle.close-native-video-unavailable` probe | Accepting every unavailable capability receipt or examining staged modifications only | Implementation, worker |
| AC2 | An otherwise identical sprint whose committed changes fall outside the native path set exits 0 and prints named unavailability | Existing `test_unavailable_capability_is_printed_and_accepted` and a real-Git `sprint-lifecycle.close-unchanged-native-video-unavailable` control | Blanket refusal of Linux receipts or inspection of all paths from repository inception | Implementation, worker |
| AC3 | The same native change passes once the latest matching sprint receipt records host `darwin` with an empty unavailable list. A later release-profile receipt cannot supersede the sprint receipt | Extend `CloseInventory` to exercise ordered receipts, unchanged Git identity and matching review | Giving an old or unrelated receipt precedence, or requiring native by current preflight host | Implementation, worker |
| AC4 | The native path set detects nested platform edits, source moves out of scope, moves into scope and deletions. Unrelated viewer source and documentation remain outside the set | Real Git sandbox probe for a moved or removed covered path, plus parametrized path vectors through close-preflight | Looking at the new name only, matching basename in any directory, or looking at the last commit only | Implementation, worker |
| AC5 | An unavailable native receipt with no resolvable common base or a failing Git diff exits 1 with the comparison failure stated | Extend `CloseInventory` with a Git failure and otherwise valid receipts | Treating an unresolved diff as an empty diff | Implementation, worker |

## Approach

Use the operator-adopted root-relative path set in F-310 rule (c):

- `examples/folder-viewer/src/native_video*.rs`, including
  `native_video_capability.rs`.
- `examples/folder-viewer/platform/` recursively.
- `examples/folder-viewer/build.rs`.
- `examples/folder-viewer/tests/browser/launch-native-preflight.mjs`.
- `examples/folder-viewer/tests/browser/native-video-case-receipts.mjs`.

Compare the merge base of local `main` and `HEAD` with `HEAD` through
`git diff --name-only -z --no-renames main...HEAD -- <pathspecs>`. Use Git
pathspecs rooted at the repository, with the Rust filename glob scoped to
one directory. Disabling rename detection exposes both sides of a move as a
deletion and addition. The resulting tree comparison excludes work that
was fully reverted before the sprint closed. Local `main` is the workflow's
merge destination and at S53 opening resolves to the same commit as
`s52^{commit}`. The comparison uses the branch's fork point if `main` has
unrelated commits.

Perform the comparison for the latest passing sprint receipt carrying
`native-video` unavailability. Keep the existing report line for permitted
unavailability. For a refusal, add the reason to the existing readiness
problems without printing an acceptance claim for that receipt.

## Dependencies, write ownership and resources

F-310 is complete. Product write set is `scripts/sprint_workflow.py`,
`scripts/tests/test_sprint_workflow.py`, and the existing sprint lifecycle
guard probes in `scripts/guards/catalogue.py` with their runbook if the
probe inventory changes. Workflow text and its generated command adapters
follow the canonical sync procedure. Completion edits share the sprint
ledgers with other stories. Guard tests use temporary Git fixtures and
terminal-only execution.

## Verification and evidence reuse

Run `python3 -B -m unittest discover -s scripts/tests -p
test_sprint_workflow.py`, `bin/ocelli.sh gate guards`, the relevant
guard-diff selection, `python3 scripts/guard_census.py --check-runbook`
if the probe inventory changes, and `python3 scripts/sync_agent_skills.py
--check` after updating the commands. Observe the native-change acceptance
case fail semantically on old source and pass on repaired source. Mutate
the policy to read only the latest commit and verify the native-change
test fails when the touched file is followed by an unrelated commit.
Restore the mutation and rerun the selection. Stage completion metadata
before the feature profile. Consolidated `gate --sprint` runs on the
integrated tree under the existing equipped host rules. The synthetic
receipt tests prove closure policy independently of any real backend run.

## Boundary and tier

- wasm-bindgen: n/a
- Pixels across the boundary: no
- Render-loop allocation: none
- Unsafe: none
- Tier A (WebGPU): n/a
- Tier B (WebGL2): n/a
- Tier C (CPU): n/a

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | Closure and its diagnostics use the authoritative latest sprint receipt | `scripts/tests/test_sprint_workflow.py` |
| integration | Closure compares committed branch history against the sprint base and matches the native path inventory | `scripts/guards/catalogue.py`, sprint lifecycle sandbox |

## Parity surface covered

None. The affected Appendix B VIDEO viewport implementation is unchanged
by this closure rule.

## Deviations

D-04 and D-38 are applicable. D-38's release and verification policies
continue to apply, with the adopted F-310 exception at sprint closure.

## LLD impact

Update the sprint lifecycle and D-38 wording in `docs/lld/guards.md`.

## User-facing documentation impact

Update equipped verification in `.claude/WORKFLOW.md` and the corresponding
`/close-sprint` preflight text. Sync the generated adapters and record the
workflow change separately under the repository procedure. The viewer UI
and public API are unaffected.

## Open questions

None. F-310's 2026-12-09 operator answers settled the path policy and release
exception, and F-321 is its adoption from S53.
