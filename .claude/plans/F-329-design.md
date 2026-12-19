# F-329, Audit and remediate locked dependencies

**Status**: approved
**Epic ref**: E19.19
**Sprint**: S54
**Estimate**: 2w

## Normative source, transcribed

[HLD decision D10](../../docs/hld/11-decision-log.md)

> Keep dcmjs for SR generation

[HLD decision D14](../../docs/hld/11-decision-log.md)

> Attestation claims measured divergence

[HLD §27.2](../../docs/hld/24-agent-code-standards.md)

> Tests derive from the spec or the oracle, never from reading the implementation

The HLD does not prescribe advisory services or patch versions. The
existing `advisories` gate and release policy define published consumer
verification. The story extends coverage without changing the oracle's
independence or the version-skew rules.

## Problem and reproducer

The release and repository differ in dependency exposure. At `v0.1.1`,
the root runtime installs `dcmjs@0.52.2` and its direct
`adm-zip@0.5.17` dependency. The advisory exception tests reachability,
but consumers still resolve the package. A whole-root scan also flagged
Vite, cross-spawn and other dependencies, the oracle scan flagged
additional entries, and RustSec reported three `serde_json` advisories
plus unmaintained packages. These observations are the start of the
inventory and will be refreshed at implementation.

## Scope, API and compatibility

Inventory direct, transitive, optional, dev and vendored dependencies
across Cargo, the root npm workspaces, the separately locked bench and
oracle trees, the clean installed npm consumer and the uv lock on the
supported hosts. Label the ecosystem, consuming path, version, advisory
ID, severity, affected range and tested disposition. Prioritise runtime
critical/high findings and exposed development tooling. F-330 replaces
Ocelli's direct dcmjs usage. Verify the clean installed
Ocelli graph contains neither dcmjs nor adm-zip after F-330, including its
document entry points. Keep the independent oracle dependency graph in
this audit.

Apply the smallest compatible maintained updates to affected locks.
Initial candidates are Vite 7.3.8, cross-spawn 7.1.1 and serde_json
1.0.157. Compare each candidate with current advisories before pinning.
Replacements for unmaintained packages need provenance, compatibility
and license checks. A shell-only npm override does not fix an installed
consumer. Keep release versioning and publication in a separate
authorised release workflow.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Installed Core or React | F-330 Rust/Wasm document provider | Read and write TID 1500 measurement reports, TID 2010 Key Objects and Secondary Capture | Same DICOM object semantics with neither dcmjs nor adm-zip in the installed graph |
| Workspace, bench and oracle | Each pinned npm lock | Development-host dependencies and independent reference are part of inventory | Fresh advisory result per lock |
| Rust native and WASM | Cargo.lock and vendor paths and locks | Existing features and pins with locked artifacts | RustSec dispositions and checked package identity |
| Python corpus and build tooling | uv.lock | Locked environment and intended platform markers | Audited resolutions and preserved reproducibility |
| Ongoing checks | advisories, packages and existing guard infrastructure | Distinguish unavailable feed, exposure and fixed runtime | Explicit failure on incomplete input and recorded findings |

## State transitions and invariants

Audit each graph before editing and after installation. Keep all
lockfile and package changes together. The release consumer must
resolve the audited graph with no workspace package override or
local-only pin. A stale scan or unavailable service cannot certify
remediation. No changes to application or pixel state are planned.

## Ownership, commit and recovery

