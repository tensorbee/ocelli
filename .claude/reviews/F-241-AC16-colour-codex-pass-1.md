# F-241 AC16 colour harness independent review

Pass1 result: 0 defects, 1 smaller issue, 0 nitpicks. Standalone publication repair requested.

Reviewer: Codex folder_browser_harness. Author: Codex root. Reviewed the complete new examples/folder-viewer/tests/browser/video-colour.mjs at tree8140fc129403f6abdd1b7c6f765dcd82d6c9beab over096a9ad8a581d63be397798d51639aba6428fa93. File SHA256 is28383ebe851605b79b963333811f1c9bff6b60fc73f649dd241473fd294243b3. Exact snapshot is /private/tmp/F241-AC16-review-pass1-source.mjs. No product code changes are included.

## S1, a successful standalone run can discard its figures

observeColour requires binary and corpus, while output remains optional. The CLI awaits observeColour but does not print or retain its returned object. Omitting OCELLI_VIDEO_COLOUR_REPORT can therefore run the complete browser comparison successfully and record none of the required AC16 figures. Require an explicit report path for the CLI or publish its returned JSON. The exported function may still return its result to a caller that explicitly owns publication.

## Reviewed acceptance boundaries

Approved AC16 asks for the same frame through Chrome HTML video and the Ocelli converted frame, recording largest and mean per-channel differences without a scored limit. D14 forbids interpreting this as bit-exact reproducibility. This harness uses real Folder publication and the same encoded MP4 served at the browser's same-origin URL. Part10, gold and native audit stream/input digests bind those two inputs. No alternate decoder or rendering implementation is substituted.

The browser currentTime expression is a seek stimulus only. Every pair independently decodes its actual pixel marker and must equal the current loop index. Both sides require exactly64x64 RGBA. Ocelli also requires its physical primary canvas to be visible and its painted image to name the same index. Alpha and neutral-patch qualification reject transparent or opaque blank frame0. A later stale bitmap cannot pass the advancing0..59 identity sequence. Each copied candidate is retained while the corresponding HTML video seek and draw complete, so this compares the same two captured frames rather than unqualified reported indices.

The arithmetic is correct. For each channel it accumulates absolute byte differences and the maximum difference over every pixel. Whole-clip mean is the sum of channel totals divided by the summed pixel count, not the total sample count across three channels or an unweighted mean of frame means. The hand-worked two-pixel control has channel totals15,20,15 and maxima10,20,10. Byte-domain and alpha assertions qualify the samples and add no colour tolerance or acceptance threshold. All differences remain observations.

The selected source has a varying luma identity marker and neutral chroma. Its figures describe that exact audited input. They do not establish general agreement of signalled chromatic conversion or chroma interpolation. Existing matrix/chroma fixtures remain separate evidence. No broader colour or full-feature claim is supplied by this source review.

The comparison creates its own native viewer, Chrome instance, input folder and same-origin reference element. The owned cleanup uses the previously reviewed finishVideoRun provider, which attempts every owner independently, records failures, preserves a primary failure and invalidates an otherwise green result. Browser-context load and seek deadlines are correctness bounds and do not acquire elapsed-time figures. Runtime output records browser version, exact source/instance/harness digests, per-frame counts and unscored channel figures. Native/Core/binary provenance remains the root's matched-build receipt responsibility.

This reviewer ran no browser, GPU, Cargo, colour acquisition or performance measurement and changed no product or canonical document. Actual runtime comparison and report publication remain root work.
