# F-241 native and domain source closure review, pass 2

**Reviewed**: exact composed tree `56769be3d05edf96d15ead9413985869153b1275` against feature base `bcb40b67de72f7682c7499105e0a81e369389726`, closing native pass1 over `ed45b99a9c99804df2437df4edf8f3278cfdd681` and the subsequent AC11 investigation over `16f7da1039d12643479b2684ce463021e801fca0`.

**Author / reviewer**: root authored the native production repairs. Independent reviewer `/root/review_benchmark_checkpoint` authored none of those production changes. This is the native/domain half of the whole-F241 source closure. It is not a whole-sprint review or feature acceptance.

**Result**: 0 defects, 0 smells, 0 nitpicks within the reviewed source scope. The native source findings are closed. Deferred acceptance work remains open.

## Review identity and source bridge

The read-only frozen-object inventory is retained at `/private/tmp/F241-whole-native-pass-2-source-hashes.json`. It records SHA256 for91 assigned changed text paths, including Rust/Cargo, native Folder code, Python corpus/audit providers, synthetic generator/gold declarations, manifest and pixel-pipeline documentation. Exactly five assigned files differ from native pass1: MP4 scan, CPU raster, render CPU tests, Session and video.rs. Their changes were read in full. All other assigned text paths are byte-identical to the bounded pass1 material. The52 committed synthetic fixture checksum entries checked in pass1 remain the same source material.

All24 changed benchmark paths are byte-identical to the exact ed45 benchmark source approved in pass4. The five frontend closure files are byte-identical to the separately independently reviewed e366 repair. These equalities were recomputed from Git objects, not inferred from worktree branch names or handoff prose. There is no unexplained additional native/provider delta in this composition.

Independence exclusions remain explicit: this reviewer does not approve the authored `video_playback_composition_test.mjs`, `BenchmarkWriterCompositionTests` class, multi-PPS synthetic fixture/two regressions, original converted-admission regression, or three backstop-flush regressions. Their independent test reviews belong to `/root/folder_browser_harness`. The native test-only review and subsequent root-authored production/test repair reviews are retained separately. Reading those receipts does not turn this pass into self-approval of test material.

## Closed findings

### Pass1 D1: configured AVC parameter sets

`seed_avcc_record` now walks every declared SPS followed by every declared PPS. Wire counts bound the loops. Checked offset advances, bounded slices and native parameter parsing precede each installation. The second PPS therefore reaches the actual later IDR slice parser, and the older-target plan sees the discard flag before crossing that picture. Multiple SPS entries no longer mislocate the PPS array. Earlier valid entries deliberately survive a later malformed record, and the caller's comment now states that policy. In-band parameter sets are still considered in decode order and can replace configured IDs.

The independent native repair review at `/private/tmp/F241-native-closure-repair-independent-review.md` covers this production change and the root-authored adjacent material. Its reviewed MP4 hash `3186b25dda9a6b17148796c8a80c86c5e74f414073d19feeaf5b8bfcf3e2acde` matches5676 exactly. Root's original compiled semantic RED and repaired actual demux/plan controls remain distinct evidence. No host encoder is needed for that synthetic planning control, and it is not a browser-decodability claim.

### Pass1 D2: converted raster source admission

The low-level converted raster no longer calls `reserve_source`. It validates the converted source and both required scratch planes before an idle success can return. Missing RGB or selected linear-interpolation storage refuses without drawing or growing storage. The new source validator accepts finite converted overshoot without clipping while refusing empty/overflowing grids, incorrect triple counts and nonfinite channels. The actual Session caller validates the committed source and explicitly reserves it before invoking the raster, matching the existing caller/reservation split.

Root's settled-small-source/larger-request refusal and linear-scratch recovery controls were independently reviewed by the other reviewer. The pixel-copy/window/map/byte-sink tail remains unchanged, so this repair changes admission rather than colour arithmetic or clipping. MP4, renderer, render tests and Session hashes match their independently reviewed repair. The source contract is about the low-level raster's backing owners. It does not claim that opening or adopting a larger source, decoder callbacks, JS objects or every upstream process operation allocates nothing.

### Subsequent AC11 finding: completed flush outcome consumed twice

