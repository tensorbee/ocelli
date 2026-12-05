# F-295 independent Linux review, pass 1

**Reviewed**: implementation tree `6dc64352b0a1ecb4875dd68a8f6c59b4aba72318` against design base `70d7f4604cddc29319ed2e3fbfea558caa13a037`. The earlier supplied tree `2cfc07537fc1fd3caf0646f57d288beb6385cdfb` has the same implementation, before the two suite-registration additions.
**Author / reviewer**: Root integrator / independent Linux worker `/root/f276_pyramid`. The reviewer authored none of the F-295 product or instrument changes. Root repairs started after the findings below and are outside this pass.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 and AC2 were challenged through the actual sampler phase barrier and
the actual synthetic-session and paired-session controllers. Browser and
OS transports were substituted with deterministic controls. No real
browser, GPU or macOS process measurement ran in this review.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node .claude/scratch/F-295-review-sampler.mjs` | Sampler copied from the reviewed tree, only OS command transport substituted | Now | 0, assertions reproduced an accepted sample collected before the phase |
| `node .claude/scratch/F-295-review-controller.mjs` | Synthetic-session controller copied from the reviewed tree, browser and sampler transports substituted | Now | 0, six accepted sessions each dispatched 150 keys but presented no frame transition |
| `node --test tools/bench/tests/paths_test.mjs` with approved subprocess access | Reviewed two suite-registration additions | Now | 0, all 9 named cases passed |
| Same registration command in the restricted sandbox | Same registration source | Now | 0 but only one file-level case reported. This is not counted as execution of the nine controls |

Commands used task-local Node 24.13.0. The copied review modules remain
under `.claude/scratch` and preserve the reviewed controller source while
the author repairs the product files.

## Defects

### D1, an in-flight pre-phase collection qualifies the next phase

**Where**: `tools/bench/src/comparison_run.mjs`, `startProcessSampler`,
the product timestamp append and `sampleAfter`. Also
`tools/bench/src/comparison_memory.mjs`, phase sample selection.

**What**: The receipt timestamps a sample after the footprint command
returns. `sampleAfter(at)` checks only this completion timestamp. A
collection that started before a phase boundary can therefore satisfy
the barrier and be attributed to the later phase.

**Why it is wrong**: The approved F-295 state-transition contract requires
a complete product sample inside the phase interval. In particular, a
pre-release observation cannot establish post-release process bytes.

**Evidence**: The actual sampler's substituted footprint transport captured
10 bytes before the phase at approximately 0.369 ms and was held pending.
The new phase began at approximately 15.456 ms, with its simulated current
footprint now 500 bytes. Returning the pending command timestamped its
old value at approximately 15.996 ms. `sampleAfter(phaseStart)` accepted
that 10-byte sample for the new phase. The control checked each timestamp
ordering and the exact retained value.

**Scope and regression**: This affects first-paint, workload and release
phase attribution. Record collection start and end, require the collection
to begin after the requested boundary, and require both endpoints within
the qualifying phase. Add the deferred in-flight control to the standing
sampler suite and a receipt validator control. This is a reproduced
instrument defect, not a claim about an observed macOS measurement.

### D2, dispatching keys qualifies scrolling without presenting new frames

**Where**: `tools/bench/src/comparison_run.mjs`,
`measureSyntheticMemorySession`, scroll phase acceptance.

**What**: The scroll phase requires at least 120 key dispatches and no
reported blank frame. It never checks the presented-frame count, a
settled physical frame identity, or matching settled workload across
the two sides. A visible first frame that never responds to scrolling
can qualify as the scroll workload.

**Why it is wrong**: F-295 AC1 requires matched permitted stack actions
and settled frames. Command dispatch is distinct from physical
presentation. A memory comparison with one static first frame and one
working scroll path does not exercise equal product content.

**Evidence**: The actual synthetic-session and paired-session controllers
accepted a scroll result with 150 keys, one observed frame and no blank
observations in all six sessions. The one frame is the initially visible
image, so there were zero frame transitions. All 54 window commands and
six actor closures still completed, and the paired summary was accepted.
The standing scroll observer can produce this count when ArrowDown
events leave the initial image visible and unchanged.

**Scope and regression**: Preserve and check physical presentation
receipts through the measured controllers, refuse no-transition and
unsettled or mismatched selected-frame controls, and acquire an actual
browser negative control with ignored scroll input when the exclusive
slot is available. The reproduced controller acceptance used substituted
browser/OS transports. No real browser rendering result is claimed.

## Smells

None in this bounded pass.

## Nitpicks

None.

## Verified clean

Inspected synthetic mode selection, equipped-environment refusal, separate
report ownership and refusal-before-measurement routing. The synthetic
controller launches fresh actors and closes them in finally. The six-session
control observed each close. Product process inventory combines browser
CDP inventory and the browser's OS descendants with the native Ocelli
process, while infrastructure bytes remain separate. Source review of
release paths retains named cache confirmations instead of treating an
unmeasured store as zero. New memory-suite registration is present in both
exact runner lists and the independent nine-case registration run passes.

## Limitations and handoff

Root has acknowledged D1 and is repairing its timestamps and validator.
D2 was sent with its independent controller reproducer. Both repairs need
a fresh independent pass. Root owns actual release/browser controls after
F-203 releases the device slot. The approved macOS footprint collector,
three measured pairs, workload matching and attribution findings remain
unperformed acceptance. No new checkout deletion was reviewed or executed.
This report does not qualify AC1, AC2 or AC3 or complete the story.
