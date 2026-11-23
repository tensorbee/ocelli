# F-279 cache shape fixture independent review, pass1

Verdict: 0 defects, 2 smells, 0 nitpicks in the fixture source. Arithmetic, API shape, ordering and required acceptance/refusal rows are correct. The ownership sensitivity should cover all three refusal classes before calling AC4 fully qualified. This is fixture-source review, not constructor implementation, compile proof or feature acceptance.

Input: frozen full tree `2bc92eed08076ca9f8423d1380c073f4e5237083` against `bca5956a475c3abe3c2a4bbfb4cc81b39de603fe`. Sole addition is `crates/ocelli-cache/tests/shape.rs`,498 lines, SHA256 recorded by producer as `c3238ce03f79c89a5af6f1a90d710d3fe449abb19bb624380a0dc418971c6eae`. Read the entire file, approved F-279 AC4/AC5 and public error signatures, actual sample/layout/count and plane APIs, existing constructor and root's independent old-constructor diagnostics. No fixture or production edit was made.

## S1: Exact allocation return is only tested for Length

The nonzero allocation pointer/capacity/length/content test rejects an implementation that clones the buffer for a Length error. Description and PlaneDimensions refusal paths do not get the same allocation identity check. Their current zero/content assertions allow an implementation to clone the caller's buffer specifically on either of those branches while all tests pass. AC4 and the approved ShapeRejection contract promise the caller's own buffer back for every refusal class.

Extend the existing ownership fixture over representative Description and PlaneDimensions failures using nonzero, distinguishable buffers and retained pointer/capacity/contents. Keep description-before-length-before-plane error assertions. A branch-specific clone-return mutation should then fail its intended ownership assertion. No production defect is claimed because production does not yet exist.

## S2: Fixture error payloads lack an explicit reader

FixtureError's private Pixel and Shape payloads are constructed and only participate in derived Debug. Derived Debug does not establish an intentional source reader for these fields under dead-code analysis. Their only purpose is to report the test failure through the test harness. Supply a small manual Debug implementation that matches and formats the actual payloads rather than discarding useful diagnostics or adding a broad lint allow. The missing production API currently prevents a meaningful full compile/clippy verdict, so this is a bounded source/lint-readiness smell, not a reported executed compiler failure.

## Verified math and actual type behavior

Mono3x3 8-bit is9 bytes, tilt4x3 16-bit is24, and mono2x2 32-bit is16. RGB2x2 is12 bytes for either planar configuration. Stored YBR_FULL_4222x4 is16 bytes, not24 or8, and YBR_PARTIAL_4222x2 is8. This follows the stored Y1,Y2,Cb,Cr pair count rather than Samples per Pixel3. The fixture's literal wrong counts reject both common misreadings.

Actual SampleLayout permits the constructed mono/RGB/subsampled layouts and requires interleaving for the three subsampled spaces. sample_count refuses odd columns before arithmetic, including YbrPartial420, so the expected Description(SubsampledChromaAlignment) rows are consistent with the current API. That video-space row establishes the existing odd-column admission contract only, not a claim that video4:2:0 has a native stored form.

For rows=columns=2^32-1, sample count is18,446,744,065,119,617,025. It exceeds32-bit usize at the pixel product, while fitting64-bit usize. Multiplication by the4-byte container gives73,786,976,260,478,468,100, exceeding64-bit usize. Therefore both targets reach Description(LengthOverflow) through their respective required checked multiplication, without allocating a huge vector. The supplied vector is empty and ImageDimensions accepts the nonzero u32 extents. This is hand/source analysis, not target execution.

Required N5 order is pinned with compound-invalid rows: odd subsampled description wins over wrong length and plane, and a wrong length wins over wrong plane. The agreeing4-byte buffer in the2x2 versus3x3 plane row isolates the plane error. Literal expected/actual comparisons preserve their direction. The9-byte odd-sized decoded mono frame correctly uses the existing unpack/native decoder's unpadded decoded contract rather than adding a transfer pad to the cache value.

The planned Result<DecodedFrame,ShapeRejection> and public error fields are referenced directly, so a parallel checked wrapper leaving new infallible cannot satisfy this file. Required PixelError/ImageDimensions equality traits exist. Helpers use real Copy descriptions and dimensions, valid fixed orientation/spacing and no unsafe cast. The no-error-path assertions retain admitted bytes, description/grid and Budgeted buffer length. No expected length is calculated by a proposed production shape helper.

AC5 is intentionally not delivered by this fixture. The twelve existing constructor callers, public reexports, named oracle reasons and exported boundary behavior remain a separate production migration and executed-check obligation. Missing ShapeError/ShapeRejection symbols or a return-type mismatch are scaffold/compiler evidence only. The FixtureError repair in S2 must also be checked when the actual API lands, since this source-only stage cannot certify all-target clippy. No local lint weakening is proposed.

## Evidence limits

Inspected root's actual legacy diagnostic receipt: three tests compiled and returned own101 with semantic failures for admitted10-versus9 bytes, disagreeing plane grid and odd-column YBR_FULL_422. Those tests establish the old constructor defects. They are not execution of this new missing-API fixture or its future comparison/ownership mutations.

Producer rustfmt and unresolved-extern bare rustc metadata attempt are not runtime or semantic RED/GREEN proof. No Cargo, rustc build, browser, guard, security check, probe, encoding or performance acquisition was executed by this reviewer. No source/index/canonical record was edited. Production, mutation restoration, 32-bit execution and full feature acceptance remain open.
