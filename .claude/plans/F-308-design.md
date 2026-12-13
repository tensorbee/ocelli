# F-308, First npm release

**Status**: approved
**Epic ref**: E19.17
**Sprint**: S53
**Estimate**: 1w

## Normative source, transcribed

[HLD §1](../../docs/hld/01-purpose-and-scope.md)

> published packages use the @ocelli npm scope.

[HLD §27.2 R6](../../docs/hld/24-agent-code-standards.md)

> Provenance trailer on every commit

[HLD decision D14](../../docs/hld/11-decision-log.md)

> Attestation claims measured divergence

D-37 supplies the npm-only release policy.

## What the specification does not cover

`docs/RELEASE.md`, `/release-notes` and `/release` define the package
order, evidence, human approval and publication recovery. The sprint
workflow and release workflow give release publication its own operator boundary.

## Problem and reproducer

The workspace at `81d03e14` already declares 0.1.0. It has no
`## v0.1.0` changelog section. At that base the guide census refused
the AC24 placeholder. The revised guide reports the observed limitation,
and the strict census must pass. The trial port must pass before release. The release notes need current
comparison results and the review needs a passing receipt for the final tree.

## Scope, API and compatibility

Prepare the existing version's release notes and legitimate guide evidence.
Run `/release v0.1.0` as a separately authorized workflow on the exact
reviewed commit. Publish `@ocelli/wasm`, `@ocelli/core`, then
`@ocelli/react` at 0.1.0. D-37 defers crates.io. Use the reviewed
cold-built wasm tarball and verify each published package version and the
GitHub release tag and body. Version changes need their own story.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Trial app and npm users | Wasm, core and React tarballs | One matched version under the public npm scope | All packages install with their declared dependencies |
| Release preflight | `bin/ocelli.sh gate --all`, verify ledger, comparison report, guide census and cold wasm pack | Clean, reviewed target SHA, equipped configuration and complete evidence | Exact package bytes and notes approved for one SHA |
| npm and GitHub | `/release` | Separate operator approval after preflight, before first external mutation | Three verified registry versions and a release body matching the rendered notes |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| Local release candidate | Run preflight | Produce reviewed evidence and artifacts for a single SHA | Refuse a dirty tree, open acceptance, missing corpus, red comparison, occupied version/tag, missing authentication or pending guide marker |
| Candidate awaiting publication | Immediate explicit operator go | Push branch, tag and push tag, publish packages in dependency order, then publish release notes | No external mutation before go. Stop at the first failing stage |
| Published or partly published | Verify remote state | Record observed versions, tag, target SHA and rendered body | Preserve any published tag, report the exact failed stage and follow the documented patch recovery |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| Release artifacts and receipt | Local preflight | Clean HEAD SHA, staged tree and cold wasm digest | Approval packet for those bytes | Tree change invalidates receipt and approval packet |
| Tag, versions and release | Operator-approved release workflow | Approved SHA, tag, npm scope and package version | Verified remote tag, each registry version and rendered body | Existing tag or package version refuses preflight. Partial publication follows the release recovery procedure |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Trial passes under its revised scope and guide documents the observed 0.1.0 cine limitation | F-307 reviewed receipt, packaged DPR 2 cine observation with host conditions, `python3 scripts/guide_census.py` | A development observation is reported as an equipped pass or a pending marker ships | Integrated, sprint owner |
| AC2 | Release notes state the artifact scope, oracle and cornerstone comparison and actual limitations | `python3 scripts/sprint_workflow.py release-notes v0.1.0 --check` and deterministic render compared against current evidence | Passing old tree's comparison becomes a claim about the release | Integrated, independent reviewer |
| AC3 | Exact clean SHA passes every release preflight item | Equipped `gate --all`, corpus and comparison receipts, commit check, pin and redistribution scans, cold `release_wasm.py HEAD`, package contents and registry/tag availability | A warm artifact from a nearby commit or skipped capability is offered as exact evidence | External, release operator |
| AC4 | Immediately after approved preflight, publish each npm package in the documented order and verify it and the GitHub release | Separate recorded operator go and official release workflow. Verify each version, GitHub tag SHA and byte-for-byte notes | A dry run or partially published release is called complete | External, release operator |

## Approach

Document the packaged 15 fps observation and its host conditions under
the operator's 2026-12-13 decision. F-322 owns the qualified F-301 AC24
procedure and target comparison in S53.1. Prepare the release notes for independent
review, then run the existing release procedure on the exact candidate.
Report actual unavailable corpus rows and applicable paths. Cite the
current measured cornerstone3D 5.8.2 comparison and the target's distinct
cornerstone-core 2.6.1 trial baseline. Preserve final artifacts and release
verification in the canonical evidence stores.

## Dependencies, write ownership and resources

F-298 and F-304 are completed. F-307 and the separately invoked release
workflow are prerequisites. The release preparation
owns `CHANGELOG.md` and coordinates the guide update with F-307. Shared
ledger edits belong to the integrator. Run release/browser evidence serially
on the approved equipped Mac (Apple M4 Max, approved corpus and Chrome stable 159.0.8154.58).
The release operator owns authenticated npm and GitHub access.

## Verification and evidence reuse

Run the strict guide census, notes check, and `/release v0.1.0` preflight
on one reviewed HEAD with the equipped environment. Require corpus pass,
green comparison with all views present, exact tarball identity and final
remote verification. Completion metadata has its own staged-tree evidence.
An artifact, source, corpus, approval or browser change requires reevaluating
the affected evidence.

## Boundary and tier

- wasm-bindgen and unsafe code are outside the release preparation's write set.
- Pixels stay in the render worker.
- No render-loop change.
- Tier A (WebGPU), tier B (WebGL2) and tier C (CPU) package the same documented
  availability and limitations of the 0.1.0 artifacts.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Browser and bench | Published-path stack behavior and documented 0.1.0 cine limitation | F-304 outside-workspace consumer and F-307 packaged DPR 2 diagnostic |
| Golden | Current tree passes the oracle and comparison | Equipped release gates |
| Release | Version, artifacts, publication and notes agree with the reviewed SHA | Release preflight and external verification |

## Parity surface covered

None independently. Release notes cite measured F-307 and comparator scope.

## Deviations

D-04, D-11, D-37 and D-38 apply. No new deviation is needed.

## LLD impact

Record exact release evidence in the completion ledger. Retain the existing
release policy and migration architecture.

## User-facing documentation impact

Write the `v0.1.0` changelog section and document the observed cine
limitation in the migration guide. The README and viewer Use book describe
npm installation and the local tarball path.

## Open questions

F-308 remains in S53. The operator approved equipped verification and
independent review of the release candidate while publication is open.
Publication requires the separate release invocation and explicit go after
preflight. Sprint closure evidence is rerun after publication and completion
metadata.

## Post-publication check

During closure, npm's dry run refused the published 0.1.0 versions. Keep
the full local package and consumer checks and run the dry run for every
package. When npm reports that exact version already exists, require its
annotated release tag and compare the registry tarball's manifest with the
tagged manifest. For wasm, also verify the archived build identity against
the tag and the actual module digests. Any other dry-run error remains a
failure. The TypeScript CI checkout includes the tags needed for this check.
