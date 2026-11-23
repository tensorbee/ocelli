# F-265 component B decimation independent source review, pass1

Frozen full tree **cac97371c23339d4715726c9e506e1b04ebac321** over clean A3f8599f925c469c81019adc8a1d3d7e632021425e, worktree `/private/tmp/ocelli-s48-f265-glm`. Read immutable two-file delta, approved decimation clarification, author handoff/receipts and independently reviewed root control source. No execution, product/index edits, tests, builds, native/browser/GPU, performance/security acquisition, GLM or subagents by this reviewer.

**1 defect, 1 smaller issue, 0 nitpicks.** No additional material decimation-source error found. Repair the introduced test type error and batching constraint. This does not approve whole F265 or actual canvas/browser behavior.

## D1. New spike fixture fails workspace TypeScript checking

waveform.test.ts1900 infers Array.from's alternating1/-1 result as an array of literal union1|-1. Assigning-9 at1901 therefore produces TS2322. Root's saved `/private/tmp/F265-root-decimation-checks/all-types.log` records the actual `npm run typecheck` failure at that exact assignment. This is a newly introduced changed-test compile defect, not a host or unrelated workspace issue.

Declare the fixture as number[] or otherwise widen its intended element type explicitly before planting the spike. Preserve all literal sample values and golds. The author core-only no-emit check excludes this test path and does not establish workspace type success. No tolerance or implementation math change is required.

## S1. Global-index/repeat control requires per-lane stroke batching

At1967 to 1971, the repeated-draw test requires exactly four white stroke point arrays, one per lane per draw. The approved contract permits multiple same-style lane subpaths to share one stroke. Such a valid batching implementation would return two stroke arrays containing separateM subpaths and fail this test for an unapproved reason.

Capture each draw's new trace observations and compare its ordered original-channel subpath/vertex stream, without fixing the count or grouping of stroke calls. Preserve the M break between lanes, exact coordinates and no-new-measurement assertion. Do not weaken selected-index/NaN cardinality controls or add a source batching rule merely to satisfy this control.

## Source and boundary assessment

Visible-centre bounds use binary searches over the actual monotone mapped x coordinates within the accepted full-resolution boundary range. Padding positions participate in the count. Decimation begins strictly above2*deviceWidth. Exact threshold and zero-visible-centre crossing windows stay on the accepted full-resolution path. Fractional width includes ceil(width) columns with the final right bound min(column+1,width).

Each column consumes a half-open interval of original samples with x<right and calls the one existing extrema scan using the prepared output tuple. Results are original GLOBAL buffer indices, ordered by index rather than min/max value, and equal extrema emit once. The channelStart conversion is applied only when reconstructing time, while sample lookup and intervening-gap scans stay global. The helper resets prior vertex per lane and per draw, preventing cross-channel connections or stale redraw state.

At most one left and one right outside neighbor are emitted outside column accounting. Original sample indices between emitted vertices are scanned for NaN. empty/all-padding columns therefore cannot silently bridge to the next finite extremum. A NaN selected outside neighbor also resets connectivity. No extra vertex is emitted merely to represent each finite run, preserving the2*ceil(width)+2 bound. Ordered selected intervals keep the gap scan disjoint rather than repeatedly scanning the entire preceding record.

The unpanned1000/100 alternating fixture legitimately selects200 vertices. column3 selects original30 then35 and catches the planted-9. The permanent fractional fixture has fs8/offset-0.125 and visible count8 at width2.5, selecting indices1,2,5,6,8 plus right neighbor9. Its sample1 is exactlyx0, so no left neighbor is required. The expected y coordinates85/92/93/88/86/81 follow the prepared[-60,60] range and baseline90. These independently justify the author's corrected fixture expectation rather than accepting a changed gold solely because it passed.

The separate NaN fixture selects1/3/9/10 with M/M/M/L. The outside-gap fixture scans NaN1 between left neighbor0 and selected2, and NaN8 before right neighbor9, so both resumes areM. The zero-centre case retains indices0/1 at x-100/400. The constant two-channel case uses global starts0/10 and baselines yielding y90/300 respectively. Correcting test types/grouping must preserve these numeric facts.

## Allocation, preservation and receipts

Only prepared scalar fields are added. Successful draw uses the existing caller-owned extrema tuple and scalar loops. The new stroke helper centralizes actual x/y emission plus gap logic, not a forwarding-only wrapper. It allocates no arrays, subarrays, closures, labels or full samples. Grid/label/preparation ownership and parser/readout/caliper source are unchanged. Existing101 test bytes are retained as a prefix, followed by7 new cases.

Author receipts report108 units, all15 immutable A3 diagnostics, lint and core-only types passing with stable source hashes. Root separately reports108 permanent plus38 independent functional controls and lint passing. Those are inspected author/root evidence, not reviewer execution. Root's workspace type failure is retained as D1 and cannot be overridden by the narrower green core receipt. The old A3 independent semantic RED3/5 is distinct from setup/compiler failures and shows selected decimation obligations missing from the prior source. No new mutation or test was run here.

Public exports/serving, producers, page/worker/remote lifecycle, actual browser pixels/DPR, source-to-artifact/cross-target and measured allocation remain open. This component supplies source/recording-command behavior only.

Immutable SHA256 values:

- waveform.ts: `2f14c36224208c0161bf411a4bf457bcea0e09e9cae2df0799796a0365d34404`.
- waveform.test.ts: `aaae8c6c11751a54cab5ed3cf8e67ec969c779bd8b0727cf8c288e9fd3eff232`.
