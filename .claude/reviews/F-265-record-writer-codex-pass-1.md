# F-265 native WFM1 writer independent source review, pass1

Final frozen full tree **da147746dbe37b488c23b23ba0c5d076c2f1e035** over accepted44d59d68c9d3c64b3cdbb9952f9b99c0e1759123 in `/private/tmp/ocelli-s48-f265-glm`. Initial reviewed candidate465e32aa4f55174b85bf46f823f8f787c5b0b012 has identical production bytes. The final child changes only new-test lint style. Read immutable three-file delta, approved Scope2 schema and final author receipt. No native/browser execution, builds, tests, probes, measurements, security work, product/index edits, GLM or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** within this bounded native writer component. Root's independent native-to-JS consumer composition remains separate. This is not route, decode adapter, worker or whole-feature acceptance.

## Schema and trusted accepted data

The public signature is the assigned write_waveform_record(&Waveform,Option<NonZeroU32>)->Result<Vec<u8>,WaveformError>. Waveform's fields remain private and external accessors borrow immutable header/samples, so the writer consumes the existing reader's accepted calibrated state rather than accepting a second arbitrary calibration representation. The reader and its calibration arithmetic are unchanged.

Borrowed Serialize metadata uses camelCase fields, retaining null displayScaleMmPerS/paddingValue/status. A local None omits parseCount entirely. NonZeroU32 serializes the caller's supplied positive count, with1/u32::MAX controls. It does not manufacture, increment or reset a counter. Actual decode-stage provenance remains the future caller's responsibility.

Output starts literalWFM1, then a little-endian u32 padded header length, one UTF8 JSON object padded with0x20 to four-byte alignment, then channel-major f32 little-endian words. No host-endian cast, second calibration or separate full-sample Vec appears. NaN padding stays in the binary sample payload rather than entering JSON or becoming zero.

## Bound, allocation and refusal ordering

HeaderBytes is private and accepts at most65536 actual serialized bytes. The check is on writer byte slices after UTF8/JSON escaping, not characters or an unescaped label length. Its initial try_reserve_exact(65536) funds every accepted append. no attacker-sized intermediate JSON String is formed. The invariant keeps length<=limit, so limit-minus-length arithmetic is safe.

Padded length uses checked add and alignment and is checked against65536. Checked channel/sample product must match the borrowed sample count, be positive and stay within4194304. Checked payload and prefix/header/body total precede the fallible output reservation. Subsequent prefix/header writes, space resize and per-sample stack-byte appends fit the reserved total. The only full-size new body is the required output record itself. Original samples remain live and borrowed, alongside bounded header scratch. This is source accounting, not an allocation/RSS measurement.

Framing, serializer and allocation failures map to the static Record variant and static waveform-record code/sentence, discarding data-bearing serializer causes. No input label, unit, status, header or sample value is interpolated into the returned error. Existing WaveformError vocabulary is otherwise preserved.

## Independent fixture assessment

The accepted reader fixture has interleaved signed16 words1000,7,-500,-9, calibration0.001*2 with baseline-1.5 for channel0, and UNCALIBRATED raw channel1. Expected channel-major output is0.5,-2.5,7,-9. The literal LE bytes correspond to IEEE words3f000000,c0200000,40e00000,c1100000. The test does not derive these expected bytes from the writer. Sample skew2/fs500 plus Channel Offset0.001 independently gives first timeOffset0.005. The raw channel removes those skew/offset elements and reports0. Padding7 affects only the raw first sample, whose output is asserted NaN while the other literal words remain. Display scale25 is carried, not applied.

Unicode/quote/newline inputs round-trip escaped JSON and explicitly contain UTF8c3a9. four suffix lengths exercise all padding residues and require only spaces after the JSON. These are in-memory/admitted-reader serialization inputs, including adversarial overlength labels, not claims of full DICOM SH/charset or CIOD conformance. The ordinary calibration artifact uses labelII. Oversized multibyte and quote-expanding labels require static Record refusal then a valid retry. The exact padded-limit test uses a baseline length to construct a boundary label, but its expected admitted length65536 and next-byte refusal are literal independent contract limits, not copied writer thresholds.

There are six validating tests plus the seventh opt-in synthetic artifact emitter. An unset emitter environment does not itself acquire an artifact. Final receipt separately records the actual enabled emitter execution and356-byte output (332 padded header plus8-byte prefix and16-byte payload), SHA256ca9ac50739e8df3fbc3b978bf9925b6d57d72d70f0112b2b5ffe5424f915732b. This is inspected author artifact evidence, not a reviewer acquisition or JS parse.

## Final evidence and remaining scope

Final source-stable author receipt records writer7, unchanged reader32, crate check/clippy, owned formatting and actual native artifact generation own0. Earlier465e clippy101 and initial format1 are explicitly retained failed checks caused by new-test panic/indexing/style. They are not called green. Final test changes replace those constructs without changing values or production behavior. Reader fixture hash remains unchanged. Root owns independent replay and composition with the already reviewed JS parser.

Exactly waveform.rs, lib.rs re-export and new tests/waveform_record.rs differ. No Cargo dependency, metadata schema, route, ABI, bulk ownership, parse counter, page/worker or browser change is included. Wasm export/serving/HTTP producers, actual decode-stage counter forwarding, integrated browser and final feature inventory remain open.

Immutable SHA256 values:

- `crates/ocelli-dicom/src/lib.rs`: `3c8fb21058865c8a324427604027f725f2e23648f3ee8db5e3d51c911fa1af74`.
- `crates/ocelli-dicom/src/waveform.rs`: `a194e11fd444b485feb2b98652fc93291e72bf405e7322b1be31715fc57986b3`.
- `crates/ocelli-dicom/tests/waveform_record.rs`: `aebf5749c76a6b2e0feb56a208df1dccd8bcfde7a8a6e661c5a1a77cc83ec912`.
