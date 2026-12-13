# F-319, Run the decode-worker integration suite in the test gate

**Status**: approved
**Epic ref**: E38.87
**Sprint**: S53
**Estimate**: 1w

## Normative source, transcribed

`docs/hld/24-agent-code-standards.md` section 27.2 R2:

> Tests derive from the spec or the oracle, never from reading the implementation

`docs/hld/24-agent-code-standards.md` section 27.3:

> That a new test would actually fail if the code were wrong. Mutate one constant, re-run, confirm it goes red.

The existing suite supplies independent synthetic fixture expectations under
PS3.3 C.7.6.16.2.9, C.7.6.16.2.10, and C.11.2.

## What the specification does not cover

The HLD does not select Cargo feature combinations for a shell gate. Use the
existing standalone worker suite convention in `bin/ocelli.sh` and F-202's
declared decode-only feature set. The S52 handoff requires evidence that the
gate executes the integration tests and treats a failing test as a gate
failure.

## Problem and reproducer

At S53 base `81d03e14`, `bin/ocelli.sh gate test` runs the workspace's
default tests and separately selects three other worker builds. The focused
comparison is `bin/ocelli.sh cargo test -p ocelli-wasm --test
remote_independent -- --list` against the same command with
`--no-default-features --features decode-worker` before `--test`. The target
has a crate-level `cfg(feature = "decode-worker")`, so its default build can
report zero tests with a successful exit. The feature-on listing must report
the integration cases. Capture both before editing, then confirm execution
through the repaired gate.

## Scope, API and compatibility

Extend `gate test` with the complete standalone decode-worker native suite.
Keep the existing workspace and worker invocations and CPU-only floor
membership. The public command, decoder behavior, worker artifact, compiler
features and fixture expectations stay the same.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `bin/ocelli.sh gate test`, also selected by the floor and full profiles | `run_gate` test arm | Shell runs each suite in an AND-list | The separate decode-worker suite runs as part of `test` |
| `.github/workflows/ci.yml` test step | `bin/ocelli.sh gate test` | Host CPU runner uses the full named arm | Gate fails on any failed decode-worker test |
| Cargo integration discovery | `crates/ocelli-wasm/Cargo.toml` and the `remote_independent` target | Default features off, `decode-worker` on | `remote_independent` executes tests, including its Part 10 consumer route |

## State transitions and invariants

Each invocation starts a fresh sequence. Cargo success advances it to the
next suite. Cargo test failure short-circuits the arm, and the gate runner
reports `test` in the failed set and exits nonzero. The same failure must
remain visible on retry until its cause is repaired.

## Ownership, commit and recovery

Cargo owns its ordinary build cache. The gate publishes a result only after
the chain returns. It has no product state mutation. A temporary failure
control lives in an isolated copy or uses a temporary Cargo shim, with the
production gate run against the unmodified suite for final evidence.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Default target discovery yields zero `remote_independent` cases and standalone decode-feature discovery lists its tests | Contrasting Cargo `--list` invocations, including `f299_stage_part10_reads_the_file_identity_and_decodes_as_stage_body` | Treating a compiled empty integration binary as test execution | Implementation / author |
| AC2 | `gate test` executes a nonempty `remote_independent` target under the standalone decode feature and the full worker suite passes | Actual gate log records the target, a named passing case and a nonzero passed count | Running a library-only test command, substituting a listing, or selecting a mixed worker build | Integrated / author |
| AC3 | Failure at the decode-worker Cargo step makes `gate test` report `FAILED test` and exit nonzero | Isolated failure control scoped to the new invocation, followed by an unmodified successful real gate run | Swallowing the status through a subsequent command or the outer gate runner | Implementation / author, challenged in review |
| AC4 | The test gate stays in the CPU floor and CI invokes its whole arm | `bin/ocelli.sh gate --list` and `bin/ocelli.sh gate ci` | Requiring an adapter or fixing only a local command bypassed by CI | Integrated / author |

## Approach

Add `cargo test -p ocelli-wasm --no-default-features --features decode-worker`
to the `&&` chain beside the other `ocelli-wasm` worker selections in
`bin/ocelli.sh`. Update the `test` description printed by `gate --list` and
record the coverage in `docs/lld/dicomweb.md`. Use Cargo's normal discovery
so other decode-worker integration and unit tests run alongside the named
target.

## Dependencies, write ownership and resources

F-202 is complete. Own the `test` gate description and arm in
`bin/ocelli.sh`, the decode-worker verification description in
`docs/lld/dicomweb.md`, and standard serial completion metadata. F-321 owns
close-preflight policy. If F-321 needs changes in this shell file, order the
stories serially. No GPU or browser use for F-319's focused checks. Its
completion shares the usual sprint ledgers.

## Verification and evidence reuse

Run the AC1 selectors, the actual `bin/ocelli.sh gate test`, `bash -n
bin/ocelli.sh` and `bin/ocelli.sh gate ci`. Capture the AC3 failure control
with the exact shell exit and the gate's failed-set summary before the final
successful gate run. Follow `/verify --profile feature` after staging the
integration tree with completion metadata. The integrated sprint tree gets
the full sprint gate after all stories are complete or carried. Any source,
test-selection or staged-tree change invalidates its matching evidence.

## Boundary and tier

- wasm-bindgen: no change
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): n/a
- Tier B (WebGL2): n/a
- Tier C (CPU): n/a, these host tests use CPU execution independent of viewer tier

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture, existing | Independent Part 10, multipart, window and stored-value expectations | `crates/ocelli-wasm/tests/remote_independent.rs` |
| unit and integration, existing | The standalone feature's host test suite executes | `bin/ocelli.sh gate test` |
| shell failure control | Failed worker test prevents a green gate | Isolated invocation of `bin/ocelli.sh gate test` |

## Parity surface covered

No additional Appendix B rows. The transfer syntax and VOI behaviors covered
by existing synthetic fixtures gain automatic native execution.

## Deviations

No new deviations. D-04's CI restriction and D-27's decode-only dependency
boundary apply.

## LLD impact

Update `docs/lld/dicomweb.md` with the automatic decode-worker suite selection
and the native scope of that evidence.

## User-facing documentation impact

No change. This adds an invocation to an existing development gate without a
new viewer or package behavior.

## Open questions

None. All acceptance evidence is available from the local CPU toolchain.
