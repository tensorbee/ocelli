# F265 remote pan observation review, pass 1

Result: **1 test observation defect, 0 additional product defects established. Exact pixel polling is required before attributing this failure to pan logic.**

Reviewed `/private/tmp/F265-controls-pan-diagnostic.mjs`, SHA-256 `524c658313f51df7989a13e6329e3d333976767143d2ae1b308795c38d02a9fa`, diagnostic log SHA-256 `2e35e101a54be745c4d6949eba3f707e7d2fea66f552253f70538d0cf51c55f1`, and draft SHA-256 `2a0fe6cf6434e73b608b2bec317305c0d7e93c9504227dfab054e008aa1022c4`. Source inspection includes the actual shared draw/preflight and renderer draw-then-ACK sequence. Root identifies its current matched product as f4 and harness as339. This review does not relabel the original failed execution.

## Observation boundary

The renderer calls shared drawWaveform synchronously, computes optional shared readout/caliper results, then posts the true ecg-view ACK. This proves completed provider operations against its owned OffscreenCanvas. It does not fence the HTML placeholder's bitmap update. The [WHATWG HTML canvas specification](https://html.spec.whatwg.org/multipage/canvas.html#the-offscreencanvas-interface) places delivery to the placeholder in the owning agent's rendering-update steps. Receiving the worker message and reading the main-thread placeholder are separate observations, without a guarantee that the latter has caught up at ACK arrival.

The diagnostic reports correct last request28 view `timeStart:-.621`, `amplitudeOffset:-20`, and its true ACK, while the observed midcanvas trace rows remain120-122,323-325,526-528 on a668x609 canvas. Those are the original .6-lane plateau rows. The expected new rows are shifted downward20 device pixels. This is consistent with a stale placeholder read. It is not by itself evidence that the new pixels eventually appear or that product pan is correct.

## Required bounded test repair

Keep the current ID-matched true ACK and exact desired-view precondition. Then poll the same actual attached, visible current-source canvas for the unchanged final pan pixel predicate: three plateaus at .6-lane positions plus20*dpr. Retain the final strict assertion and existing finite harness timeout. Do not introduce a fixed delay, broaden colour/position tolerances, substitute owner.view for pixels or skip the pan assertion. The old rows are separated by20 device pixels at DPR1 from the narrow existing bands, so unchanged painting cannot satisfy this predicate.

If the expected pixels appear within the normal bounded wait, that isolates this particular failure to observation ordering. If the wait times out, preserve the failure as unresolved product/integration evidence and inspect source/extent/context ownership rather than extending the timeout to force success. Apply the same ACK-versus-placeholder distinction to other new immediate post-ACK pixel checks as needed, with each existing final gold unchanged.

No source/index/product changes, runtime/tests, builds, native/browser/GLM execution, measurements or nested agents. The browser's actual eventual result remains root-owned and pending. Source/spec review supports the pixel-wait correction, not an unobserved passing browser claim.
