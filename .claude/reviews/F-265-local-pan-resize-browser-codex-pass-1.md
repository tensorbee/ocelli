# F-265 extra pan and resize browser preflight

Result: 1 defect, 1 smell, 0 nitpicks. Repair the resize gold before execution.

Reviewed `/private/tmp/F265-controls-extra-browser.mjs`, SHA-256 `0ed828cbaa531b6aece29341e3bf902c6645d9772254d365159a0790952d691d`, against canonical browser blob `d87bfbbb1f91cac675704f4945c1da50f9494485` in accepted tree `ca7a821d6f45661ef81d74c722dabb2964200389`. Authority is canonical F-265 plan blob `d9bdce910baa9e92d2354fa42fb28e15bcd882f3`, particularly Scope7, AC16, AC17 and AC19. The DICOM skills' fixture independence rule applies. This review checks source only, not browser execution.

## D1. Resize plateau gold omits the lane baseline shift

Draft lines208-211 assert the calibrated negative1.5mV plateau at `(lane + .8) * h`. The native fixture has calibrated values positive0.5mV at sample0 and negative1.5mV thereafter. The approved lane geometry uses zero-inclusive lane minimum negative1.5, group range2 and factor1.25. Therefore:

- `base = h / (2 * 1.25) = .4h per mV`.
- Baseline is `(lane + 1)h + (-1.5) * .4h = (lane + .4)h`.
- At amplitude scale1, the negative1.5mV plateau is `(lane + .4)h - (-1.5) * .4h = (lane + 1)h`.

The .8h band has no such trace. A correct renderer can fail this draft. This is a fixture arithmetic error, not a reason to change rendering or tolerance. The shared provider source confirms the approved baseline and placement equation at waveform.ts:1007-1008 and :958.

The coordinator's proposed lane-bottom band is mathematically correct. Clamping its five-pixel strip to canvas bounds includes the final lane's clipped stroke. An interior plateau gives a cleaner cross-browser discriminator. One option preserves this same calibrated record and nonempty caliper: invoke actual Amplitude minus and assert scale0.5 BEFORE starting the caliper gesture. Baseline remains `(lane + .4)h`, and the plateau becomes `(lane + .4)h + .3h = (lane + .7)h`, safely inside every lane. Caliper sample values and their absolute1s/2mV deltas remain unchanged. Record the resulting view before resize and assert it is preserved. Another option is separately resize the original Trace synthetic record at its established .6h plateau, taking the no-new-request baseline after the legitimate source change. Do not silently change the .8 gold or present this draft as previously executed.

## S1. Establish nonempty point text before testing pan retirement

At :172 the real mouse moves into the canvas and immediately presses. At :178 only the empty post-pan text is asserted. If browser point readout is absent altogether, that assertion can pass without exercising retirement. Assert nonempty `#ecg-readout` after the initial mouse move and before pressing. This makes the later empty assertion discriminate the stated behavior. The resize branch already proves a nonempty caliper before resize. Explicit nonempty point text there would also clarify that both outputs were retired rather than only the caliper.

## Other source checks

The real pan is correctly expressed in CSS coordinates and compared against the approved device mapping. For50 CSS pixels right and20 down, device deltas are `50 * owner.width / box.width` and `20 * owner.height / box.height`. Time start decreases by `50 * span / box.width`, and amplitude offset decreases by `20 * owner.height / box.height`. The draft captures pre-pan dimensions/view, uses actual mouse capture/down/move/up, checks both resulting view axes and compares the waveform request count. A no-op pan cannot satisfy those nonzero changes. DPR1 and the waveform canvas's untransformed placement make these assertions consistent with the chosen exact coordinates. The controls do not claim a new calibrated-value derivation from screen movement.

Resize retains the actual owner by reference, captures the entire scalar view before resizing, waits for changed prepared dimensions and drained RAF, then checks canvas pixels and both output retirements. Successful RAF dispatch is not being substituted for actual trace pixels. The white-trace discriminator requires positive equal green/blue with opaque alpha and red at least green, separating it from the red grid, brown baseline and yellow labels in the central horizontal strip. Those positives become useful after D1 fixes the vertical position. The existing optional omit-white-trace mode remains a meaningful negative control for this kind of assertion.

Actual DOM IDs and selectors agree with ca7: `.cell.active canvas.view`, `#ecg-readout`, `#ecg-caliper-readout`, `#ecg-controls` and its named buttons. Waiting for the specific Caliper synthetic owner prevents confusing a prior source with the new record. The caliper uses actual pointer events with sample500 at `500/501` of canvas width. Its source500Hz and calibrated endpoints independently support1s and2mV. Resize starts only after that nonempty caliper has been asserted. The subsequent Escape and ordinary-image return checks retain prior behavior and exact image pixel golds.

The no-new-record assertions compare `/waveform` requests after the relevant current source is loaded. They prove no additional record HTTP acquisition, not absence of every possible HTTP request. Temporary synthetic files, browser and viewer cleanup remain protected by nested `finally`, so a failed assertion or browser-close failure cannot skip later viewer/directory cleanup. `F265_REPO` must be set as assigned for this draft outside its repository-relative location. No new source or tolerance changes are requested by the harness.

No worktree, product or index edits. No builds, tests, browser, native, security, performance, measurement, GLM or nested-agent execution. Only this requested report was written. Coordinator's earlier successful ca7 controls browser receipt is separate and does not certify these new additions.
