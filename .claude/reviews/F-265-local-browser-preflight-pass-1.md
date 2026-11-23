# F-265 local first-draw browser harness independent preflight

Reviewed ROOT-authored draft `/private/tmp/F265-local-page-controls/waveform-browser-first.mjs`, SHA-256 `580c4ed5947072d940fb177fe997e5bf0bbbe4d08b1688e300c72c173d166a1e`. Read-only source preflight against the native wire/layout and approved draw literals. No execution, browser/native/build, measurement or product/index/browser-draft edits. This reviews a different author's instrument, not acceptance of my page candidate. The e66 page still has its separately reported material first-draw-result and queued-wheel gaps.

Result: **3 defects, 1 smaller issue, 0 nitpicks**. The intended synthetic fixture and numeric plateau are sound, but the draft is not yet a reliable first-draw/return instrument.

## D1. Exact grayscale trace predicate rejects valid white-over-grid antialiasing

The middle plateau is500uV in a group range1000. For lane height h, the zero line is laneBottom and the trace is at laneTop+0.6h, as the draft correctly computes. But500uV is also a MAJOR amplitude-grid level. The implementation paints that red grid before the1-device-pixel white trace. At ordinary fractional/integer stroke-centre coordinates, the white stroke is antialiased and blends with the red underneath. Valid trace pixels then have R>G=B>0, not R=G=B. The draft's exact `strip[i] === strip[i+1] === strip[i+2]` requirement can falsely reject a correctly drawn trace.

A concrete integer-centred1px stroke has partial coverage on adjacent pixel rows. Red grid under white partial coverage leaves a red residual. All three lanes cannot generally align the chosen0.6h location to ideal half-pixel centres for a common integer canvas height. The5px strip does not solve the colour predicate, since the plateau is horizontal throughout its middle and has no vertical trace section there.

Use a literal foreground discriminator that accounts for the closed background: this region's background is black, grid is red with blue0, and labels are outside it. Requiring a positive white blue component with the expected G=B and R>=G permits white antialiasing over red without inventing a numeric tolerance. Alternatively compare against a separately acquired grid-only picture with an explicitly controlled unchanged view. Do not widen a coordinate tolerance or change the feature's default line width to make this instrument pass. Root should acquire actual pixels after the repair and preserve a no-trace negative control.

## D2. Image-return predicate can pass with the waveform bitmap still present

The page deliberately keeps vp.paintedImage as the preceding local OT image while a waveform owns the canvas. On return, clearing signalDisplayed can therefore satisfy `!signalDisplayed && paintedImage.info.modality === 'OT'` before any ordinary image has actually painted. A faulty path that merely clears ownership and returns without restoring the image can pass this check and the later empty-errors assertion. The draft claims actual image return, so this is a wrong-reason green.

After the image click, require actual ordinary backing and pixel evidence. This fixture is4x4, normal-fit and all stored128 with LINEAR_EXACT127.5/255, giving display128 by C.11.2.1.3.2. A successful normal-fit image return restores a4x4 source backing, and its sample pixel should be opaque(128,128,128,255). The waveform backing was cell-sized, so checking both its correct new extent and a grey pixel discriminates retirement without repaint. Use captured current source/selection identity as well, not only the retained old paintedImage. This adds normal-fit first-slice evidence without claiming one-to-one or deferred ECG controls.

## S1. Server cleanup is skipped if browser.close rejects

In the finally block, browser.close is awaited before stopViewer with no nested finally. A browser-close error prevents stopViewer from running and can leave the fixture's native server alive after a failed observation. Wrap browser cleanup in a try/finally whose finally always stops the viewer. This changes no product behavior or evidence scope.

## Independently checked positive fixture facts

- No patient attributes are generated. Synthetic instance/series ids, fixed labels and modality strings only.
- General ECG storage9.1.2 is admitted. Three channel-fastest SS16 streams,501samples at500Hz, sensitivity0.001mV, correction1 and baseline0 produce channel-major0/.5/1mV under the shared calibration rule. The data length is3006bytes, already even.
- The middle plateau becomes500uV in the draw's fixed voltage group, and the union is zero-inclusive0..1000uV. laneBottom-500*h/(1000*1.25)=laneTop+0.6h. The strip45..55percent is away from both endpoint transitions.
- Two ordinary OT instances in one larger series make the initial ordinary series larger than the singleton ECG series, avoiding auto-open of ECG before thumbnail request census. The script still verifies actual paintedImage before selecting ECG.
- Header/file construction uses the existing fixture element helpers, one Part10 preamble/meta and explicit little-endian words. These are deliberately minimal transfer/reader fixtures, not a full clinical-IOD conformance assertion.
- Held-id request census meaningfully checks no waveform/preview request for the ECG thumbnail and one later waveform load. It does not by itself establish pointer, resize, caliper, readout, stale-load or remote-waveform behavior.

The draft remains unchanged and unexecuted. Root must repair/review the instrument and use a matched accepted page/native/Core build before claiming actual browser acceptance.

## D3. Directory input rejects FilePayload-array before product observation

Root verified the installed Playwright coreBundle.js20147 rejects FilePayload arrays for the actual #folder[webkitdirectory] input. The draft uses that unsupported form, so it fails before the intended product observation. Use a temporary directory containing only these synthetic files and setInputFiles(directoryPath), with directory cleanup in finally. The disposable worktree also needs its existing ignored benchmark dependency link, since it lacks tools/bench/node_modules. This is a harness setup correction, not product acceptance. This finding incorporates root's inspected installed-library evidence and the draft's actual directory-input call, not an executed browser acquisition by this reviewer.
