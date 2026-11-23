# F-270 independent decoder checkpoint, pass 1

Reviewed 2026-11-15. Bounded code and permanent-test review, not story approval.

## Identity and result

- Base: `bcb40b67de72f7682c7499105e0a81e369389726`.
- Immutable source: `/private/tmp/S48-f270-frozen-source`.
- Full worker patch SHA-256: `94cc04fb61cdb2b24d1985addfe7c52187872249489d3aee3937e43f052573af`.
- Snapshot identity JSON SHA-256: `b13151463c71df8d67019ede66e2900974103a1c04dba5d30b63f4b8a3f0e9e8`. I independently checked every vendor file digest listed by that JSON against the snapshot bytes, with exit 0.
- Current approved plan, outside the snapshot: `/private/tmp/ocelli-s48-f270/.claude/plans/F-270-design.md`, SHA-256 `f969ff62e25214dec3e653a4da7658b014258b9457b5052713572d8ca8abc081`. Rechecked after the tests. This includes the B-15 clarification and AC6 residual amendment.
- Findings: **1 defect, 1 smell, 0 nitpicks**. The defect is an inherited malformed-input boundary, not a demonstrated F-270 regression. The smell is an unresolved additional geometry discriminator, not a proved valid-stream defect. No approval of the full feature is supplied.

## D1. Positive-pass coefficient reconstruction has no supported magnitude-plane bound

The public adapter can panic on a damaged quantizer header before it returns a decoder error. This is an actual runtime observation against the immutable source, not an inference from a high-level range.

Reproducer: the independent scratch harness `/private/tmp/F270-codex-combo` generates a reversible unsigned 16-bit 71 by 71 image with two decompositions, image and tile origins `(1,1)`, nominal tiles `(64,64)`. The unedited codestream decodes exactly. Keeping the packet bodies unchanged, set the QCD guard bits to 7 and each style-0 exponent to 31. These are representable QCD field values. This header edit is **not** evidence that the complete edited stream is well-formed. It is a malformed-input robustness control. The same control also triggers on the retained 65 by 63 case.

Actual result in the native debug adapter: `attempt to shift left with overflow`, at `vendor/ritk-codecs-0.6.0/src/jpeg_2000/ebcot/decoder.rs:215`, the cleanup RLC `mag[idx] |= 1 << bp`. `catch_unwind` observes a panic. The caller buffer stays at its `0xa5` sentinel because publication has not started, but the function does not return `Err`. The test process exits 0 only because this independent diagnostic deliberately catches and prints the panic. This is not a passing atomic refusal assertion. Logs are `/private/tmp/F270-codex-combo/run71.log` and `case63/run.log`.

Source chain: `codestream.rs::QcdMarker` accepts the fields, `packet/mod.rs::total_bit_planes` computes `G + epsilon - 1`, `packet/reader.rs:457-467` subtracts missing MSBs then casts to `u8`, and EBCOT iterates those planes without checking the `u32` magnitude and `i32` signed reconstruction limits. The later `m as i32` at decoder line 302 also requires a justified supported range. SIZ precision 16 does not bound these quantizer-derived intermediate planes. The same unchecked shift and cast exist at the base, so this finding must be recorded as inherited. Release arithmetic must not silently alias large shift counts either.

Minimum repair: explicitly justify and check the supported positive-pass coefficient-plane range before any shift or signed conversion. Return a named decoder error through the adapter with the output untouched. Add public-adapter negative coverage and a supported-boundary positive control, plus a valid decode after refusal using the same caller buffer. Do not casually widen arithmetic or tune a tolerance. The zero-pass all-zero shortcut need not reject solely because a header has a large nominal budget. AC10's damaged-input refusal evidence currently covers named fixtures, not this boundary.

## S1. Empty coarse domains plus an odd one-pixel edge tile remain unqualified

I independently exercised geometry beyond the existing 42-case matrix. Scratch source is `sample(x,y) = (7919*x + 313*y + 47*x*y) mod 65536`, unsigned 16-bit, raw big-endian encoder input. OpenJPEG CLI invocation is `opj_compress -F 65,63,1,16,u -n 3 -d 1,1 -T 1,1 -t 64,64`. It emits two tiles and exits 0. The final column belongs to the one-wide tile starting at true x coordinate 65. Codestream SHA-256 is `6cf2194b4d6aa0f28098529f3b848df144f65451b2293a24bc17ddc7de61c657`. Complete retained inputs, expected source, decoder output and OpenJPEG output are under `/private/tmp/F270-codex-combo/case63/`.

The adapter returns success but its final column is constant 32768. It differs on 63 samples from the source and on 63 from OpenJPEG. OpenJPEG also differs from its own original source on those 63 samples. Therefore this observation alone does not establish the input's normative validity, nor an expected byte-exact source reconstruction. It must not be promoted into a confirmed second decoder defect without resolving that qualification.

