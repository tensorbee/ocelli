# F-277 independent instrument review pass 4

Date: 2026-11-15. Reviewer: Codex worker /root/review_f241_identity.
Original instrument author: GLM. Arithmetic, census, lifecycle and response
repairs: root Codex. **0 defects, 0 smells, 0 nitpicks.** The instrument
checkpoint is clean for fresh-root-base preparation. This is not a baseline
grant, baseline observation or feature acceptance.

## Exact identities

Worker `/private/tmp/ocelli-s48-f277`, HEAD
`0ef9aec095c0b825c9d78c7e816f5486e3112984`.

| Material | SHA-256 |
|---|---|
| Runner | `bc5d0a321b49db5bf093f31398f3f8c3d46473ff5a7071a801f2af2698594813` |
| Instrument test | `27b6f85223b51d6f09359f2f7e19f53bb0f500b18e83ba73829aea284d00ffde` |
| Full approved plan | `ed3232c50b90028200be00c4404308f2b06bca3fcdf3da56f18cd1bda32255bd` |
| Subject registry | `7654c29460ec4e49dd88e287adb97127c44d898ec272b5c6491f832da0d13a37` |
| bin/ocelli.sh | `7bc4a4b104a8f12dcfdf6671485633af1e9b1c293273c457473f49f499ef9cfc` |
| Bench package.json | `4402f168559bacd2f9e6c58cb689f0bffd63baa9cc91163684480600572036f3` |

The full protocol was challenged in the previous independent passes and
rechecked here, including fixture content/padding, exact subject definition,
release binary identity, decode-only request route, fresh process census,
512 MiB budget, pressure readings, PID ownership, stderr completion, cleanup,
per-case validity, fixed run counts and threshold arithmetic. The subject row
and registrations are unchanged and correct. The old-worker backlog status lag
remains preparation context, not a defect or authorization to measure.

## Response defect closed

Both response readers now send error, aborted and close-before-end outcomes
through their existing finish path. They mark ended before successful finish,
so normal close after end cannot turn a completed response into rejection.
The settled guard preserves one terminal outcome. Rejections reach measureCase
cleanup rather than escaping as unhandled response errors or pending promises.

The exact saved pre-repair runner has the prior reviewed SHA-256
`7ee9170e0e61ed694c548389c1d5dc25ce3e2c14a26959a2b345661a02209853`.
Its diff to this checkpoint is confined to the two response-handler blocks.
Root's recorded old-reader run fails the two new semantic assertions with
actual exit 1, while its exact restored run has 14 passes and exit 0. Those
logs were read, not treated as newly executed reviewer tests.

Independent unchanged-body inert controls verify each helper with complete
response, end followed by normal close, request error, response error, abort
and early close. Both success sequences resolve. All four failure sequences
reject. Each response has an error listener and no error escapes the helper.
The permanent suite additionally verifies actual measureCase cleanup signals
the mock child for response errors on both routes.

Previous repairs remain closed: invalid AC1 baselines cannot approve AC2,
final census budget is checked, stderr parsing follows terminal stdio closure,
early/synchronous closure is retained, and pgrep execution failure cannot be
reported as confirmed absence. Cleanup failure still propagates through URL
and measurement rejection paths.

## Own checks

Evidence directory `/private/tmp/S48-F277-instrument-pass4-evidence`.

| Command or check | Actual result |
|---|---|
| `node --test tools/bench/tests/viewer_auto_window_peak_test.mjs tools/bench/tests/paths_test.mjs tools/bench/tests/registry_test.mjs` in worker | exit 0, 37 pass, including 14 instrument tests |
| `node .../response-controls.mjs` | exit 0, 12 independent inert response observations |
| `node .../lifecycle-controls.mjs` | exit 0, prior independent lifecycle controls remain closed |
| `python3 .../audit.py` | exit 0, source/plan/registry/parking/archive identity checks |

The audit explicitly captures actual subprocess exits. JSON results and logs
retain the inert response and lifecycle observations. These tests evaluate
unchanged function bodies with injected EventEmitter/HTTP/process stubs, not
actual HTTP or host commands. Synthetic rusage bytes are test input, not HWM
evidence. No viewer was started and no baseline, GPU/browser, benchmark timing
or GLM execution was acquired.

All five product files remain byte-identical to HEAD, the prototype test is
absent from the worktree and all seven prototype archive manifest entries
match. The reviewer made no source, index, product or canonical report edit.
Exact reviewed hashes were reconfirmed before return.

Retain these instrument identities when preparing the fresh worker from the
latest canonical base. Any integration delta requires its appropriate review
and checks. Product reapplication remains after the approved three valid
baseline pairs. AC2 changed-tree runs, physical mutant observation, product
acceptance, bound proof, final verification and completion remain outstanding.
