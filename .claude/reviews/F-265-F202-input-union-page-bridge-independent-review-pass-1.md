# F265/F202 input union and page bridge review pass1

Disposition:1D/0S/0N. Source-only review of frozen tree8be1d8480305fbd0aadbf1994bd379ebf9a29198 over5fc1eaebe6a9b581663ced386fdb45978bc6c10d. The root-authored bridge changes exactly page.html, page-remote.test.ts and page-waveform.test.ts. Page blob e9e28ca0eec43bc76c52ba6f49da25a350ccaac2, SHA2563b75d1917375b64722c0eba1f4ad2d6cf2398d900f7054bb1e805b4988766ff7. Page-waveform test SHA256676b2396c1e226aac4e5afc2db99058959f4105e1a17950cf5dccc44c8a91131.

## D1. Captured current waveform continuation leaves a newer pending Display alive

At page.html:7617, an actual matching captured waveform move calls signalPointerMove directly. The existing image gesture branch's remoteLocalAction check is bypassed. At7732, actual pointer-up similarly calls signalPointerUp, which delegates its final position to signalPointerMove. signalPointerMove at4922 validates current owner/gesture and changes timeStart/amplitudeOffset or caliper state without cancelling pending remote Display.

Concrete reachable schedule: a local waveform pointer is captured, another pointer or keyboard activates Display while that pointer remains held, then the original current pointer moves or releases at a different position. The waveform view changes after Display began but its older pending target remains alive and may later take over. This differs from stale callbacks and background drawing. The new pointer-down and control guards do not cover current continuations.

Independently reproduced under the parent's explicit permission for isolated CPU controls. Immutable8be page/test/core waveform bytes were copied into /private/tmp/F265-F202-bridge-independent-captured. Two controls establish actual capture through onPointerDown before creating the target, then call actual onPointerMove or onPointerUp. Both first prove timeStart changed, then fail expected remoteRelease once/actual0. The original background preservation control passes. Exact command used Node26.6.0 Vitest4.1.11 with --root on that mirror, --maxWorkers1 and --no-file-parallelism. Own exit1,2 intended failures+1 pass. Log /private/tmp/F265-F202-bridge-independent-captured.log. No live source/index mutation or browser/native work.

Required correction: gate admitted current captured user mutation after matching current owner/pointer/epoch and valid point, covering move and up delegation. Do not put an unconditional cancellation in hover/readout, wrong-pointer or pointercancel paths. Keep background drawing and stale controls non-authoritative.

## Bridge and merge audit

The strict sourceKind bridge accepts only native0/1 and requires waveform frames1 plus empty presets. It captures the actual acquired generation before metadata refusal releases it. owner.sourceKind is assigned only for the current source and forwarded on the renderer stage. Decode source already emits its checked native stage kind, and the renderer stage already requires it when canvas-bound. Existing image76-byte facts/aspect/catalogue contracts are unchanged.

Independently recomputed whole-tree accounting using immutable ls-tree maps, including modes, blobs and missing paths. Results match all three preparation records with zero unexpected nonconflict changes:

- 827a4df2: base383e, parents8b7ec1a7 and592dbe8f.2948 identical,20 F265-only,1 F202-only,2 two-sided page paths.
- 669edd6c: base8b7ec1a7, parents827a andbe8edeee.2966 identical,3 ours-only,2 renderer-only, no two-sided files.
- 5fc1eaeb: base592dbe8f, parents669e andfcbc.2947 identical,22 ours-only,2 two-sided page paths.

Independently reconstructed all10 first-merge page conflict resolutions, preserving the local waveform guard plus remote camera branch, combined lostcapture/pointerleave listeners, Fit activation exception and captured remote input before waveform hover. The expected full bytes equal actual827a. Reconstructed the4 later conflicts by retaining both local-waveform and remote-image guards, exact full bytes equal5fc. Both automatically merged page-remote test files equal their recorded auto-merge bytes. Independent audit receipts /private/tmp/F265-F202-bridge-independent-accounting.json and independent-resolutions.json. No provider/file loss identified in these compositions.

Known fcbc active-cell preset D1/readiness S1 are explicitly excluded here because independently repaired830 is not yet composed. This report does not imply those prior findings are closed in8be.

## Bounded acceptance and remaining implementation

Source-kind activation forwarding is the entire new waveform bridge. sourceKind1 still reaches the page's initial image Scroll at2999 before Show, while render-worker rejects image commands on waveform. The page also lacks waveform record/publication completion handling. These are explicitly deferred consumer work, confirmed by the coordinator, not counted as a second defect in this activation-only component. The next page ECG consumer owner must implement the waveform Show/decode/record completion and lifecycle route, preserving image controls and native authority. No complete remote waveform Display acceptance is implied.

No actual native preset/camera/waveform pixels, matched Core/WASM artifacts, browser reachability, full feature or sprint acceptance claimed. Root reports module units/lint/types separately, not executed by this reviewer. Only the expressly permitted isolated captured-input controls were run. No native/browser/build/security/performance/measurement/GLM acquisition, product/index writes or nested agents.
