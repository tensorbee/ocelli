# F-265 first fixtures independent review, pass2

Verdict: 0 defects, 0 smells, 0 nitpicks in the corrected provisional fixture slice. All prior3D/1S/1N findings close. The reader is still a documented always-Err stub and is not approved as an implementation.

Reviewed immutable full tree `f271576fb5ebeeb4fe6104bb5bd83de0160356ab` against `aa9fe3810e1bc07cfa15a0da9fc12445d27bac51` in the F265 worktree. Exactly two files differ: waveform.rs Rustdoc and tests/waveform.rs. Inherited lib.rs exports and record types are unchanged.

D1 closes. AC3 now serializes words1000,7,-500,-9 in channel-fastest order. Demultiplexing gives calibrated channel0 values1000/-500 and raw channel1 values7/-9. Expected bit literals remain0.5/-2.5 and7/-9, with the same independently derived calibration. The comment now describes the actual sample/channel positions. No reader policy is altered to accommodate the old wrong ordering.

D2 closes. NumberOfWaveformChannels uses a checked u16 narrowing, US VR and syntax-aware two-byte payload. MultiplexGroupLabel and ChannelLabel now use SH. NumberOfWaveformSamples remains UL. These repairs agree with the PS3.6 2026d entries independently verified in pass1. The same encoder emits both BE and LE channel scalar words correctly. Other framing, lengths and sample bytes retain their reviewed meaning.

D3 closes. AC3 asserts the full four-sample vector length before its bitwise zip. It also asserts the two-sample-per-channel header, distinguishing complete data from truncated or empty payloads. Added AC2 SS/group-label/channel-label expectations pin the typed metadata order as I/II/III. These values are literal, not derived from the candidate reader. AC4 and both AC5 routes also assert header sample count and exact vector length.

S1 closes. BE OW and LE OB are now separate independently executed test functions, each reaching real Part10 serialization and parse before its own reader call. A refusal in BE cannot prevent the OB fixture being constructed or parsed. Their six literal channel-major bits are unchanged and independently correct. N1 closes: the placeholder error Rustdoc accurately says the positive fixtures require success and fail against the stub.

Inspected `/private/tmp/F265-root-fixture-repair/results.json` and compiled-red.log. They bind exactf271, own101, with five separate named failures, each Err(WaveformError) at the positive require helper. No builder String or parse failure appears. This now qualifies all five intended fixture routes as structurally parsed through the real parser into the refusing stub. It is a meaningful provisional semantic RED, not a successful reader result, gold-output observation, full-IOD conformance certificate or stable-refusal test. The record payload/calibration values have not executed successfully yet.

Flat single-storage API scaffolding remains consistent with the intended WFM1 metadata roles. Stable error vocabulary, limits, padding/sign checks, classifier, calibration completeness, skew/offset, serialization, route/UI, actual worker handoff and measurements remain future slices. Their deliberate absence is not counted as a new defect here.

No source, index or canonical records were edited. No Cargo/rustc/npm/browser/security/guard/probe, fixture execution, encoding, memory or performance command was run by this reviewer. Source and root receipt reads only. This approval is bounded fixture-source readiness for the next implementation slice, not feature completion or permission to merge.
