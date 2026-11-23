# F-241 local Part10 design review, Codex pass 1

Date: 2026-11-15
Design author: Codex worker /root/review_f265
Reviewer: Codex root
Reviewed full plan: bb1885fea38651d9fb23719e26951236425742b2de2b2f22e7ee8379df24ef71
Approved preceding prefix: e8767d0c624b40c82ad4ebe32f87b2e7ba50ecaf17dda40e9d0aff527161fc96

## Counts

1 defect, 0 smells, 0 nits. Implementation is not approved yet.

## D1: actual accepted-source causality is still missing at the shell

The proposed operation-local result closes the global-error and metadata-read race, but does not specify replacement of the shell rule that rejects any accepted result after a newer logical request was issued. A candidate can already have installed before the newer native attempt begins. A subsequent refused attempt cannot undo that actual acceptance, and discarding its reply leaves shell and worker describing different sources.

Root independently reproduced the actual provider sequence on compiled product checkpoint3b3ce80a31f8ab7d79f6b743902c5ff15f6ac166. The accepted source initially describes mp4. A new mpeg-ts source is actually accepted and its opened success is captured by the instrument before posting. Root holds that result, issues a newer malformed raw input and observes its Demux2 refusal, then releases the accepted result. The older promise is rejected16 and the shell still reports mp4, while the real wasm provider reports mpeg-ts. The source shown claim also remains0 despite the new source having no accepted publication.

The asserting command node /private/tmp/S48-F241-root-open-causality.mjs exits1 at the shell/native metadata equality check. Log and structured outcome are /private/tmp/S48-F241-root-open-causality.log and root-open-causality-result.json. Actual Chrome157.0.8103.52, real production worker and unchanged video module. Browser/server finally close and GPU is released in /private/tmp/S48-F241-ROOT-OPEN-CAUSALITY-GPU-RELEASED. This is a held-delivery control, not a claim of spontaneous production FIFO reordering.

Specify one accepted-source authority through raw and Part10 input, operation-local outcomes and causal source identities. An already accepted operation settles by its own actual outcome even when a newer logical request is pending or refuses. Its result may adopt a newer actual accepted source, but cannot roll back a later actual acceptance. A candidate still pending when a newer owned native intent begins remains superseded. Frame, geometry, range and callback identities follow that actual accepted source. Do not increment an accepted epoch merely by reply arrival or suppress actual acceptance solely by the latest issued counter. Reuse existing operation identities where sufficient rather than adding an unrelated transaction framework. This explicitly refines the older client-only open-intent rule.

Permanent controls need both causal orders, a delayed accepted result after a newer acceptance, a refused newer attempt retaining the actual accepted source, and each promise's own refusal/success. A FIFO-preserving acceptance signal before the original opened post is also useful to distinguish thread issue timing from intentionally delayed results. The author is amending the same plan before independent approval.

## Other reviewed contracts and primary references

The exactly-one byte-input shape, immutable issue snapshot, one bounded Rust parser/extractor, video-only dependency direction, shared owned-input intent before validation, removal of pre-acceptance Scroll0, operation-local refusal capture and separate measurement obligations are appropriate. Those decisions still require the final independent design pass.

Root checked the current2026d primary sources. [PS3.5 8.2.8](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.8.html) distinguishes required H264 declarations from the compressed stream's authority during decompression. [PS3.5 8.2.11](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html) gives the Main10 declarations and the same authority. [PS3.3 C.7.6.3.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.3.3.html) separates pixel descriptions from native-format subsampling divisibility, and [C.7.6.6](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.6.html) requires a positive Number of Frames. The proposal correctly keeps supported-input policy distinct from full SOP conformance and the stream's visible extent distinct from coded padding. No pixel tolerance or budget change is approved.
