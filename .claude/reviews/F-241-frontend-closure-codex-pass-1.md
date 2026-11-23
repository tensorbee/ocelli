# F-241 frontend closure independent review

**Reviewed**: frozen tree `e3662502a50240bff067543349c9762151b37f8d` against `ed45b99a9c99804df2437df4edf8f3278cfdd681`. Exactly five changed paths: `packages/core/src/video.ts`, `video.test.ts`, README, Folder use.html and more.html. Exact SHA256 values are retained in `/private/tmp/F241-frontend-independent-source-hashes.json`.

**Author / reviewer**: `/root/folder_browser_harness` authored this repair and its permanent regression. Independent reviewer `/root/review_benchmark_checkpoint` authored none of the five-path delta.

**Result**: 0 defects, 0 smells, 0 nitpicks. This component repair is approvable at the exact reviewed tree. It is not whole-feature or sprint acceptance, and does not close the separate native findings.

## Verified behavior and test sensitivity

The success continuation at `video.ts:1858` now checks both `#playing` and its captured run identity immediately after the show Promise settles. It returns before either shared `#lateFrames` or `#schedule` is modified. Pause without restart is covered by the playing check. Pause/play and active rate restart create a new run ID and are covered by the identity check. The post-timer and rejection paths already qualify those same boundaries and remain unchanged. A retired success still completes its own historical show through the existing acceptance path, but cannot re-anchor the successor's schedule or produce a phantom late frame. The guard precedes every new shared-state write in that continuation, and no await separates the check from the writes.

The new regression holds delivery only after FakeWorker has actually accepted and stamped show1. It starts a replacement run, lets that run accept its own show1, then delivers the historical success between replacement deadlines. Both pause/play and rate restart require the successor's correct next PTS deadline, zero phantom late count and no extra worker post for an identical selected-frame request. This exercises the actual scheduling class and accepted-history handling, rather than replacing the schedule with a model.

Independent execution in `/private/tmp/F241-frontend-independent-CPU`:

- Full exact `video.test.ts`:210 passed, own exit0. `/private/tmp/F241-frontend-independent-video-CPU.log`.
- Same new regression over exact old ed45 production:2 semantic failures,208 intentionally unselected tests, own exit1. Both stop at shownIndex1 instead of2 at the successor deadline. `/private/tmp/F241-frontend-independent-old-source-RED.log`.
- Restored exact e366 production, same selected regression:2 passed,208 intentionally unselected tests, own exit0. `/private/tmp/F241-frontend-independent-restored-GREEN.log`.

Old-source substitution occurred only in the isolated CPU copy and was restored from the frozen Git object. No shared source was mutated. Test-runner durations and virtual-timer values are not performance acquisitions.

## Public prose checks

All added or materially changed sentences in the three prose files were read against the frozen source and existing native seam. The descriptions distinguish the unintegrated candidate from acceptance, H.264 and browser-supported HEVC from all known transfer syntaxes, MP4/MPEG-TS from broader container support, and native Folder plane upload/conversion/preview from public library worker conversion and transferred-canvas publication. MPEG-2, unsupported formats/colour and browser decoder refusals remain explicit. Safari and timing/memory acceptance are stated as unperformed.

The D-32 VideoFrame exception replaces the false blanket no-JavaScript-object statement without claiming public pixel export. The ordinary-image native decoding statements are scoped so they no longer erase the hybrid video path. The general DICOMweb sink's missing commit export is distinguished from the video-specific bounded native input entry. The new video API names resolve to actual exported `loadVideo`/`VideoSource` controls. Numeric LINEAR presentation and raw converted RGB readout/area units match implementation. The wasm gate sentence matches the source dispatch that builds render/decode/video packs, checks graph and size budgets, and lints the video target. These dispatch/source claims were inspected without running those gates or policy checks.

Historical ordinary-image benchmark paragraphs were retained rather than silently reattributed to video. No new browser/profile completeness, measurement result, merged status or story completion claim is introduced.

## Limits and handoff

Read-only review of the exact five-path delta. No Cargo, browser, GPU, native build, encoder, sampler, timing/RSS/HWM acquisition, security/CSP suite or broad gate ran. No tracked source, documentation or sprint record was edited. CPU Vitest used the installed toolchain with one worker and caching disabled. No tolerance, threshold, baseline or gate changed.

Root's Rust closure repairs remain a separate review assignment. The final composed tree must retain these reviewed bytes, preserve the independent native-test review, and pass its applicable verification before any merge or feature completion claim.
