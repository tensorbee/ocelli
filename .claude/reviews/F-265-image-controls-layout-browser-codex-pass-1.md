# F-265 image controls and layout browser preflight, pass 1

Result: 1 defect, 1 smell, 0 nitpicks. Repair the refusal baseline precondition before accepting execution evidence for this draft.

Reviewed `/private/tmp/F265-layout-held-record-browser-diagnostic.mjs`, SHA-256 `93b06e7f106c7f74566cf24348dc2de43592a36f7cccef22ba6ff5fbb5dc7529`, against the previously reviewed cross-feature browser and frozen combined source92ef. This is source preflight only. The coordinator's prior layout setup failure caused by the still-open DICOMweb panel is preserved separately and is not counted as product behavior.

## D1. Refusal baseline may capture the preceding pan before its draw

After actual mouse pan, the new refusal block immediately captures `vp.dom.canvas.toDataURL()` at lines195-200. Pan queues signal RAF. No precondition drains that existing RAF before saving the bitmap. Each control observation subsequently awaits requestAnimationFrame, so a valid pending pan draw can change the bitmap during the first refusal check and falsely attribute that change to the refused Reset action.

Wait for the same committed current signal owner with no pending signal RAF before capturing the refusal owner/view/camera/bitmap baseline. Then keep the existing post-action frame wait. This is a setup ordering fix, not a product or tolerance change. The actual pan assertions still independently check its intended view changes.

## S1. Local camera snapshot omits scale and both pan fields

The refusal state arrays include rotation, flips, invert, windowChoice and zoomMode but omit scale, panX and panY. Include those scalars in both snapshots if the receipt claims a retained local-camera invariant across these image controls. The waveform view is already independently serialized. This addition does not require manufacturing new camera arithmetic or altering its current values.

## Other inspected behavior

The14 control cases target actual visible buttons: Reset, Fit, invert, rotate, both flips, one-to-one, cine, window/region, length/rectangle/text and key image. Each clears the status beforehand and requires the fresh exact named waveform refusal, eliminating a stale earlier sentence as a green. The owner reference, waveform view and actual bitmap checks supplement the fresh-status assertion. The test does not claim to exhaust every annotation/measurement control or establish all AC20 obligations merely from these14 cases.

The hide/reveal block closes the DICOMweb panel through the actual source button and waits for its hidden state before using the layout/inspector. It opens a real2-by1 layout, activates cell1 and selects the calibrated source, waits for actual committed signal and drained RAF, applies half amplitude through the control and captures owner/record/view plus the detached old button. Hiding through the actual1-by1 layout then checks cell hidden, retained exact owner/record, unchanged view, ineligible signalCurrent and retired UI/RAF/readiness. Invoking the detached old button cannot pass view equality if it mutates the retained source.

Reveal uses the actual2-by1 layout and reactivates cell1. It checks the same owner/record/view, renewed current qualification and an advanced load token, correctly reflecting the approved synchronous held-record rebind rather than requiring the old token unchanged. The final canvas observation asserts three independent interior .7h white trace bands for the calibrated negative1.5mV plateau at half amplitude. The pre-hide waveform-request count must remain unchanged. A refetched equivalent record cannot satisfy both reference and network invariants. This is committed-source retention evidence, not the separate pending-first-draw hide test.

The existing cross-feature remote-image pixel and visible-wrapper adoption checks, source UIDs, calibrated caliper, real pan/resize and ordinary-image return remain. Nested cleanup still reaches viewer, upstream and temporary-directory cleanup even if browser close fails. No clinical data or new source math is introduced.

Read-only external source review. No source/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this requested review report was written. No runtime result for this diagnostic is claimed by the reviewer.
