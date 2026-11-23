# F-277 independent instrument checkpoint review

Date: 2026-11-15. Reviewer: Codex worker /root/review_f241_identity.
Original instrument author: GLM. Latest two arithmetic/census repairs: root
Codex. **2 defects, 0 smells, 0 nitpicks. Changes required before baseline.**
This is instrument review, not a measurement or product acceptance claim.

## Exact scope

Worker `/private/tmp/ocelli-s48-f277`, HEAD
`0ef9aec095c0b825c9d78c7e816f5486e3112984`. Five instrument paths only:
runner, its pure tests, subject registry and the two test registrations.
No source or index mutation was made by this reviewer.

| Material | SHA-256 |
|---|---|
| Full approved F-277 plan | `ed3232c50b90028200be00c4404308f2b06bca3fcdf3da56f18cd1bda32255bd` |
| viewer_auto_window_peak.mjs | `581a2cc91132474cbfba9e4c07607359cacfc512f625a133dba8d90399c116d1` |
| viewer_auto_window_peak_test.mjs | `66cc9e5523a6fb1385441709cb7c75b834646b5a0c897dcaf34f0004cbc9a231` |
| subjects.json | `7654c29460ec4e49dd88e287adb97127c44d898ec272b5c6491f832da0d13a37` |
| bin/ocelli.sh | `7bc4a4b104a8f12dcfdf6671485633af1e9b1c293273c457473f49f499ef9cfc` |
| tools/bench/package.json | `4402f168559bacd2f9e6c58cb689f0bffd63baa9cc91163684480600572036f3` |

The full plan, amendments and baseline-first Approach, worker progress and
root's canonical untracked pass-1 review were read. The full instrument and
consumer helpers were reviewed against the actual held-reply/fixture providers.
The subject row equals the approved plan's JSON exactly. Both test registration
lists contain the new pure suite. The known worker backlog status lag is not
a product defect and was not changed.

All five parked product files are byte-identical to HEAD. The prototype test
file is absent from the worktree. All seven prototype archive manifest entries
match, including the full patch and six preserved files under
`/private/tmp/S48-F277-prototype-before-baseline`. No prototype was reapplied.

## Prior defects closed

The permanent nine-test suite passes. Direct independent pure calls also
confirm that changedTreeVerdict refuses under-floor, upper-invalid and
base-unresolvable inputs before AC2 approval. Valid arithmetic cases remain
covered. Both initial and final held budgets are checked against 512 MiB.
The exact previously missed final-budget control now reports a failure.
Root's repair result file records actual old helpers failing the new controls
and repaired helpers passing. This review does not turn those unit results
into baseline measurements.

## D1: rusage is parsed before stderr has finished

At runner lines 614 through 620, measureCase signals the viewer, awaits the
wrapper's `exit` event and immediately parses accumulated stderr. Process
exit does not establish that its stdio has closed or all buffered stderr data
has been delivered. The HWM and termination lines are the very bytes this
instrument needs at shutdown. A valid completed case can therefore be rejected
as missing its one HWM line, or parsed before a trailing duplicate/error line
has arrived. This violates the protocol's complete exactly-once exit record.

A CPU-only mocked event-emitter control executes the unchanged measureCase
body. With the synthetic rusage bytes delivered before exit it resolves.
With the same bytes delivered after exit but before close it rejects with
`expected exactly one maximum resident set size line, found 0`. All mock
request/census/pressure outcomes are otherwise identical. No viewer, command,
network request or HWM acquisition occurs in this control.

Await the wrapper's terminal stdio-close state and complete stderr collection
before parsing, with terminal/error listeners established early enough that
an already completed child cannot leave the wait pending. Add a meaningful
mocked ordering control for late stderr and retain the existing parser checks.
No instrument threshold or workload change is needed.

## D2: cleanup errors are treated as confirmed child absence

At lines 375 and 385, signalAllChildrenAndConfirmGone converts every
childPids rejection into an empty list. The later post-SIGKILL check repeats
this pattern. The caller also suppresses cleanup failure at the URL-rejection
branch and the measureCase catch. Consequently failure to execute or inspect
pgrep can be reported as successful confirmation that no child remains.

The helper execFileText already distinguishes pgrep's legitimate no-match
exit 1 with empty stdout. An unrelated execution error is not that state.
A CPU-only control makes every mocked pgrep execution fail with code 2.
signalAllChildrenAndConfirmGone nevertheless resolves with an empty result
after two failed checks, and no mock signal is sent. The plan's round-4 S4
and round-5 N6 require signaling and confirmed absence before reporting on
all relevant rejection paths. Unknown cleanup state fails that requirement
and can leave a viewer behind to contaminate later supposedly fresh cases.

Keep confirmed empty/no-match distinct from inspection failure. Preserve and
surface cleanup failure through the URL and measurement error paths. Where a
viewer PID is already known, retain that ownership information during cleanup
rather than relying only on a fallible rediscovery. Add mocked pgrep-error and
successful-empty controls. Do not claim confirmation without a successful
absence check.

## Own checks and evidence bounds

Evidence directory:
`/private/tmp/S48-F277-instrument-independent-evidence`.

| Command or operation | Actual exit/result |
|---|---|
| `node --test tools/bench/tests/viewer_auto_window_peak_test.mjs` in worker | 0, nine pass |
| `node --test tools/bench/tests/paths_test.mjs tools/bench/tests/registry_test.mjs` in worker | 0, 23 pass |
| `node .../lifecycle-controls.mjs` | 0, both additional defects reproduce |
| Direct pure invalid-base and final-budget controls | 0, both prior repairs confirmed |
| Source/plan-row identity and parked-product comparison | 0 |
| Seven prototype archive manifest comparisons | 0 |

`lifecycle-controls.mjs` reads the exact runner, removes only module import/export
syntax in memory and exposes private functions for evaluation with injected
EventEmitter/process/HTTP/filesystem stubs. The measureCase and cleanup bodies
remain unchanged. The stubs perform no real spawn, kill, pgrep, sysctl, HTTP
or filesystem measurement. Synthetic numeric rusage text is test input, not
an observed host figure. `lifecycle-results.json` retains outcomes and mock
signal/command records. `source-proof.json` records all identities and product
parking checks.

These controls establish the event-ordering and error-handling defects in the
instrument. They do not claim to reproduce the host frequency of a late pipe
delivery or a pgrep execution failure. No viewer was started and no baseline,
HWM, GPU/browser run, benchmark timing or product pixel test was acquired.
No thresholds, tolerances, policies, shared records or canonical report were
edited. The two findings were not repaired by this reviewer.

Keep the product prototype parked. Baseline acquisition remains unstarted and
must follow a repaired independently reviewed instrument on the fresh root
base, with the approved three fixed paired runs and all validity criteria.
