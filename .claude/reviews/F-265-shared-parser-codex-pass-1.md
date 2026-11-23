# F-265 shared WFM1 parser independent source review, pass 1

Verdict: 1 defect, 2 smaller issues, 0 nitpicks. Not ready for this slice's source closure until D1 is repaired and the permanent controls are made truthful. This is source inspection, not execution or whole-feature acceptance.

Frozen full tree `b9f19e93091256ea6fca686199044f4182bb95ca`, compared with `5446c6467a1b5d636724af3cfbbb0be8b0b3b3b3`, worktree `/private/tmp/ocelli-s48-f265-glm`. The delta is exactly new `packages/core/src/waveform.ts` and `waveform.test.ts`. Frozen blobs448ae21022c34b3d8f41f84a5ac2e2ede578fab1 and0d9632237c92472cc8c4f828d0dbe4e00bfbaaf4. SHA-256 respectively `ceec61e46836d81eaa085d0fffa14dfe8f5da60d7765a712c4b1bf61ea569348` and `bfc022bde570fd6781d06eb88f0d6255ec80605ea61516cdf770d90597751cdd`.

## Findings

D1, medium, waveform.ts239-245: optional parseCount admits values outside its referenced wire field. Number.isInteger plus count>=1 accepts1e100,4294967296 and unsafe rounded JSON integers. F265 Scope2 at1145-1150 gives this field the meaning of the F202 record field. That field is explicitly u32 at F202-design1215-1217. Returning an impossible or rounded counter as bounded parse provenance violates that schema even though signal samples remain unchanged. Require a positive u32 and waveform-record refusal for an out-of-range present value. Add independent positive4294967295 and negative4294967296/raw unsafe-number controls, retaining optional absence. This is a source-derived failing case, not an executed RED claim.

S1, waveform.test.ts478-505 and handoff refusal coverage: the test named absent, zero and over-bound counts contains only two over-bound cases. No test removes samples or sets samples0. The empty-channel case at396-399 covers zero channels, not missing/zero per-channel samples. The implementation currently checks these correctly, but the permanent test and handoff overstate coverage. Add actual absent/zero sample-count and missing-channel-list controls with otherwise sound framing, checking waveform-record rather than accepting a later duration failure, or narrow the claim. Adding the missing controls is preferred because Scope1 specifically requires these refusals.

S2, waveform.test.ts350-359: the invalid-UTF8 negative overwrites header byte4, inside the samplingFrequency key. Replacing fatal decoding with a lossy decoder can still fail the unknown-key/missing-required-key schema checks with the same waveform-record code. Thus this test does not independently prove strict UTF8 refusal. The separate root diagnostic82-91 correctly corrupts a label value while preserving JSON structure and schema, so lossy substitution would incorrectly accept it. Retain that distinction as a permanent regression or move the author's corruption into a label value. Current production fatal decoder327 is correct.

## Verified clean by source inspection

Framing305-337: eight-byte prefix, explicit LE u32 reads, header cap65536, header overrun, sample alignment, fatal UTF8, JSON parsing and object/schema validation precede the float view. Header cap also bounds the number of parsed channel objects. Header length zero ends in a coded JSON refusal. Total270-273 is a safe integer capped4194304, and exact body byte count354-358 is checked before construction364. No truncation or inferred default count.

Schema: required scalar types and exact SS/16, nullable scale and padding, nonempty channels, explicit status nullable string, unknown-field refusal, no numeric coercion, no reconstructed unit, and parseCount absence preserved. The four-code refusal surface is consistent with the framing sentence in Scope3 and the explicit shared-reader time/calibration clauses in Scope1. Structural error messages do not interpolate input values, labels, keys supplied by the record, or samples.

Time339-352: although it does not separately spell out Number.isFinite(fs), a finite positive reciprocal rejects zero, negative, Infinity, and NaN frequency. Positive finite duration rejects overflowing sample/fs. Given finite duration, the last-sample increment is finite, so finite finalTime also rejects non-finite offset. No offset is defaulted. The source correctly handles the root's finite interval/duration but overflowing offset+last case.

Samples364-379: one aligned Float32Array over the original buffer, no second full sample copy and no recalibration, image LUT or channel transposition. Infinity always refuses. NaN is permitted only with explicit non-null raw padding evidence. Channel-major order and units/status are preserved. The returned sample view retains the entire record including its bounded header, an acknowledged ownership relationship. Caller ownership means callers must not mutate or transfer that buffer while its view is in use.

The zero-copy float view is native-endian. The module explicitly relies on the currently targeted little-endian JS engines. This source review does not certify an untested big-endian JS runtime. Any extension to such a host must add a named refusal or byte-order conversion with honest memory accounting. The LE prefix and literal-float tests establish interpretation on the actual selected engine only.

Author fixtures use independent LE literal IEEE754 words and specification-derived expectations. The sample-bound inclusive control has a complete16MiB body. Interval/duration/final-time overflow controls are complete and isolate their intended refusal. No test silently makes a source-derived numeric result its expected value. The two smaller gaps above remain material to permanent regression coverage.

## Evidence boundary and remaining work

Reviewed canonical CLAUDE.md/WORKFLOW and DICOM expert/tooling guidance, approved F265 Scope2/3 and lead finite-time/calibration rules. No tests, lint, types, Node runtime, native/Cargo, browser, server, GPU, security/CSP, gates, probes or measurements were executed by this reviewer. Only source/plan/identity reads and temporary report writing. The author's initial npx tool mismatch is setup history, not acceptance. Root owns pinned-tool validation and actual receipts.

No public index export or served-library claim is present. Draw/readout/caliper/view/grid/decimation, producer serialization, local and remote consumers, lifecycle, LIBRARY_FILES closure, browser acceptance, size and measurements remain later obligations. This bounded source review cannot approve those. No tracked edits or subagents.
