# F265 resize browser independent review, pass 1

**3D / 0S / 0N.** Repair these browser controls before execution is credited. No browser result or AC28 acceptance is established by this review.

## Identity and scope

Reviewed immutable full tree `2c84a21c2c1b9a5ab33210e892a8bbd14ab69fef` over `b3da18af85d582240213fb914267c4220b496f33` in `/private/tmp/ocelli-s48-f265-resize-browser-glm`. Exactly one changed path, `examples/folder-viewer/tests/browser/remote-waveform.mjs`, 124 additions and 3 removals. Git blob `4f1e5e9fd119754de252529f221adf0de99cd585`, SHA256 `5366f3322e6305df670fb4f2281a205f74834774b607aac810b5af00e2af989e`.

Inspected the full literal delta, relevant preserved controls, task and local handoff. No source/index edits, browser execution, native builds, measurements or delegated work. Author syntax/lint success is attributed evidence only. Author explicitly reports no browser execution.

## D1. The resize invalidates the preserved local full-RGBA comparison setup

The page starts at 1100x800 (line 98), changes to 960x700 (242), and never restores the original viewport before Show Local (338). The preserved assertion at 342-349 compares the local canvas's complete buffer with the original pre-resize bitmap, including exact byte length. A correct local relayout redraws the held record at its new backing extent. Its bytes cannot be required to equal the old extent's buffer.

Restore 1100x800 while the remote waveform still owns presentation. Require the actual return-resize request/ACK and current attached-canvas pixels at the restored native extent before Show Local. Keep the original local record/view/load/full-RGBA gold unchanged. Do not replace it with a partial comparison or skip it.

## D2. Main-thread RAF counting is not a render-worker completion barrier

Lines 319-329 wait six page RAF callbacks, then sample the unchanged-resize reply/draw counts. Main-thread animation callbacks do not prove that the render worker has processed its queued resize or that its reply was delivered. A wrongly delayed drawn:true can occur after the sample and pass this negative observation. The handoff's claim that this drains the worker FIFO is unsupported.

After allowing the existing page layout/RAF slot to enqueue any real resize, post a uniquely identified status RPC to that same real render worker and await its successful matching response through the already observed `__remoteWFStatus` channel. Use the existing `remoteNextRpcId` authority. Then inspect the unchanged draw counts/replies. Preserve the qualification that a same-size public notify need not actually enqueue a resize, so this is not proof that a forced identical request was processed. Keep that forced-request contract in worker unit coverage.

## D3. The pixel poll does not bind its ACK to the current resize operation

The poll at 247-265 accepts the latest reply solely by source generation, intent, frame and canvas extent. It never requires `ack.id` to equal the actual resize post's ID. The separately collected last request and last ACK at 268-285 are likewise not correlated. A prior successful resize for the same source/intent/frame can satisfy the poll before a newer operation is acknowledged. This becomes directly reachable when implementing D1's return resize: the prior changed-size ACK still has the same identities and its old canvas remains attached until the new ACK.

Capture the actual newly queued resize request after each layout change, qualified by source/pair, current integer CSS dimensions, DPR and accepted view. Require its exact ID in the success ACK and require those captured dimensions to match the current desired cell geometry, then qualify current placeholder extent and trace pixels. The Node assertions must also compare request and ACK IDs. Reuse this for both outward and return resize. Do not infer a new ACK from stale same-generation state.

## Preserved correct scope and limits

The literal plateau expectation is consistent with the accepted fixture: stored 500 calibrated at .001 mV gives .5 mV, default-fit position .6 of each lane, and the accepted amplitude offset -20*DPR moves that trace by +20*DPR device pixels. The new extent recomputes lane height while retaining the accepted view. The delta retains existing scalar/caliper golds, AC9 refusal/refetch controls, same-pair assertions, parseCount 1, no extra decode/HTTP and no image commands/settle. It does not implement refusal/cohort-fault injection or change the native/worker/page providers.

The browser is intentionally pending matched provider completion. These findings concern the tests' setup and causal evidence, not observed product failures. Repairs must preserve the original golds and require actual operation-qualified completion. Whole F265 and AC28 remain open.
