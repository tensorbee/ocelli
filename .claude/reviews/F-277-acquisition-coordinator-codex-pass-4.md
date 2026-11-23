# F-277 future collector observer review, pass 4

Date: 2026-11-16. Reviewer: Codex /root/review_f279. Repair author: root Codex.

**0 defects, 0 smells, 0 nitpicks.** Pass-3 D1 is closed. This is bounded future-helper readiness only. The operator's measurement deferral remains in force, and no acquisition grant follows from this review.

Exact source SHA-256 before and after controls: `1a19b01b2f3fa3f6bfeb799ee163056641a22b0c74ec9ab4022e23176aa9469c`. Own exact reconstruction removes only the three initial interrupt/session-budget/pair-budget checks before alive_before and reproduces prior SHA-256 `65f28da2956212495a0ae8a7506cb7872b96e5d5b7b3c8e092c3713fff7a18e5`. Thus this repair is exactly three added lines. The same checks inside the wait loop are unchanged.

Own fake-only program `/private/tmp/S48-F277-independent-pass4-fake-controls.py` returned actual exit 0. Log: `/private/tmp/S48-F277-independent-pass4-fake-controls.log`. Detailed results: `/private/tmp/S48-F277-independent-pass4-fake-results.json`. It adapts the retained pass-3 program without overwriting any earlier evidence. Every process, host observation and monotonic clock is inert. No real child, sampler thread, viewer, benchmark, HWM/memory collector, browser, GPU, build or acquisition was started, and no observation value was inspected.

The fast successful fake process records one discrete live observation before its first successful wait, with no TimeoutExpired. The longer fake process records one observation while completing after two timeouts. The failed-observation control retains failed true. Pending SIGTERM, expired pair budget and expired session budget each return the original abort reason with zero observation calls. This closes the deterministic pre-existing-abort ordering regression while preserving the intended short-pair repair.

No validity condition, source/binary pin, fixture identity, cleanup path, numeric criterion, derivation, retry policy or acceptance rule changed. The discrete observation remains explicitly distinct from continuous coverage. The earlier invalid AC1 group remains invalid and preserved. No baseline or prior figure is accepted retroactively, and nothing is rerun for nicer results.

No source, index, canonical record or prior witness was changed by this reviewer. Only temporary fake-control and review artifacts were written. Root final review and any later explicit measurement authorization remain separate. User instruction remains resume implementation and defer measurements.
