# F-265 draw-storage component review, pass 1

**Reviewed**: staged tree `164d2a6e3343ecc1c175878c9adebeb42f278e88`, delta over `405c291dd48def0fc86a32224d3e0c6b5df9b464`. No unstaged product paths.
**Author / reviewer**: GLM authored the two source/test files. Codex root independently reviewed this material and ran the controls. Root authored the earlier contract clarification, which had separate independent review, and the diagnostic controls, whose fifteen-case parent had independent preflight.
**Result**: 5 defects, 0 smells, 0 nitpicks. Runtime helper behavior passes the bounded checks. Findings concern comments, one permanent test arm and handoff identities.

## Acceptance challenged

The final coordinator draw clarification requires optional style defaults and caller-owned output storage without changing existing arithmetic or five-field callers. It does not implement the renderer or establish measured allocation. The review follows supplied outputs through normal, empty, all-padding, invalid, overflow and valid retry states. An additional caller reuses one grid object across paper and time helpers, then adaptive overflow and pressure recovery. A tuple is reused through ordinary extrema, all-padding and reversed extrema order.

## Evidence

- Executed now: `/private/tmp/F265-root-draw-storage-checks/results.json`, 71 module cases, scoped ESLint and typecheck all own0. File hashes remained stable.
- Executed now: its `independent-storage-green/results.json`, 21 controls own0. Three storage controls are identical to the old-source3RED baseline, and eighteen retained normal/boundary golds pass. The baseline is a storage-contract failure, not wrong arithmetic.
- Executed now: `/private/tmp/F265-root-draw-storage-composition/results.json`, cross-helper and extrema valid/refusal/retry compositions own0.
- Executed now: `/private/tmp/F265-root-draw-storage-mutation/results.json`, a disposable provided-output minimum-index mutation fails1 and the restored source passes0. Product source was untouched.
- Executed now: `/private/tmp/F265-root-adaptive-storage-mutation/results.json`, all71 author cases pass a deliberately broken adaptive-output reset, while the independent cross-helper composition fails1 on that same mutant. The original composition passes0.
- Read now: actual staged blob names from `git ls-files -s` and root SHA-256 identities. They contradict the handoff labels below.

## Defects

### D1, the module inventory says implemented readouts are future work

`packages/core/src/waveform.ts:77` puts readout and caliper in later slices, but the same file exports both and the existing tests execute them. This touched inventory must describe the actual bounded module. Remove those implemented functions from the future-work list without claiming their viewer integration is complete.

### D2, omitted style fields contradict their approved defaults

`packages/core/src/waveform.ts:419` says an absent or unusable style value means no-touch drawing. Lines413-415 and the approved clarification say absence means true/1 and preserves existing five-field callers. Restrict the no-touch statement to invalid supplied values. Readout/caliper continue to ignore styling. No new renderer or test is needed for this comment correction.

### D3, identity checks overclaim allocation evidence

The new provided-tuple test comment in `waveform.test.ts` says identity proves nothing is constructed. Returning the supplied object does not reject temporary allocations elsewhere in a function. The same eight tests would pass an implementation that allocated a temporary and returned `out`. Describe identity/reset evidence accurately. Allocation discipline is separately inspected in source, with no heap measurement claimed.

### D4, the adaptive refusal test can pass without resetting storage

In the new overflow test the voltage call clears both fields before the adaptive call. The latter therefore begins with null/null. A broken adaptive refusal that returns the supplied object untouched still passes this supposed reset proof. The disposable mutation demonstrates all71 author cases remain green, while the independently seeded cross-helper composition rejects it. Seed a non-null stale value immediately before each refusal arm so the permanent adaptive control discriminates. Keep the numeric golds and tolerances unchanged.

### D5, the handoff swaps the module and test identities

`/private/tmp/F265-GLM-draw-storage-handoff.md` assigns each file the other's blob and SHA-256. Actual identities are:

| Path | Git blob | SHA-256 |
|------|----------|---------|
| packages/core/src/waveform.ts | 96936dbf720891273f230a53e80b171c13128708 | ae101158628eb940a19c36051f91ae0230c86efc308b333d671d357f6cd6efd3 |
| packages/core/src/waveform.test.ts | 24e67ae41f9cb53cec31702294a6f8db0df9fca0 | 4b8e82cf629e03bdec416188939e78bb98e123c20b869a629320e779fd5b1a62 |

Generate each label from its explicit path. Preserve the original handoff as a failed attempt and write a corrected repair handoff for the new tree. Correct any repeated swapped labels in private progress by appending a correction.

## Smells

None.

## Nitpicks

None.

## Verified clean

Supplied tuple and grid paths perform scalar writes and return the supplied reference. The shared grid emitter allocates its result only when output is absent. Both grid helpers use that meaningful allocation/reset implementation. Extrema intervals, NaN handling, earliest ties, finite pitch checks, adaptive pixel doubling, floors and default time geometry retain their existing behavior. Optional styles are additive and default explicitly. Existing readout/caliper policy is unchanged. The delta is exactly the two assigned files. No public entrypoint, native, worker, serving, tolerance or gate changes occur.

## Limitations and handoff

This is a bounded prerequisite review, not F-265 completion. Preparation, full-resolution rendering, group fit, label/grid placement, decimation, wire production, page/worker routes and required acceptance remain open. No browser, GPU, heap/RSS/timing, security, CSP or probe acquisition ran. Root owns the final review after GLM repairs these findings. No integration, commit or merge is approved.
