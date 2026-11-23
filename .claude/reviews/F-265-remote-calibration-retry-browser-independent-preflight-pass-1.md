# F265 remote calibration retry browser preflight

Current disposition: **0D / 0S / 0N**. The corrected draft is ready for an ordinary functional browser run. This is source and fixture preflight only, not an execution result or F265 acceptance.

## Identity and scope

Reviewed `/private/tmp/F265-remote-calibration-retry-browser-draft.mjs`, SHA256 `a1eb119942ace4830b4707e06f08d82cd0c71bd47e8bdcd1cc851f477ce56221`.

The accepted starting browser is `examples/folder-viewer/tests/browser/remote-waveform.mjs`, SHA256 `cf77742294f4aed6483d9f58b18f3725b8e7ec2ec1711bb5960d71ca55696f27`. Native and worker ownership contracts were inspected from immutable provider tree `f4afe152b7bf9b50ac8255728d8a849fd24ccd61`. The draft is coordinator-authored. No product or index files were changed, and no browser, native tests, builds or measurements were run by this reviewer.

## Fixture and expected outcome

The overflow object uses admitted Ambulatory ECG SOP Class, instance `2.25.265006`, series `2.25.265002`, three channels, 501 SS16 samples per channel, all stored values 32767, sensitivity `1e38`, correction 1, baseline 0 and mV units. Calibration yields `3.2767e42`, finite in f64 and outside finite f32. It must refuse as `waveform-calibration`. The ordinary valid refetch retains its independently defined finite values and must produce a third successful remote waveform with parseCount 1.

The coordinator's separate pydicom receipt `/private/tmp/F265-AC9-fixture-validation.json` confirms the generated fixture's relevant fields. That receipt was inspected, not re-executed. This review does not claim full IOD conformance from the listed attributes alone.

## Consumer and ownership discriminators

The corrected draft uses the supported Show Local transition before the invalid fetch. It retains the physical worker pair while releasing its displayed remote owner. Display is therefore reached through the actual enabled UI rather than a forced click or a new replacement semantic.

The refusal assertion requires the actual decode-worker status to be unsuccessful, code `waveform-calibration`, staged false and poisoned false. It also requires no successful ready/drawn event, the same worker-pair object, unchanged full local RGBA bytes and backing dimensions, identical committed record and view objects, unchanged serialized view contents, and actual visible positive canvas extent with opacity/CSS visibility checked. These jointly discriminate an untouched prior committed local presentation from retained flags alone.

Resource release is tested compositionally. Native waveform staging clears its owned body slot before propagating preparation failure. The worker then records nativeOwned false and ticket zero. Its later release no-op cannot repair a leaked native body slot. A valid stage on the same physical pair must allocate and complete, so the successful refetch would detect that leak. This is a source-qualified discriminator, not a direct allocation measurement or an executed result.

The same-pair valid retry requires third ready publication, all three trace lanes, parseCounts `[1,1,1]`, and no extra local `/waveform` requests. Existing caliper and prior-source controls remain part of the draft.

## Resolved preflight issues and limits

The original draft attempted Display while a prior remote owner still existed. That control was unreachable through the supported UI. The corrected draft explicitly returns to the committed local signal first. The subsequent revision also strengthens the refusal witness with serialized view contents, saved backing dimensions and physical visibility. Both issues are closed in the pinned draft.

The bounded UI assertion deliberately requires the native calibration code to appear in the actual page message. Current generic staging-failure wording may fail this assertion. It is a spec-based expected discriminator and must not be weakened to the current generic message.

No claim is made that the browser has run, that the body leak mutant has run, or that AC9/full F265 has passed. The intended next action is the coordinator's controlled functional run and any separately reviewed product correction it exposes.
