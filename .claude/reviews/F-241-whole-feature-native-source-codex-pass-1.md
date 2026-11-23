# F-241 native and domain source closure review, pass 1

**Reviewed**: frozen tree `ed45b99a9c99804df2437df4edf8f3278cfdd681` against feature base `bcb40b67de72f7682c7499105e0a81e369389726`. Review-only extraction `/private/tmp/F241-native-review-ed45`.

**Reviewer**: independent child agent `/root/review_benchmark_checkpoint`. Historical feature production is multi-author work coordinated by root, including GLM source. Original authorship is not inferred from generated trailers. This reviewer authored no reviewed production source. Independence exclusions are the added `video_playback_composition_test.mjs`, `BenchmarkWriterCompositionTests` class and the two new test-only proposals prepared during this review. Those require the other reviewer's test review. Root executed the filtered native reproductions, not this reviewer.

**Result**: 2 defects, 0 smells, 0 nitpicks. Revision required. This is the native/domain component of `/microscope --working F-241`, not a whole-sprint review or acceptance.

## Acceptance challenged

The review traced MP4 record parameter sets into actual demux discard flags and the older-target decode plan. It independently challenged the converted raster's explicit source-reservation contract and its allocation/refusal claims. Other checks covered DICOM Part 10 and kind2 composition, stream versus declaration authority, plane ownership and the actual48-byte HTTP envelope, converted RGB/window/readout composition, query epoch/frame/scalar/region boundaries, callback/copy lifetimes and corpus evidence producers.

Normative arithmetic was checked against current [PS3.3 C.7.6.3.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.3.html), [PS3.5 8.2.7](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.7.html), [PS3.5 8.2.8](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.8.html) and [PS3.5 8.2.11](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html). The matrix selection and supported-input refusals also follow the approved F-241 plan's explicit policies. H.264 discard semantics are the source's cited7.3.3.3/C.4.4 contract. No prohibited comparator source was opened.

## Defects

### D1. The AVC configuration scan drops all but the first PPS

**Where**: `crates/ocelli-codec/src/video/mp4.rs:194`, especially207-214, feeding `mark_discarding_idrs` at134 and `VideoSource::plan`.

**Trigger**: an accepted avc1 description contains one SPS and two configured PPS records. A later IDR references PPS1, carries `no_output_of_prior_pics_flag=1`, and has no repeated in-band parameter sets. Both configured PPSs are available to the browser decoder before use. The SPS signals reorder bound4.

**Expected**: the scan walks every declared configuration parameter set. Sample4's discard flag is true. A plan for older waiting target0 ends at decode position3 and flushes before sample4, so the IDR cannot discard that target.

**Actual**: `seed_avcc_record` parses just the first PPS and never walks the PPS count. The later slice cannot resolve PPS1, so the caller silently leaves its discard flag false. The plan queues sample4 while waiting for target0. A subsequent backstop cannot recover a picture already discarded by that IDR. The same fixed offset also mislocates the PPS array when the SPS count exceeds one.

**Evidence**: independent synthetic fixture509 bytes, SHA256 `cf953fab4e71039319cd0746eff68116545d0b0574185b91f649359ce0d62902`, prepared under `/private/tmp/F241-multi-pps-avcc.mp4` with AST-selected existing `craft_flag1.py` pure byte-writer functions. No encoder was run. Proposed test patch `/private/tmp/F241-multi-pps-native-regressions.patch` exercises actual `VideoSource::open`, demux flags and `plan(0)`, rather than a translated parser model. Root ran the two filtered native tests on unchanged ed45 production plus only those tests. Both compiled and failed semantically: sample4 flag false and plan through4 instead of3. Own exit101. Receipt `/private/tmp/F241-closure-native-old-source-RED/results.json`, log `multi-pps.log`.

**Remediation and regression**: walk the bounded declared SPS and PPS arrays with checked offsets, retaining every usable ID before scanning samples. Preserve the existing malformed-record/in-band behavior intentionally. Keep both actual demux-flag and plan-boundary controls, with a second-SPS adjacent case where practical. This is a current-tree defect, not an already-carried environment failure.

