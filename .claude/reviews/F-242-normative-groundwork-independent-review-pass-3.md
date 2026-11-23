# F242 normative groundwork review, pass 3

**0D / 0S / 0N.** The carried pass-2 coefficient-domain smell is closed. The normative groundwork is ready for bounded implementation. This does not complete AC14 or approve a decoder.

Reviewed immutable full tree `e36cd63d7a58fd1881b34ead4f5e5fa6ce490b15` against `8b572e14f4a0b0317800926b013c8fd2fed38be6` in `/private/tmp/ocelli-s48-f242-glm`. The sole changed path is `docs/lld/codecs.md`, Git blob `85560ba8ed0d207f2ed2519bcad892c057239436`, SHA256 `89207c007afbff8f8707d067432686998bddcd5c24ca7a0d3c406b5e29a38e9b`.

The exact delta is one phrase in the IDCT table at line 1036. DC-only coefficients 2047 and -2048 are now explicitly raw transform-helper inputs within the reconstructed coefficient range, before mismatch control. This correctly preserves the pure-DC arithmetic without representing an even-sum DC-only -2048 block as an actual post-mismatch block. All numeric golds, rejection claims and other source bytes are unchanged from pass 2.

The prior four formula defects and three smells are therefore closed across the reviewed sequence. Existing valid pack/PES fixtures and the independently reviewed quantisation, IDCT, half-sample and clock arithmetic remain intact. The in-force-edition clause/page reconciliation remains an explicit AC14 obligation. No implementation, runtime or whole-feature acceptance is implied.

This was a read-only literal delta and source-identity review. No tests, builds, native/browser execution, encoding, measurements, product/index edits or delegated work were performed.
