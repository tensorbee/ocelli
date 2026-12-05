# F-260 ready for integration

**Branch**: `work/f-260-codex`
**Base**: `70d7f4604cddc29319ed2e3fbfea558caa13a037`
**Head**: `5be39ad5eaf870b564f5d1f867ea31844cefdfbb`
**Files touched**: .claude/reviews/F-260-mac-independent-pass-1.md, .claude/reviews/F-260-mac-independent-pass-2.md, crates/ocelli-dicom/src/conformance.rs, crates/ocelli-dicom/src/lib.rs, crates/ocelli-dicom/tests/conformance.rs, crates/ocelli-wasm/src/remote.rs, docs/lld/README.md, docs/lld/dicom-ingest.md, docs/lld/feature-availability.md, examples/folder-viewer/src/decode-worker.js, examples/folder-viewer/src/decode-worker.test.ts, examples/folder-viewer/src/more.html, examples/folder-viewer/src/page-remote.test.ts, examples/folder-viewer/src/page-waveform.test.ts, examples/folder-viewer/src/page.html, examples/folder-viewer/src/use.html, examples/folder-viewer/tests/browser/conformance.mjs, examples/folder-viewer/tests/browser/metadata.mjs, examples/folder-viewer/tests/preview.rs
**Review**: F-260 independent Mac pass 2, with independent LLD and refusal scope follow-ups, clear
**Verify tree**: `722f6d99929e3772be6dcbc6896c84dc686e85b5`

All 30 feature floor gates and the approved Mac corpus passed. The actual
Node WASM boundary passed 24 cases. Chromium passed local Checks, remote
metadata and adjacent remote display on the refreshed release worker.
Preserve the remote frame publication and quiet Checks scheduling when
merging the shared viewer page. Full receipts are under the canonical
ignored `.claude/scratch/F-260-Mac-evidence` directory.