### D2. Converted raster drawing allocates behind explicit source admission

**Where**: `crates/ocelli-render/src/cpu.rs:491`, against the public reservation contract at300 and allocation-counter claim at193. Actual caller `crates/ocelli-wasm/src/session.rs:1024`.

**Trigger**: call `raster_converted_rgb_into` with a valid first or larger source whose RGB scratch has not been explicitly reserved.

**Expected**: the low-level draw refuses with `RasterError::Extent`, writes no output, and does not grow source scratch. Reservation belongs to source preparation or the explicit caller, as `reserve_source` and the existing colour path specify. No-allocation claims must match the complete caller path.

**Actual**: the converted entry calls `reserve_source` itself. A valid unreserved1x1 draw silently allocates and returns successful written output. This contradicts both public statements and adds a distinct admission policy to the converted renderer. Existing converted tests omit reservation and therefore encode the changed behavior. Repeated equal-size reuse does not prove the documented draw contract.

**Evidence**: proposed desired-contract test patch `/private/tmp/F241-converted-draw-admission-regression.patch` checks actual low-level draw result, sentinel output and the existing allocation counter. Root ran that filtered native test against unchanged ed45 production. It compiled, then failed semantically because actual draw returned `Ok` with a written1x1 result rather than `Err(Extent)`. Own exit101. Same receipt directory, `converted-admission.log`. The allocation counter is a functional control, not RSS or a performance measurement.

**Remediation and regression**: restore no-growth admission inside the raster entry. Place needed source reservation in the correct source/caller preparation path, reviewing successful pre-reserved drawing, larger-source refusal, idle state and output preservation. Merely changing the counter or prose would not restore the contract. This does not demand a performance optimization or a changed tolerance.

## Verified clean within the bounded review

- Native DICOM preparation composes the actual parsed object's UID, metadata projection, concatenated stream and declaration validators. Fragment concatenation remains distinct from image-frame indexing. Total Length handles the final pad and absent/empty Type3 values. Required bit/channel descriptors and positive frame count use shared validators.
- Kind2 envelopes enforce checked header/context/body extents and strict typed identity schema. URI versus RS boundary pairing and exact requested identity feed the shared native composer. RS transfer-syntax and File Meta contradictions are checked before preparation. The unchanged TypeScript caller's schema matches this provider.
- Owned bulk claims consume only the current ticket and stamp open intent before validating an owned candidate. Foreign tickets do not consume or supersede. Query consumption uses its separate non-superseding path. Candidate installation requalifies after support awaits and retains the accepted source after refusal.
- Decoder callbacks are source-epoch scoped. Copy tasks capture epoch/generation, close their frame after copy settlement and requalify before commit or upload. Folder retarget/release and immutable upload destination composition keep late copies from adopting a successor's tuple. Native final admission checks exact source owner under the same cache lock after reservation.
- The48-byte Folder producer header matches the HTTP consumer: magic/version, full64-bit issue, slot/sample, format, visible width/height, payload, epoch and zero reserved word. Grid/depth/exact payload checks precede payload collection and conversion. Native conversion uses the single pixel provider and retained converted RGB owner, not native image decode fallback.
- Independent rational inversion checked all9 frozen partial-range matrix literals against PS3.3's stated forward matrix after one f32 rounding. Studio8/10 scale equivalence, full-range10 normalization255/1023 and converted300 windowed before final clipping were independently discriminated. Source handles I420, NV12 and little-endian I420P10 using checked plane ranges and exact lengths. Raw RGB remains unclipped for readout and only the byte sink clips.
- Video viewport construction and restore restrict compatible presentation state without introducing a second stored window pair. Converted drawing reads that owner and shares window arithmetic. Unsupported colour/profile paths do not silently substitute a second conversion. Generic still-image guards remain separate.
- Query records enforce exact packet shapes, safe scalar IDs, matched target tuple and two-record maximum. Actual committed selection/epoch qualifies borrowed RGB samples. Per-channel ROI statistics reuse shared geometry/statistics providers with one membership mask. Scratch charges actual capacities, releases polygon edge allocation before the mask phase and serializes refusal from its funded result buffer. Raw selected samples remain unwindowed and unselected nonfinite samples do not contaminate them.
- New numeric casts were checked for the named32/64-bit targets. The public Number PTS concern raised by the frontend reviewer was bounded against the actual64MiB input route: MP4's2^21 sample cap and u32 timing runs stay below2^53, TS's separately stamped access units require188-byte packets and its unwrapped steps remain safe under that input cap, and elementary streams use bounded integer indices. This is a source-bound argument, not an additional large fixture run.
- Cargo feature changes retain image decoders by default and isolate video-only dependency selection. Snapshot additions are explicit rather than wildcard acceptance. Corpus/native-audit providers bind input and extracted-stream digests, actual executable identity, native-depth plane evidence and declared coverage gaps. All52 committed synthetic fixture checksum rows matched. No clinical sidecar was printed.
- Functional Folder harness source checks actual canvas identity, held exact request/tuple ownership, cache hits and lifecycle refusals. Its CPU self-test passes. AC16 uses matched physical identities and absolute per-channel differences without a scored tolerance. `docs/lld/pixel-pipeline.md` explicitly limits its historical result to the recorded neutral-chroma candidate and separates deferred acceptance.

