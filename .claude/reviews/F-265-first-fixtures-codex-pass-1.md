# F-265 first fixtures independent review, pass1

Verdict: 3 fixture defects, 1 evidence-qualification smell, 1 documentation nit. This is review of provisional test-first inputs and API scaffolding, not reader implementation or acceptance.

Reviewed immutable full tree `aa9fe3810e1bc07cfa15a0da9fc12445d27bac51` against `29fbdbbe6116ea2d922456acd86700140d859c6d`. Exactly three files add532 lines: dicom waveform.rs, lib.rs exports and tests/waveform.rs. The documented always-Err reader and placeholder error vocabulary are deliberately incomplete and are not counted as defects. Read the relevant approved F265 Scope1/WFM1 and AC2 to AC5 contracts and independent expected.json. Also read current official PS3.3/PS3.6 2026d primary pages, without running fixtures or changing source.

## Findings

D1. AC3 serialized channel order contradicts its own expected values. With two channels, the wire words `[1000,-500,7,-9]` mean channel0 samples `[1000,7]` and raw channel1 samples `[-500,-9]`. The expected calibrated `[0.5,-2.5]` and raw `[7,-9]` instead require wire words `[1000,7,-500,-9]`, bytes `E8 03 07 00 0C FE F7 FF`. Fix the input and its explanatory comment, retaining the independently correct gold. Do not implement a special channel-major input path to satisfy this fixture. Channel-fastest encoding is explicit in [PS3.3 C.10.9.1.7](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.9.html).

D2. Three attributes written in these purported positive byte fixtures have the wrong explicit VR. NumberOfWaveformChannels `(003A,0005)` uses UL/four bytes but requires US/two bytes. MultiplexGroupLabel `(003A,0020)` and ChannelLabel `(003A,0203)` use LO but require SH. NumberOfWaveformSamples remains correctly UL. Correct the emitted VRs and channels scalar encoding with a checked narrowing at the fixture boundary. Parser tolerance of a well-framed wrong VR is not proof of a standards-derived positive attribute. These registry entries were directly verified in [PS3.6 2026d chapter6](https://dicom.nema.org/medical/dicom/current/output/chtml/part06/chapter_6.html). This is one shared-builder defect with three sites, not a demand for a full SOP/IOD validator.

D3. AC3 never asserts the sample vector's length. Its zip against four expected words stops at the shorter iterator. A reader returning the expected two channel headers and an empty or truncated sample vector can therefore pass the sample assertions. Assert exactly four samples before comparing all four literal bit patterns, as AC2/AC4/AC5 already do for their respective lengths. Header count/unit assertions do not prove payload completeness.

S1. LE OB has not reached the stub in the reported RED. AC5 first executes `require(read(BE,...))`. The always-Err stub makes require panic there, before constructing, serializing, parsing or reading the later LE OB group. The log proves the BE route reached the stub, not the OB route. Split the two independent positive routes into separate tests or independently parse/read both before requiring success. Then retain a new compiled semantic RED for each. The current combined test can be a valid later parity test, but the handoff's claim that both serialized forms demonstrably reach the provisional reader is not supported by this run.

N1. WaveformError's Rustdoc says the fixture tests assert refusal through Result::is_err. They actually demand Ok through require and fail on the provisional refusal. Describe that intended positive-contract RED accurately.

## Verified scaffolding and arithmetic

The API carries one private channel-major Vec<f32> on Waveform with borrowed samples/header access, not duplicated calibrated payloads inside each channel. Header/channel fields match the intended WFM1 metadata roles at this stage. The placeholder new constructor and refusal type are honestly provisional. No serializer, classifier, stable code vocabulary, limits or reader completeness is inferred.

The independent explicit-VR encoder uses syntax-aware tag/scalar/item lengths, with file meta always LE and dataset BE when selected. SQ/item lengths and OW/OB long headers have correct structural form for the actual fixture data. The BE fixture explicitly writes its channel-item US values in BE as well as its data words. The LE and BE AC2/AC5 word literals describe the same signed values and expected channel-major vectors. No reader-generated output is used to form gold. Wrong VR issues above remain distinct from byte framing.

For calibration, baseline belongs in physical output units after sensitivity/correction. Thus the intended1000/-500 values produce0.5/-2.5 with gain0.002 and baseline-1.5. For signed12-in16, FFFF/07FF/F800 conformantly extend to-1/2047/-2048, giving exact rationals-751/500,1297/500 and-1399/250. Their expected narrowed bit patterns bfc04189/40260419/c0b3126f agree with the separately prepared record. These gold values should remain unchanged while D1 fixes the wire arrangement. [PS3.3 C.10.9](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.9.html) supplies calibration and sign-extension semantics.

Full-IOD Type1 completeness is not claimed by these narrow reader fixtures, and no absence of ChannelSource/Originality/skew controls is counted as a reader defect in this intentionally limited assignment. Broader admission/refusal, padding, skew, finite calibration, classifier, record serialization and UI/worker controls remain the explicitly assigned next slices.

## Stage qualification

Inspected `/private/tmp/F265-GLM-first-fixtures-testlog.txt`: four tests compile and fail on Err(WaveformError) at require, own101 per the retained invocation. This establishes that AC2 LE OW, AC3's currently misarranged LE OW, AC4 LE OW and AC5 BE OW have structurally parsed through the real parser into the stub. It does not establish a correct reader, correct expected outputs, standards-conforming VRs or parsing of AC5's starved OB fixture. Stub RED alone cannot reveal D1 or D3, which require independent fixture review before implementation.

No Cargo/rustc/npm/browser/security/guard/probe, fixture execution, encoding, memory or performance command was executed by this reviewer. Primary standards reads and immutable source/log inspection only. No tracked file, index or canonical record was edited. Completion and merging remain blocked.
