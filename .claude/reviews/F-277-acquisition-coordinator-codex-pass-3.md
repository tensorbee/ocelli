# F-277 future collector observer review, pass 3

Date: 2026-11-16. Reviewer: Codex /root/review_f279. Repair author: root Codex.

**1 defect, 0 smells, 0 nitpicks.** The intended fast-success observation repair works. One adjacent abort-order regression needs correction before future collector readiness. User instruction remains resume implementation and defer measurements. No clean review or repair grants acquisition.

Exact reviewed source SHA-256 before and after controls: `65f28da2956212495a0ae8a7506cb7872b96e5d5b7b3c8e092c3713fff7a18e5`. Own source reconstruction replaces only supervise with its prior function and exactly reproduces the previously clean `b8e4d9dd7a62b2ebca69e939ab5b109a7f49c15a293a84af4dcff63734874400`. Thus no other identity, lifecycle, numerical, validity or derivation rule changed.

Own fake-only control program `/private/tmp/S48-F277-independent-pass3-fake-controls.py` returned actual exit 0. Log and detailed old/current outcomes are `/private/tmp/S48-F277-independent-pass3-fake-controls.log` and `/private/tmp/S48-F277-independent-pass3-fake-results.json`. The import is non-main, observe is replaced by an inert function, the clock is fixed and processes are plain fake objects. No subprocess, viewer, benchmark, HWM/memory collector, sampler thread, browser, GPU or build ran. No actual numeric result or prior measurement value was inspected.

## D1: known abort conditions are checked after the new observation

At supervise's entry, the new code calls poll/observe/poll before checking INTERRUPTED or the pair/session deadlines. The prior code checked all three before doing any host observation. Own comparative fake controls set SIGTERM before entry, or set each deadline already expired. Each current invocation still called observe once before returning the correct abort outcome. Each prior invocation returned the same outcome without any observation.

This matters for timely owned cleanup: observe calls three host commands through sh, each with a 120-second timeout. An already-known interrupt or expired budget can now undertake this additional work before returning to end_group. The finding is the deterministic ordering change for a condition already true at entry, not a requirement to recover from arbitrary OS failures or to redesign observation cancellation.

Minimum fix: check the existing interrupt/session-budget/pair-budget conditions before the new immediate observation, and preserve those same checks in the subsequent wait loop. Only a non-aborted live pair should enter that initial observation. Keep the fast-success observation before the first wait. Add the comparative pending-interrupt and already-expired-deadline controls so they assert zero observation calls and the original abort outcome. No numerical criterion should change.

## Confirmed repair and boundaries

The fast-success fake process returns from its first wait without TimeoutExpired. The new code records one observation with pairAliveBefore true, where the prior code records none. The longer fake process raises two TimeoutExpired events then completes. It records one observation and retains the three waits. A failed fake observation sets the existing failed flag, preserving downstream invalidity. Pending interruption and both budgets still return the correct reason, subject to D1's additional work before doing so.

The source retains both sides of liveness metadata and makes no continuous-coverage claim. A pair already finished before the first poll can still be invalid because no live sample was established, which is an honest limit rather than permission to invent one. No validity condition was relaxed and no timeout-only observation is being relabelled as continuously live evidence.

The prior invalid AC1 group remains invalid and preserved. This source review does not accept it retroactively, infer a baseline, select values or authorize a rerun. The third pair was not run in that invalid group according to root's supplied diagnostic context. This reviewer did not inspect its values. The fixed baseline/derivation rules and nonzero invalid outcomes remain unchanged.

Only this temporary review and inert control artifacts were written. No source, index, product file, canonical record or prior witness was changed. Measurement deferral remains in force. Root's final future-readiness review and any later explicit acquisition grant remain separate.
