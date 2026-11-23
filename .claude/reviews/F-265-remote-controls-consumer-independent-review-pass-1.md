# F265 remote interactive consumer independent review, pass 1

Result: **2 defects, 0 smells, 0 nitpicks. Changes required.**

Reviewed immutable tree `4b8e9cbd4acac5b2dae11d4b8b9464d75c1cee62` against `6ccd72e8179a80ddaf31e0a425b0b7202f9dd333`. Scope is exactly `examples/folder-viewer/src/page.html`, `page-remote.test.ts` and `page-waveform.test.ts`. Page blob is `6556ddbd7c73351d5374b4fdd575510a512c65fc`, remote test blob `62a77cb8946d5ae496aeefcb4713c8839c6af6b6`, local waveform test blob `191374d422646732c1697975d6b362b213add841`. Canonical F265 plan SHA-256 at review is `0e81ea02ee94379e64e8ab66cf3282282caeee83dbc529ff3ca47b91c2178560`.

## D1. Direct cohort disposal leaves waveform input resources alive

`page.html:3510-3541`, `remotePairDisposeAll`, retires the image `drag.remote`, clears protocol work and terminates workers, but bypasses `remoteShutdownOwner` and never clears the waveform input. It assigns `remoteOwner = null` before disposing the captured owner. Consequently an already displayed remote waveform with an active captured pan or caliper retains `waveform.gesture`, pointer capture, its SVG overlay and UI ownership/output after direct disposal. Removing protocol pending entries prevents ACK publication, but does not release these DOM/input resources. This is reachable through the direct page destructor without assuming that visibility or lost capture fired first, including a retained page lifecycle.

Call `remoteClearWaveformInput(owner.vp, owner.waveform)` while the source and pair are still addressable, before nulling `remoteOwner` and before terminating pairs. Preserve existing image gesture handling and generation-owned shutdown rules.

Permanent actual-function control: display waveform, build the real controls, enable Caliper and begin/move a captured pointer, queue a batch and retain an old button callback, leave document visibility `visible`, then call actual `remotePairDisposeAll`. Assert one owned capture release, null gesture/point/UI state, removed overlay and cleared toolbar ownership, empty pairs/pending/batch and cancelled RAF. Invoke a saved RAF/callback and deliver a former ACK to prove no revival or post. Do not use visibility changes as the cleanup mechanism. Existing image-destructor positive controls must remain intact.

## D2. Negative caliper differences pass the required result boundary

`page.html:2914-2919`, `remoteWaveformResult`, accepts any finite `deltaSeconds` and `deltaValue`. The canonical final worker protocol section 3 explicitly requires nonnegative differences. The actual shared producer, `packages/core/src/waveform.ts:1381-1382` in the reviewed tree, returns `Math.abs(index1-index0)/samplingFrequency` and `Math.abs(value1-value0)`. A current, correctly shaped and tuple-qualified ACK with either difference negative therefore passes validation and is printed as a measurement at `page.html:2922-2925`.

Require both caliper differences to be nonnegative. Keep signed readout time/value valid. Add two current-ACK controls with an outstanding caliper request, one negative time difference and one negative value difference. Assert the existing named draw refusal and no adoption of the malformed output, while retaining the displayed bitmap. Include zero-difference acceptance and signed ordinary readout values to prevent an overbroad positivity restriction.

## Other reviewed combinations

The single physical toolbar moves under the forced-visible, scrollable Source panel and restores to its saved inspector parent. Metadata remains plain renderer-owned channel/view data, without fake local headers, samples or copied calibration arithmetic. Per-build UI identity retires detached controls across active-cell and visibility ABA while allowing the current controls to survive their own choices. Source/show/generation/intent qualification and queue-time choice retirement prevent old draw/readout ACKs from publishing after a new choice. The literal `ecg-view` ACK kind and `drawn:true` first-publication gate remain present.

The input map uses actual READY device extent divided by the actual displayed canvas rectangle, with no extra DPR or placeholder-canvas factor. Wheel uses the approved literal magnitude and Ctrl/Shift axes, with fixed amplitude zero lines. Captured pan uses device deltas, and caliper sends start/end points to the shared renderer rather than calculating values in the page. Geometry choices clear stale points and overlays. Ordinary release, source failure, active-cell switch, layout hiding, visibility hiding, Escape, pointer cancellation and lost capture have explicit input retirement paths. The direct destructor in D1 is the missed consumer.

View/point snapshots are built outside the existing single pair RAF. The new path posts `ecg-view`, without image packed commands, Scroll or Settle. Existing B2 image catalogue/window handling and local waveform drawing math are unchanged by this component. The local test delta supplies the newly reached remote helper dependencies rather than weakening existing expected values.

## Evidence and limits

Read-only source review and caller tracing only. Read the author handoff and `/private/tmp/F265-remote-controls-receipts/results.json`. Author reports 402 scoped CPU controls, lint, all workspace types, inline syntax and diff checks passing, with the old-source wheel semantic failure preserved separately from fixture setup failures. Those are attributed receipts, not reviewer executions. No product/index edits, builds, tests, native/browser/GLM execution, measurements or nested agents were performed. Actual integrated interactive browser proof remains pending. Resize AC28 remains separately open. This review does not approve the whole feature or either unresolved defect.
