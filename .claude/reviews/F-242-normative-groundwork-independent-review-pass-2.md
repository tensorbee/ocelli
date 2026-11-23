# F242 normative groundwork review, pass 2

**0D / 1S / 0N.** The four original defects and two of the three original smells are closed. One coefficient-domain label remains to repair before treating the whole fixture table as authoritative implementation input. The corrected formula commitments otherwise support bounded implementation. AC14's edition obligation and all decoder implementation/acceptance work remain open.

## Source identity and method

Immutable full tree `8b572e14f4a0b0317800926b013c8fd2fed38be6` over `3c49b8c6768142a1b4b1ee4a17b81fd1981d7b4d`, worktree `/private/tmp/ocelli-s48-f242-glm`. The sole delta is `docs/lld/codecs.md`, 42 added and 20 removed lines. Final Git blob `06064db55bc919055994582f65d48ecd4b8ec08d`, SHA256 `d11bbec91cdd1ea56c233ef468a6d806e4453533b27199d33393fd036e33c4d8`.

Reviewed the complete amended normative section and all seven prior findings against the official H.262 02/2000 and H.222.0 08/2023 primary-source text already acquired for pass 1. In particular, rechecked the common saturation/parity loop in H.262 7.4.4/7.4.5. No prohibited implementation sources were opened. No product/index changes, native/browser/compiler execution, encoding or measurements were performed. This is a normative source/math review, not a decoder test.

## Remaining S1, carried coefficient-domain labelling

The IDCT table now labels the DC-only inputs 2047 and -2048 as "the decoder-domain extremes after reconstruction and mismatch control". A DC-only -2048 block has even sum. Under the corrected common mismatch rule, its zero F'[7][7] must become 1. It therefore cannot remain a DC-only block after mismatch control. The mathematical raw-helper result -2048/8 = -256 is correct, but that post-mismatch label is not.

Minimal repair: label both as raw transform-helper inputs inside the reconstructed coefficient range, before mismatch control. Preserve the stated pure-DC arithmetic. Alternatively specify the actual post-mismatch companion coefficient and recompute the transform, but no such expansion is needed. The 4096/-4096 helper-only stress label is now correct.

## Closed findings

- Original D1: DC reconstruction alone bypasses matrix and quantiser weighting. The final text correctly applies saturation and parity to all 64 coefficients, including DC, with correction only at [7][7]. Encoded precision values 0..3 are correctly distinguished from bit counts 8..11. The odd DC-only coefficient 1 is a meaningful parity-inclusion discriminator.
- Original D2: F(1,0)=8 now includes C(0), giving sqrt(2) times cosine and rounded row `[1,1,1,0,0,-1,-1,-1]`. The F=3 row gives approximately `[0.5201399,0.4409534,0.2946356,0.1034623]` and symmetric negatives, rounded `[1,0,0,0,0,0,0,-1]`. Its edge values distinguish final-only rounding from the specified horizontal-first per-pass rounding counterexample. The F=8 row no longer overclaims that discriminator.
- Original D3: PTS marker positions are now only 7, 23 and 39, zero-based MSB-first in the 40-bit field. The valid zero field `21 00 01 00 01` demonstrates that bit 15 is data and may be zero. Existing PTS 5400000 bytes remain unchanged.
- Original D4: Combined SCR is now source-system-clock ticks, nominally 27 MHz. Base alone is nominally 90 kHz. Base 90000 and extension 0 combine to 27000000 ticks. The source-frequency qualification is explicit.
- Original S1: The old four-tap gold for 10,20,30,35 remains 24. Proper nearest nested averaging gives 15 and 33, then 24, so that case is correctly labelled nondiscriminating. The new 10,11,10,10 case gives direct 10 against nested 11. Its explicit floor-DIV translation includes every +1 term and the direct +2 term. No unsupported unsigned MPEG-1/MPEG-2 distinction remains.
- Original S3: `53*83*62 = 272738`, divided by 32 is 8523.0625, truncating to 8523 and -8523 for the signed counterparts. Final clamps 2047/-2048 are preserved. Rejection labels no longer claim this saturated example detects earlier rounding or an in-range QF clamp.

## Preserved evidence and readiness limits

The original valid pack bytes `00 00 01 BA 44 00 16 FC 84 01 00 3A 9B F8` and PES bytes `00 00 01 E0 00 08 80 80 05 21 01 49 CB 81` are byte-identical. Their previously independently checked SCR, mux-rate, lengths and PTS expectations remain applicable. Existing correct quantisation/mismatch rows are preserved.

The single remaining smell is a precise pre/post-mismatch fixture label, not a request for a new policy or changed tolerance. After that label is corrected, this bounded groundwork has no identified arithmetic blocker to implementation. Availability and clause/page reconciliation of the in-force editions remain an explicit AC14 obligation. No MPEG-2 availability, full F242 completion or runtime acceptance is approved by this review.