The lockfiles own resolution. Registry, lock hashes, scan versions
and timestamp identify the result. Use isolated installs for
baseline, candidate and package consumer evidence. Leave findings
without a supported fix open with owner and scope. Before any
reference-pin change, compare output and retain a distinct
pre-change baseline. Do not downgrade to an unmaintained version
or suppress a high result to make a gate pass.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Every new and existing lock resolves to a complete advisory inventory | npm audit for each lock, installed tarball graph and dev/runtime views, cargo deny advisories plus vendored inventory, uv audit with explicit platforms | Root-only suite that omits a consuming graph or treats missing audit as green | Implementation |
| AC2 | Patched Vite, cross-spawn and serde_json and any other selected remediation replace the affected selections | Before-and-after scan and audit IDs, locked Rust and npm builds with package manifest review | Updating a manifest range while retaining the vulnerable lock node | Implementation |
| AC3 | Clean installed npm consumer after F-330 resolves neither dcmjs nor adm-zip | Real packed workspace artifacts, consumer dependency tree, runtime import and package checks | Hiding the issue behind a root-only override or old proof exception | Integrated |
| AC4 | Measurement reports, Key Objects and Secondary Capture retain their DICOM contracts after F-330 | Existing type, round-trip, Part 10 and negative-case suites, with independent oracle rows where applicable | Comparing only self-round trips or bypassing file byte and metadata semantics | Integrated |
| AC5 | Oracle and bench tooling resolve through maintained, documented dependencies and preserve reference meaning | Comparator, locked oracle fixture and counterfactual browser checks, with release-profile smoke | Silently changing the reference or relaxing a tolerance | Equipped integrated |
| AC6 | Follow-up scans routinely check all supported graphs and preserve blocked findings | Existing CI surface and new checks for missing reports, wrong lock and asymmetric installed graph | A clean partial report masking a missing source | Integrated |

## Approach

Start with the root lock and dependency paths already identified.
Use the F-330 package proof when retiring the old adm-zip exception.
Verify the graph from a real tarball install after F-330. Keep
Core's independent dev reader and writer on dcmjs 1.1.1, which
does not resolve adm-zip. Preserve the prior F-330 compatibility
evidence against 0.52.2. The separately pinned reference keeps its
direct dependencies and uses tested transitive patch overrides. Audit
vendored locks and compiled dependency edges, update provenance if a
vendor revision changes and verify licenses before adopting it. Use
existing guard tooling instead of a second advisory register.

## Dependencies, write ownership and resources

F-327 is complete. F-330 precedes final consumer remediation evidence.
F-328 will reuse the Core package and consumer smoke checks in S54.2.
Coordinate Cargo.lock with F-121, F-122, F-311 and F-312. This story
owns dependency inputs and advisory checks. Serialise the oracle and
GPU observations. Preserve the earlier raw audit records only as
time-qualified baseline evidence.

## Verification and evidence reuse

Record advisories before and after with exact package versions, locks,
tool versions and actual exit statuses. Do not print audit payloads
that include credentials or unpublished paths. Run focused DICOM
document tests, npm locked consumer pack/install, Cargo checks,
Python lock verification and the required feature profile.
Qualify equipped references under the existing declared tolerances.

## Boundary and tier

- No wasm-bindgen change, pixel transfer, source arithmetic or unsafe.
- Tier A WebGPU, tier B WebGL2 and tier C CPU retain their existing routes.
- Dependency fixes apply to the artifacts compiled with the updated locks.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Advisory controls | Missing scans refuse and each affected lock is audited | Existing guards, Cargo, npm and uv audit paths |
| DICOM document conformance | Metadata, Part 10 round-trip and negative-path stability | Existing Core SR, SEG, RTSTRUCT and secondary capture tests |
| Installation | Consumer graph is independent of root overrides and has no adm-zip | Package and browser consumer gates |

## Parity surface covered

Appendix B interop adapters and their current document formats.
The story adds no clinical or rendering parity claim.

## Deviations

D-11 governs the pinned oracle reference. No new deviation identified.

## LLD impact

Update the guards and TypeScript packaging docs to describe the audited
graph, the Rust/Wasm document provider and recurring evidence.
The canonical release preflight links to the full audit and requires
complete evidence before the existing approval step.

## User-facing documentation impact

Record compatible dependency upgrades in the changelog. Keep the
consumer setup and published dependency table current.

## Open questions

F-330 supersedes the planned dcmjs upgrade for the published consumer.
No new operator decision is required to collect dependency evidence. If the unmodified pinned reference
cannot drop an affected dependency while preserving its measured
results, report that specific blocker with upgrade and isolation
evidence before asking for a reference change.
