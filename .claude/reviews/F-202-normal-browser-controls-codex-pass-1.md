# F-202 normal browser controls independent review

Result: 0 defects, 0 smells, 0 nitpicks.

Reviewed immutable tree `4828d1250be37f35d82ae40d1292605599de3b6c` against controller freeze `54a62928907c6a8139da161f3658b268dde717c9`. The difference is exclusively two browser files:

- remote-display.mjs blob `a46db7840ecf541fe34ca980a1eb7daacb930976`
- dicomweb.mjs blob `3a1797725eddf4f7f852d1193830ade5cfdb4a69`

The new normal-worker control builds synthetic in-memory Part 10 quadrant images, discovers and fetches through the existing synthetic DICOMweb upstream, and uses the actual Display and Show local actions. Its expected bytes follow the declared LINEAR_EXACT centre 127.5 and width 255. Stored 0,64,128,255 remain those bytes for MONOCHROME2 and become 255,191,127,0 for MONOCHROME1. Interior quadrant samples avoid boundary interpolation. The harness copies the real transferred canvas solely for test observation and compares all four RGBA channels. A status sentence or worker-generation assertion alone cannot satisfy this pixel control.

The first sequence requires inverse A and identity B to publish through the same spawn, with Show local between them. Captured local series, view, camera, committed window, painted identity and annotation/document collections must stay equal through fetch, Display and release. This is model preservation and a limited corners-hidden check. It does not claim a before/after local raster comparison, computed visibility for every local painter, nonempty annotation persistence, DPR/layout integration or all acceptance controls.

The race at remote-display.mjs:174-211 uses a test-only HTTP relay, with no replacement worker or native exports. The hold matches exactly `/lib/ocelli-wasm/ocelli_wasm_bg.wasm`. It requires an observed held request and count 1, decode generation 1 before cancellation, and decode generation 2 for B before releasing the renderer initialization hold. Thus merely waiting, holding a prefetch, or cancelling before A acquires its decoder cannot pass. After release it requires identity B's real RGBA and both role generations 2. The old A renderer response must pass through actual queued worker initialization and page cleanup for this to succeed. The hold is released in finally and browser/viewer/upstream are owned and closed.

The dicomweb.mjs delta updates the exact staged prompt and narrows its fetch-only scope statement. It does not relax the local preservation or stale-response checks, or silently claim that the fetch-only suite exercised Display.

Read-only source review. The coordinator's `/private/tmp/F202-root-normal-display-browser-startup-fixed/results.json` records own_exit 0. I read that receipt but did not execute Chrome, native tools or tests and do not count it as an independent run. The reviewed controls establish a meaningful bounded frame-0 browser test, not full F-202 acceptance, security, performance or trap evidence.
