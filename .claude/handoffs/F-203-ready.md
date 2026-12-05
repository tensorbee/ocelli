# F-203 ready for integration

**Branch**: `work/f-203-codex`
**Base**: `70d7f4604cddc29319ed2e3fbfea558caa13a037`
**Head**: `c1f7d718962aa0ff2657a643eb6efa8be2fd95e2`
**Files touched**: .claude/reviews/F-203-mac-controls-pass-2.md, .claude/reviews/F-203-mac-independent-pass-3.md, .claude/reviews/F-203-mac-independent-pass-4.md, .claude/reviews/F-203-mac-independent-pass-5.md, .claude/reviews/F-203-remote-source-pass-1.md, README.md, crates/ocelli-wasm/src/volume.rs, docs/lld/cache.md, docs/lld/feature-availability.md, docs/lld/viewport.md, examples/folder-viewer/src/more.html, examples/folder-viewer/src/page-remote.test.ts, examples/folder-viewer/src/page-volume.test.ts, examples/folder-viewer/src/page-waveform.test.ts, examples/folder-viewer/src/page.html, examples/folder-viewer/src/use.html, examples/folder-viewer/src/volume-worker.js, examples/folder-viewer/src/volume-worker.test.ts, examples/folder-viewer/tests/browser/dicomweb.mjs, examples/folder-viewer/tests/browser/gpu_env.mjs, examples/folder-viewer/tests/browser/mpr.mjs, examples/folder-viewer/tests/browser/slab.mjs, packages/core/src/boundary.wasm.test.ts, packages/core/src/bulk.ts, packages/core/src/dicomweb-viewer.test.ts, packages/core/src/dicomweb-viewer.ts, scripts/pin_and_size_check.py, scripts/tests/test_pin_and_size_check.py
**Review**: F-203 Mac independent pass 5, clear
**Verify tree**: `957d2f9e8aff36ce4ce464471fcbb5e614f25c8b`

The full feature floor and approved Mac corpus passed. Chromium on Metal exercised bounded remote staging across panel browsing and a secondary slab refusal with retained pixels. The rebuilt WASM boundary passed 27 cases. Preserve the DICOMweb MPR capability in the F-294 product README during integration.