There is a concrete adjacent gap to investigate: for the tile domain `[65,66)`, B-14 yields width zero at both reduced levels, while the finest horizontal-high bands still carry a nonzero width. Existing matrix one-wide tiles start at even origins 64 and 32. The new case combines an empty coarse LL domain with a surviving finest high band. Check how many precinct packets exist for the zero-width resolutions, whether the packet reader consumes a header for an empty resolution, and whether the surviving high coefficients reach synthesis. Compare the standard's packet-domain rules and a hand-built or independently validated stream. Accepting OpenJPEG's output as source truth would hide its observed roundtrip failure.

The nondegenerate sibling is a useful positive control: the same source formula on 71 by 71 with identical origins, tile sizes and resolution count gives four tiles with final seven-wide and seven-high odd-origin edges. All 5041 adapter samples equal the input exactly. A physically truncated version returns an error without modifying the caller buffer, and decoding the valid stream again through the general adapter succeeds with exact bytes. This control is outside the original matrix.

## Own execution and source assessment

My own native commands, reading the actual process statuses:

- `bin/ocelli.sh test ocelli-codec --test jpeg2000`: exit 0, 21 passed. Receipt `/private/tmp/F270-codex-adapter.log`.
- `CARGO_TARGET_DIR=/private/tmp/F270-codex-vendor-target cargo test --offline --locked --manifest-path vendor/ritk-codecs-0.6.0/Cargo.toml --lib`: exit 0, 341 passed. Receipt `/private/tmp/F270-codex-vendor.log`.
- Independent scratch encoder, decoder and adapter checks above: own executed commands. The first strict source-equality assertion on the 65 by 63 diagnostic exited 101, prompting the separate OpenJPEG qualification. The retained diagnostic then counts differences without printing full images. The 71 by 71 positive control reports zero differences.

I examined the changed source paths for quantizer expansion, per-coefficient EBCOT plane writes, both wavelet kernels and parity, B-14/B-15 layouts, zero-anchored code-block geometry, default-precinct refusal, unsigned and signed restoration, and colour reconstruction. No additional confirmed decoder algorithm defect was established by this bounded pass. In particular:

- Every magnitude write and refinement visit records the coefficient's own coded plane, including the RLC tail. Zero coefficients do not gain a reconstruction bias.
- Scalar-derived expansion returns both epsilon and mu. Its negative exponent guard is separate from D1's large positive magnitude budget.
- Reversible reconstruction applies its per-coefficient midpoint before 5/3 synthesis. Irreversible reconstruction keeps ICT fractional values through the final rounding. Zero-decomposition MCT colour is excluded from the exact-integer class.
- B-15 applies ceiling to the entire signed offset expression. For `tc=3, nb=2, offset=1`, the bound is `ceil((3-2)/4)=1`. B-14 uses true reduced endpoints and level-dependent parity. Multi-precinct domains are refused before packet parsing.
- The stored-domain clamp is shared by signed and unsigned monochrome and colour. Existing public origin-zero wavelet entry points remain wrappers. The new decoding work does not introduce an allocation inside the per-sample coding-pass loops.

I independently checked AC1's arithmetic from E-6: `Delta=521/1024`, with `(q,p)=(3,0),(4,1),(4,2)` producing `3647/2048`, `2605/1024`, `1563/512`, and odd-plane reversible `(6,1)` producing 7. The direct vendored suite exercises those assertions and the hand-derived kernel rows.

Primary-source bounded check: visually inspected T.800 (08/2002) printed page 48, B-14/B-15, page 96, E-4/E-5/E-6/E-7 and Table E.1, and page 106, F.3.6. The 2002 F.3.6 even-case wording contains its known X-for-Y typo. Text extraction from the supplied 2019 edition confirms its corrected `X(i0)=Y(i0)` even case and odd division by two. I do not claim that this limited fresh PDF inspection independently completes the plan's entire AC14 edition inventory. The supplied PDF identities and the coordinator's broader edition work remain separately attributable.

## Prior evidence and remaining acceptance

I read the coordinator preflight and `/private/tmp/S48-F270-postfix-measurements.md`. The coordinator's immutable 42-case replay, 19 valid mutations, exact residual recomputation and recorded OpenJPEG comparisons are prior evidence, not my own new executions. I inspected the permanent tests and the AC6 amendment's case-specific pin. The 12-sample, maximum-one, signed-sum-four result is an exact fixture pin and digest. It is not a general tolerance or permission to change rounding. My passing adapter suite independently executes that pin against the frozen source. I did not independently repeat the full raw-float instrumentation, 42-case metric table or 19 isolated mutations in this pass.

Still outstanding for whole-feature approval: resolve D1 with an explicit support contract and regression evidence, qualify S1 or record a concrete named gap, complete final LLD and matrix tables, reproduce the marker-only damage catalogue with precise denominators, complete provenance/pins and negative probes, perform AC12's controlled benchmark observation, and verify the final integration feature profile. Final wasm/release size and graph checks, browser/GPU/oracle and corpus checks remain coordinator obligations. No implementation tests were run against patient data, and no prohibited source was opened.

No source, plan, index or product bytes were edited by this review. Only independent scratch inputs and this canonical report were written.
