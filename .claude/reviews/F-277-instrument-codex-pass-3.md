# F-277 independent instrument review pass 3

Date: 2026-11-15. Reviewer: Codex worker /root/review_f241_identity.
Original instrument: GLM. Lifecycle and prior arithmetic/census repairs:
root Codex. **1 defect, 0 smells, 0 nitpicks. Changes required before baseline.**
No measurement or whole-story acceptance is claimed.

## Pinned scope

Worker `/private/tmp/ocelli-s48-f277`, HEAD
`0ef9aec095c0b825c9d78c7e816f5486e3112984`.

- Runner SHA-256:
  `7ee9170e0e61ed694c548389c1d5dc25ce3e2c14a26959a2b345661a02209853`.
- Test SHA-256:
  `5c5177b53318835866132344b1db877d2cac4571a9ab30afcf39408eeb6110f0`.
- Full approved plan SHA-256 remains
  `ed3232c50b90028200be00c4404308f2b06bca3fcdf3da56f18cd1bda32255bd`.

The entire current runner was reviewed against the complete approved protocol
read in the previous independent pass, including baseline-first sequencing,
fixture construction, request flow, process ownership, cleanup, validity and
thresholds. The current tests, progress amendment and root repair results were
read. The subject row still equals the approved plan verbatim. Both registration
lists remain unchanged and correct. All five parked product files match HEAD,
the prototype test is absent and all seven archive manifest entries match.

## Previous findings closed

The wrapper terminal promise is installed before awaits, waits for close and
preserves an already completed terminal state. Complete stderr is retained
before parsing. The permanent inert tests cover early, late and synchronous
closure. An independent replay using the previous review's separate mock
harness now resolves for both before-exit and after-exit/before-close delivery.

Cleanup no longer maps arbitrary pgrep failures to empty children. It signals
known owned PIDs, distinguishes real no-match and surfaces cleanup errors
through URL and measurement failures. The independent pgrep-error replay now
rejects instead of confirming absence. Root's named lifecycle mutants each
exit 1, and exact restored source exits 0 with 12 instrument tests, per the
provided repair results. Earlier floor/upper/resolution and final-budget fixes
remain covered and unchanged.

## D1: response-stream failure escapes the request promise

`consumeValue`, lines 487 through 497, and `consumeInspect`, lines 527 through
537, attach only data/end handlers to their IncomingMessage response streams.
They handle request errors but do not handle response errors, abortion or close
before end. A failure after response headers is therefore not guaranteed to
reject through the existing finish path. An unhandled response error can escape
the promise, while an incomplete stream can leave it pending. Consequently
measureCase's catch and owned-viewer cleanup are bypassed. The approved
round-4 S4 requirement covers every runner exit path, not only failures before
response headers.

The independent inert fixture executes both unchanged private response helpers.
For each helper:

| Mock event sequence | Actual helper outcome |
|---|---|
| response, data, end | resolves |
| request error | rejects with the request error |
| response, response error | zero response error listeners, EventEmitter error escapes, promise remains pending |

The test harness catches the escaping EventEmitter error outside the helper
only to record it. The actual helper never handles it. This is not an observed
network incident or a claim about failure frequency on the equipped host.
No network request, viewer or child process is started by the fixture.

Reject response error, aborted and close-before-end through finish in both
helpers, retaining settled-once behavior and normal completed-response success.
Exercise the unchanged old helpers with the new assertions to establish a
semantic failure, then the repaired helpers to establish success. Include a
measureCase-level inert control showing that these rejections reach cleanup,
including preservation of cleanup failure when inspection cannot be confirmed.
No workload, threshold or tolerance change is requested.

## Own evidence and commands

Evidence directory `/private/tmp/S48-F277-instrument-pass3-evidence`:

- `response-controls.mjs` is the exact inert fixture for the new defect.
  `node /private/tmp/S48-F277-instrument-pass3-evidence/response-controls.mjs`
  exits 0 because all six expected current observations reproduce. Its
  `response-results.json` records both helpers, their listener counts,
  promise outcomes and escaping errors. For a permanent regression test,
  assert that the response failure rejects instead of remaining pending.
- `node .../lifecycle-controls.mjs`, exit 0, independently verifies the two
  previous repairs using the earlier review's separate unchanged-body mocks.
  `lifecycle-results.json` records the repaired outcomes.
- `node --test tools/bench/tests/viewer_auto_window_peak_test.mjs
  tools/bench/tests/paths_test.mjs tools/bench/tests/registry_test.mjs` in the
  worker, exit 0, 35 tests pass, including all 12 instrument tests.
- Source/subject equality, five parked-product comparisons and seven archive
  manifest comparisons, exit 0. `source-proof.json` records the exact hashes.

The mocks remove import/export syntax in memory and expose private functions
without changing their bodies. All HTTP/process/stream inputs are inert test
objects. Synthetic rusage text is test input, never a measured HWM. No actual
viewer, HWM, GPU/browser, timing acquisition or GLM invocation occurred.
No source, index, tracked report or product was edited, and this new finding
was not repaired by the reviewer. The known old worker backlog lag is not
counted as a defect.

Keep the product parked and acquire no baseline until the instrument repair
is independently reviewed. The subsequent fresh worker still needs its own
identity and baseline preparation against the latest canonical base. All
feature measurements and implementation acceptance remain outstanding.
