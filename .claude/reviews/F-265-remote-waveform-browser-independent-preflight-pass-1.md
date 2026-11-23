# F-265 first remote waveform browser preflight, pass 1

Result: 2 defects, 2 smells, 0 nitpicks. Correct the actual control label and trace discriminator before execution.

Reviewed `/private/tmp/F265-remote-waveform-browser-draft.mjs`, SHA-256 `0078e36bbc8b36c4b4616a798a829a866ef5d7448df1e018dd302681e86d7717`, for frozen first consumer `8c05d6ad01710253c0d7acd5203d9b9d34e0ef65`. This is external unexecuted source with F265_REPO supplied as assigned. No actual native/browser results were acquired by the reviewer.

## D1. Actual amplitude button has a different minus glyph

The draft requests exact accessible name `Amplitude -` using ASCII hyphen. The actual source button at page.html:4987 is `Amplitude −`, U+2212. The locator will time out before remote acquisition. Use the actual existing label, without force clicking or changing product text.

## D2. Fully white pixel requirement rejects valid antialiased traces

The remote source default lineWidth is1 device pixel. Its horizontal plateau is drawn at its natural fractional y with no provider half-pixel alignment. The first lane's plateau y is .2 times integer canvas height, which need not put a1-pixel stroke at a full-coverage pixel centre. A five-row band can therefore contain a legitimate white stroke only as partially covered RGB, with no exact255/255/255 pixel. The current all255 predicate can reject a correct draw.

Reuse the already accepted local waveform observation: positive equal green/blue, red at least green and opaque alpha in the expected .6h trace strip, plus the off-trace .4h blue-free strip and yellow label witness. This preserves the existing instrument sensitivity and does not invent a tolerance or change trace geometry. Do not widen the product stroke merely to make this first-view test pass, since remote interactions are not implemented here.

## S1. Prove the local view is distinct before baseline capture

The comment promises a distinct held local view, but no precondition asserts amplitudeScale0.5 after the minus control and two RAFs. Add that literal condition and a drained owner RAF before recording view/bitmap. Otherwise a no-op local control/default view can satisfy a later equality comparison without testing modified-view preservation.

## S2. Prove the remote overlay is gone after local restoration

The restored observation checks remoteDisplayed false and compares the local canvas's complete bytes, but not the remote wrapper. A remote overlay left visible over a perfectly retained local canvas could pass. Require remoteWrap.hidden and zero child elements, as in the already reviewed local/remote return instrument. Keep the remote-side attached/unhidden canvas assertion as well.

## Other source conclusions

The wholly synthetic General ECG Part10 has matching meta/dataset SOP/instance UID, study/series/instance matching the upstream and native16-bit signed channel-fastest data. Three channels at500Hz and501 samples contain0, then500 plateau, then1000 with sensitivity.001/correction1/baseline0, giving0/.5/1mV. Shared default fitting uses a zero-inclusive range1000uV and1.25 factor, so the plateau is at laneTop+.6h. These source/draw golds agree with the existing accepted local fixture and contain no full clinical IOD claim.

Remote selection uses actual folder/local waveform controls, QIDO study/series/instance buttons, validated-fetched state and explicit Display. The native waveform is requested from the synthetic DICOMweb upstream, not the native local `/waveform` HTTP route. One parseCount and exact channel metadata/actual device extent are asserted from observed READY, and a real successful drawn acknowledgement is counted. The actual adopted renderer canvas must be attached/unhidden before pixels are observed.

The transparent Worker observer forwards original argument/transfer lists. Its page-to-render kind sequence is exactly stage/show/ecg-view, excluding image Scroll/packed commands/Settle, and the decoder request list is frame0 once. Those are useful first-path routing assertions. Local waveform HTTP count stays1, distinguishing retained local-source restoration from record reacquisition. It does not alone establish all AC23 buffer/adapter observations or a transferred-record count inside the MessagePort.

Local restoration checks actual held owner and view reference identity, serialized view, unchanged load token and complete local canvas byte array, not merely a four-pixel resemblance. With S1/S2 strengthened, those demonstrate the intended modified local view under the visible local source rather than just retained underlying bytes. Remote interaction/readout/caliper, resizing and never-blanks AC28 remain explicitly outside this source-path slice.

Upstream CORS origin matches the selected actual viewer port. Helper module import is guarded against running its own browser suite. Nested cleanup reaches browser, viewer, upstream and temporary synthetic directory on failure. Page errors are checked after restoration. No fake pixel, forced click, new rendering arithmetic or performance measurement is introduced.

Read-only source/domain preflight. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