The exact final video.rs production repair is an observational `record.outcome.clone()` in `Waits::after_flush`. A completed result stays settled until the owning `take`, or until that show's direct-return cleanup removes its record. Thus the non-flush-plan backstop can observe an already completed success, return unit success, and let `show_until` consume the same own result. It no longer invents Superseded or temporarily reopens commit permission. A refusal keeps its own code/message, and an in-flight target still returns AwaitCopy and settles through its original resolver. Missing-record, NoOutput and epoch qualification remain unchanged.

The planned-flush caller still returns its observed outcome directly and outer show cleanup removes its own record. The backstop caller still reaches the final owning take. No new wake, source mutation, decoder plan or deadline was added. Success cloning has no pixel allocation. A cloned refusal may own a String, so no universal allocation-free claim is inferred.

The other reviewer's independent source/test verdict at `/private/tmp/F241-flush-outcome-repair-independent-review.md` covers the exact repaired video.rs hash `97c679f844557a1fc056d2f30ddc8b50d61f7e72f25e9a5b28faa8aa55b75a62`, which matches5676. Its unchanged glue hash also matches the prior review. This reviewer excludes the three authored regressions from self-approval.

## Preserved provider and dependency contracts

Pass1's unchanged native/DICOM/plane/query coverage remains applicable by exact hashes: one native pixel-conversion owner, unclipped committed RGB, final-byte clipping only, the48-byte Folder envelope's exact tuple/grid/depth/length validation, charged source/frame leases and post-reservation source-owner checks, strict kind2 identity/body composition, foreign-ticket preservation, open-intent ownership, source-epoch/generation callback fencing and close-after-copy behavior. Queries still borrow actual committed RGB and preserve epoch/frame/revision correlation without superseding an open. Region geometry/statistics and scratch-capacity accounting retain their reviewed providers.

Cargo feature/dependency material, codec registry behavior, ordinary-image path guards, corpus/native-audit source binding and scoped historical colour documentation are unchanged. No tolerance, baseline, arithmetic formula or recorded budget was widened by these repairs. The frontend cine retirement repair and candidate/public prose retain their independently reviewed bytes. The separate benchmark source approval remains valid for its unchanged production material, with the authored-test exclusions above.

## Evidence and remaining acceptance

This pass executed read-only Git-object diffs, SHA256 identity checks and review-bridge assertions only, own exit0. It ran no Cargo, browser/GPU, native build, decoder/encoder, real sampler, timing/RSS/HWM acquisition, security/CSP suite or broad gate. No tracked source, canonical review record or sprint documentation was edited.

Root's receipts were read separately and are not relabelled as tests rerun by this reviewer:

- Old native source plus the desired-contract regressions compiled, then failed semantically at the multi-PPS flag/plan, unreserved draw and completed-flush ownership assertions.
- Repaired native receipts report227 video-worker library tests passed,26 render CPU tests passed, clippy success and a fresh release video wasm artifact of3,068,107 bytes. Artifact size/build evidence is distinct from performance acquisition and from the full AC21 base/tip/symbol inventory.
- `/private/tmp/F241-flush-union-functional-5676/results.json` reports Core build exit0 and actual full library Chrome command exit0 with stable source hashes. The corresponding run has92 passing functional controls. This is the repaired runtime observation after the retained16f7 AC11 failure, not deletion or reclassification of that failure.
- Prior candidate/reference and native compatibility receipts retain their declared scored versus unmeasured rows. They are not evidence that unavailable rows passed or that all feature acceptance is finished.

The source implementation and functional evidence do not complete F-241 acceptance. Actual Safari runtime remains unperformed because its automation setup is unavailable. Quiet-machine performance acquisitions remain deferred, including AC13 callback cine timing, AC22 base/tip image-subject regressions, AC23 first-frame/FPS/seeks/owned-process RSS, AC24 measured seek-versus-fresh-decode30 bound and AC25 same-host cornerstone video comparison. Registered instruments and source-level fake-clock controls are not substitute measurements. The final release-size/graph/symbol evidence and the complete acceptance ledger must retain their actual individual status rather than being inferred from this source verdict. Full feature/sprint verification and whole-sprint review also remain separate.

## Handoff

Native/domain source closure is clean at5676 within the stated coverage and independence boundaries. Frontend, common CLI/CI/public documentation and authored regression-test review remain the other reviewer's independently recorded scope. Root should preserve the exact reviewed source hashes in any final staged composition, retain the original RED/runtime failures and repaired receipts, and account for every still-unperformed acceptance item. This report does not authorize a feature-complete, merged, sprint-complete or performance-better-than-reference claim.
