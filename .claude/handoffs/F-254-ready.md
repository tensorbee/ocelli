# F-254 ready for integration

**Branch**: `work/f-254-codex`
**Base**: `01251959cb74362051ac8b8ef55b6fe506224a9d`
**Head**: `f9f162f1017635349a864700ae022b833faa32c8`
**Files touched**: .claude/handoffs/F-254-acceptance.md, .claude/reviews/F-254-ac11-independent-delta-pass-2.md, .claude/reviews/F-254-independent-combined-pass-2.md, .claude/reviews/F-254-independent-source-pass-1.md, README.md, bin/ocelli.sh, crates/ocelli-render/src/fusion.rs, crates/ocelli-render/src/graph.rs, crates/ocelli-render/tests/fusion.rs, crates/ocelli-volume/src/fusion.rs, crates/ocelli-volume/src/lib.rs, crates/ocelli-volume/tests/fusion.rs, crates/ocelli-wasm/src/canvas.rs, crates/ocelli-wasm/src/volume.rs, crates/ocelli-wasm/src/volume/fusion.rs, crates/ocelli-wasm/src/volume/fusion/draw.rs, crates/ocelli-wasm/src/volume/fusion/probe.rs, crates/ocelli-wasm/src/volume/fusion/stage.rs, docs/lld/README.md, docs/lld/benchmarks.md, docs/lld/feature-availability.md, docs/lld/render-graph.md, docs/lld/viewport.md, docs/lld/volumes.md, docs/runbooks/guard-verification.md, docs/sprints/BACKLOG.md, examples/folder-viewer/src/more.html, examples/folder-viewer/src/page-remote.test.ts, examples/folder-viewer/src/page-volume.test.ts, examples/folder-viewer/src/page-waveform.test.ts, examples/folder-viewer/src/page.html, examples/folder-viewer/src/use.html, examples/folder-viewer/src/volume-worker.js, examples/folder-viewer/src/volume-worker.test.ts, examples/folder-viewer/tests/browser/fusion.mjs, examples/folder-viewer/tests/browser/slab.mjs, scripts/guards/catalogue.py, scripts/pin_and_size_check.py, tools/bench/package.json, tools/bench/src/fusion_timing.mjs, tools/bench/src/runners/viewer_fusion_first_frame.mjs, tools/bench/src/runners/viewer_fusion_opacity_step.mjs, tools/bench/src/viewer_fusion_work.mjs, tools/bench/subjects.json, tools/bench/tests/viewer_fusion_work_test.mjs
**Review**: Pass 2, zero defects and smells, with a separate independent AC11 clearance.
**Verify tree**: `9c0735c7f1cb98a2b1271981234f2d41fde0ef0e`

The numbered disposition is in `.claude/handoffs/F-254-acceptance.md`.
The three tracked review reports preserve the prior defects, remediations
and limitations. The final registered viewer-browser gate at b33cfbe8
returned 0 with the historical slab failures cleared and the Tier A
fusion scheduled case green. A review-only commit follows that browser
source. No product or executable test path changed in it.

The approved AC16 alternative records both missing qualified idle-host
GPU timing observations. Physical Tier A and B functional receipts,
forced C refusal and native unsupported-format controls are recorded.
An otherwise-compatible physical GPU lacking the required fusion format
and WebGL2 device recreation were unavailable for direct observation.
The acceptance record retains those boundaries.

The 30-gate feature floor and approved corpus passed at the
verified tree. The corpus matched all 145 entries and the shuffled
MPEG-2 identity control passed. The ledger record and its required-corpus
assertion both returned 0. Release identities, worker selectors and
direct exit receipts are under the F-254 worktree's ignored scratch. The
coordinator owns the three-way merge, the integrated composition and
the integrated verification. F-257's per-cell remote selection and
F-258's named capture refusal on a pending or applied fused row need
attention when composing the page.
