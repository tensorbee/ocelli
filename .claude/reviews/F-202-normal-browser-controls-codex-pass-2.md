# F-202 normal browser controls independent review, pass 2

Current result: 0 defects, 0 smells, 0 nitpicks. One coordinator-found test defect in the preceding source is closed.

Reviewed immutable tree `3a4a00db1dbd395f3fe1a56858775e3b929c7ae0` against `4828d1250be37f35d82ae40d1292605599de3b6c`. The sole changed path is examples/folder-viewer/tests/browser/remote-display.mjs, now blob `fba412db2d6ac4d2bd2cc485c282f2200d21f462`. Production remains the reviewed `54a62928907c6a8139da161f3658b268dde717c9` source. The earlier review report is preserved unchanged.

Historical D1, found by the coordinator: localState read nonexistent flipX and flipY fields. Actual blankViewport uses flipH and flipV at page.html:1697. Equality of the undefined old fields could not detect local flip-state loss. I missed this in pass 1, whose model-preservation description must not be read as evidence that flips were covered.

The repair reads flipH and flipV and adds zoomMode, invert, activePreset and windowIndex beside the existing committed window, camera and image fields. Before capturing the reference state, it clicks the real rotate, horizontal-flip and vertical-flip controls, then explicitly asserts rotation 90 and both flips true. The handlers at page.html:2864-2889 mutate these same fields synchronously. These positive setup assertions prevent an unrecognized selector, ineffective handler or wrong property name from silently passing preservation checks. Existing deep comparisons after fetch, Display and Show local now require the nondefault transforms to survive both normal-worker publications and releases. The added presentation fields also participate in those comparisons, without claiming that each was changed from its default.

The exact renderer-WASM hold, both actual quadrant RGBA controls, same-cohort assertion and cancellation race are unchanged. No product behavior, expected pixel tolerance or gate changed.

Read-only independent source review. The coordinator's `/private/tmp/F202-root-normal-browser-local-transform-controls/results.json` records own_exit 0, matching before/after test SHA256 `22afcb8bea7aa2980cfb9fa8572c6eece8bf846e8ed7337df0c4766aaf915776`, and production tree 54a. I read this receipt but performed no browser or test execution. Controller pass 3 remains unaffected. This bounded repair does not establish all F-202 acceptance controls or an independent runtime result.