## Evidence executed now versus historical receipts

| Evidence | Executor | Own exit and result |
|---|---|---|
| Independent Fraction/frozen-literal arithmetic `/private/tmp/F241-native-review-arithmetic.py` | reviewer now |0, all stated discriminators pass |
| Synthetic checksum verification | reviewer now |0,52 checked,0 mismatches |
| ClosedNativeFacts, GoldProvenance, Main10 marker and injected-decoder tests | reviewer now |0,4 tests pass, no host codec invoked |
| Folder harness `--self-test` | reviewer now |0, no browser started |
| AC16 harness `--self-test`, signed-difference mutant, exact restored source | reviewer now, isolated copy |0 /1 semantic wrong totals /0 |
| Actual multi-PPS native regressions | root now, isolated test-only tree over ed45 |101,2 semantic failures after compilation |
| Actual unreserved converted-raster native regression | root now, isolated test-only tree over ed45 |101, semantic admission failure after compilation |
| Prior benchmark source review | this independent reviewer, exact unchanged benchmark tree |pass4,0D0S0N, retained separately, own-authored tests excluded from independent approval |
| Native/reference/browser compatibility receipts supplied by root | historical/parallel root evidence |not independently rerun or counted as new native/GPU/browser observations here |

The initial checksum script incorrectly treated the comment line as a checksum row. It was corrected to recognize only actual64-hex digest rows, after which all52 matched. The first AST fixture setup included unused default arguments and failed before generation. It was corrected to select only the pure definitions used. Neither setup failure is a semantic product finding or positive verification evidence.

## Limitations and handoff

No source or canonical documentation was edited by this reviewer. No Cargo, native build, browser/GPU, real sampler, timing/RSS/HWM acquisition, security suite, broad gate or encoding ran under this reviewer's control. Root owns the native build lease and supplied the two exact semantic reproductions. Existing native, wasm, browser and compatibility receipts are distinct from this source review and cannot substitute for independent native execution here.

The review covers the assigned native/domain source seams and their changed tests through source inspection and bounded CPU checks. It is not a claim that every state permutation was executed. Frontend, public prose, CLI/CI and this reviewer's regression test material remain the other reviewer's scope. Real measurement, Safari, size and complete feature/sprint acceptance requirements retain their existing separate status. No baseline, threshold or tolerance was widened.

Root is remediating both defects in a separate worktree. The ed45 review input remains immutable. Repaired production must receive a fresh independent pass, and the proposed tests must be independently reviewed by the other reviewer before their coverage is accepted. Do not carry this pass forward as a clean result for another tree.
