# F265 current caliper wait source preflight, pass 5

Result: **1 defect, 0 smells, 0 nitpicks. Current ACK qualification is repaired, but the promised visible sink check is missing.**

Reviewed `/private/tmp/F265-remote-controls-current-caliper-draft.mjs`, SHA-256 `5e895c8327ae1bb4a9caa8e45d7bc46933bc113cbb6c1ef8c86b9923f7f86bcd`, against accepted pan-poll draft SHA-256 `2335f1868fc4b86e7f48a31664ee2eb108b238505ffb354e438046cd9bfd55db`. The exact delta is limited to the current caliper wait and selecting its reported ACK.

## D1. Text presence does not establish the visible current caliper sink

The new predicate correctly selects the latest outgoing ecg-view request's ACK, checks current render generation/intent/frame and true drawn result, and requires the unchanged1s/2mV/channel0/unit gold. However its DOM condition only tests `document.getElementById("ecg-caliper-readout")?.textContent.includes(...)`. It does not check that this output is the current waveform UI output or that it is rendered. The proposed observation repair explicitly calls for a visible current sink. Text content can exist in a hidden toolbar or wrapper. The subsequent parent innerText assertion is not a general visibility guard when its target itself is unrendered.

Require the output to be owned by the current waveform UI and physically rendered, with its toolbar and remote wrapper unhidden. A nonempty output client rectangle or an equivalent actual visibility check can establish the DOM sink. Keep the same exact latest ACK/value conditions, drag geometry, normal timeout and final regex assertion. This is a test qualification fix, not a product, formula or tolerance change.

The previous historical ACK bug is otherwise addressed correctly, including current-ID selection for the reported result. All pan/source/value golds remain unchanged. No further source findings.

Source preflight only. No executions, product/index mutation, builds, native/browser/GLM work, measurements or nested agents. This report preserves the initial draft identity and does not claim an actual browser result.
