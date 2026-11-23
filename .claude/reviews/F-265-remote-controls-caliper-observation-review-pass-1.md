# F265 remote caliper observation review, pass 1

Result: **1 test observation defect, 0 additional product defects established. Proposed current-ACK plus visible-output wait is appropriate.**

Reviewed failing log `/private/tmp/S48-aa0-interactive-browser/remote-controls-DPR1.log`, the browser's historical ACK predicate and actual consumer functions in frozen `99179698f284732fb04a1cb9a51a31c1631daa47`. Root reports exact pan pixel polling passes in this execution. The next failure is the immediate final caliper text assertion, with only toolbar button text present.

The observer appends every worker ecg-view ACK, including replies intentionally retired by the page. Its historical `.some` does not establish that the final current page choice adopted a result. At normal pointerup, `remoteWaveformUp` calls `remoteWaveformMove` again. That clears both displayed outputs and queues a fresh choice, then the final up queues the coalesced current batch. `remoteNextChoice` removes older pending ecg-view callbacks. Thus an earlier move ACK may already satisfy the observer's historical1s/2mV predicate while the page correctly awaits the newer final choice and its output remains blank.

The current pointerleave path clears the hover readout, retains caliper points and queues another current view. It does not independently erase the caliper request. The observed blank text therefore does not by itself prove lost measurement state, nor does the presence of an old native ACK prove successful page adoption.

Replace the historical predicate with a bounded wait for the latest posted ecg-view request ID's true successful drawn ACK, requiring channel0, deltaSeconds1, deltaValue2 and unit mV, together with the visible current `#ecg-caliper-readout` containing `1 s, 2 mV`. Qualify against the current remote source/visible controls rather than a detached old output. Keep the final existing regex assertion, original drag geometry and all numerical golds. The normal finite timeout remains an unresolved failure if adoption never occurs. No fixed delay, relaxed value or protocol change is warranted.

This checks two independent observations: the current native worker result and the page's actual accepted UI sink. It remains stronger than waiting on an owner view or any historical reply. Save the original failure and source identity. The corrected predicate must undergo source preflight and actual execution before claiming success.

Read-only source and receipt assessment only. No runtime/tests, builds, native/browser/GLM execution, product/index edits, measurements or nested agents. The proposal is a test synchronization correction. It does not yet establish product correctness or whole-feature acceptance.
