# F-277 instrument review, Codex pass 1

Date: 2026-11-15
Author: GLM
Reviewer: Codex root
Scope: instrument-only checkpoint in /private/tmp/ocelli-s48-f277, base 0ef9aec095c0b825c9d78c7e816f5486e3112984. Product prototype remains parked. No baseline measurement or optimization acceptance is claimed.

## Counts

2 defects, 0 smells, 0 nits.

## Defects

1. The exported changedTreeVerdict can approve a baseline that the approved AC1 explicitly rejects. Independent direct invocation with all three base differences equal to 268435455, one byte below the fixed floor, and all three changed differences equal to 4194304 returns verdict pass, slack 4194305 and threshold 8388609. The helper computes baseDiagnosis but ignores floorMet and upperBoundInvalid. AC1 requires a valid under-floor observation to return to the coordinator, never to authorize the optimization. Reject invalid base diagnoses before producing any AC2 pass. Add this exact control and preserve the valid arithmetic cases. This does not change the floor, slack or resolution formula.
2. caseValidityFailures accepts a changed final budget. An otherwise valid recorded no-window case with heldBefore.budget 536870912 and heldAfter.budget 1 returns an empty failure list. The runner already captures the final budget but never validates it. The approved protocol requires the actual held budget to agree with OCELLI_CACHE_MIB=512. Check both recorded censuses and add a control for each. Preserve the recorded actual value, do not replace it with the expected value.

## Evidence

The permanent pure test command node --test tools/bench/tests/viewer_auto_window_peak_test.mjs exited 0 with 9 tests passing. Independent node --input-type=module invocations of the exported helpers exited 0 and produced the invalid pass and empty failure list above. These observations use fabricated record objects only. No viewer was started, no HWM was acquired, no pixel output was examined, and no GPU or browser resource was used.

## Handoff

GLM owns the two instrument repairs and meaningful pure regression controls. Keep the product prototype parked until a reviewed instrument and three valid pre-change paired baseline observations exist. All measurement and full-story acceptance criteria remain outstanding. The existing workflow already requires specification-derived tests and separate acceptance claims. The missed step was challenging invalid baseline and final census combinations before calling the instrument ready.
