# F-265 native reader independent review, pass2

Verdict: 0 defects, 1 documentation smell, 1 narrowing-comment nit. All five substantive pass1 defects close in the source. The bounded LE OB allocation is now disclosed, but its remaining universal wording needs correction. No native-slice or feature acceptance is claimed.

Reviewed immutable full tree `38a35909fe827e2f30e765a2b98957afc7be7d21` against `4c41a931117177544eb17d58c57b852c34c3e579`. Exactly waveform.rs and tests/waveform.rs change, +420/-72. lib.rs and the original20 fixtures' code/expectations remain unchanged. Read the actual handoff `/private/tmp/F265-GLM-native-reader-repair-handoff.md`, not its nonexistent alternate name. Canonical DICOM and fixture guidance and the previous current-primary standards checks apply. No source or runtime was executed by this reviewer.

## Closed defects

D1. The computed f64 result is checked for finiteness and `abs() <= f64::from(f32::MAX)` before the only f32 cast. This rejects the independently demonstrated just-above-range value, including its symmetric negative, although either can round to finiteMAX under a cast alone. Exact finite bounds pass. Finite tiny positive/negative values and signed zero are not refused, so the intended rounding underflow behavior survives. Multiplication/multiplication/addition remain once in f64. This is source reasoning for both signs/underflow, not a claim those additional cases have executed.

D2. joined_status now consumes actual Str and Strs components, trims/splits them and preserves nonempty components in file order. A real compound CS value retains UNCALIBRATED and correctly selects raw samples with empty unit despite complete calibration. The reversed-order fixture prevents special treatment of only one component position. No status-based calibration bypass was broadened beyond the approved UNCALIBRATED rule.

D3. Actual sensitivity-element presence now controls raw versus calibrated. Absent remains raw. Present empty or multivalued DS cannot become raw through failed one-text parsing, and uses waveform-calibration instead. The explicit uncalibrated override still wins, as planned. Existing required correction/baseline/unit handling remains unchanged.

D4. Both skew forms conflict by element presence before parsing. Each present single skew/offset must successfully parse a finite scalar, while only genuinely absent values get zero. The helper returns a named error instead of erasing malformed values. Skew conversion, sum and final time checks remain after parsing. Existing neither-present and the added valid TimeSkew+Offset positive preserve the zero/usable paths.

D5. Display scale is read from the top-level object as exactly one F32 value and widened to f64, matching003A0230 FL. Optional absence stays None. Invalid/nonfinite optional values remain omitted, matching prior optional tolerance rather than introducing a new whole-IOD refusal. No positivity requirement or unrelated IOD policy was invented.

## S1, allocation wording is still too broad

The channel-definition count check now correctly precedes sample_words and its optional LE OB raw vector. The exact byte length is checked before that vector. OW still borrows parser-owned words. The source/handoff now correctly identify the possible extra bounded raw-word allocation alongside one calibrated vector, rather than claiming no second copy.

However source statements that the copy only materializes for an otherwise well-formed group, and that malformed input never pays it, remain false without qualification. BitsStored, calibration, skew/offset and individual sample sign validity are checked later inside read_channel, after that copy. The handoff repeats the universal claim. Narrow this to the proven byte-length and channel-definition-count refusal cases. There is no request to optimize the copy or move all per-channel validation, and no measured cost claim. This is the remaining truthful-accounting part of prior S1.

## N1, near-bound narrowing wording

The narrow helper's new comment says a finite f64 above exact f32::MAX does not narrow to infinity and rounds to finiteMAX. That is true only for a sufficiently near-bound value, not every finite f64 aboveMAX. Say it *can* round to finiteMAX, or name the specific tested near-bound value. The actual predicate is correct and remains unaffected.

## Fixture integrity and scope

The test delta only appends12 repair/fallback controls. Original five gold bytes, corrected US/SH VRs, LE/BE order, exact sample lengths and bit patterns are unchanged. Seven previously independently reviewed desired contracts are integrated without weakening gold. Additional reversed status, multivalued sensitivity, absent metadata and valid-skew controls distinguish blanket refusal from the required policies. The new AC11 fixture reaches both missing/empty-label fallbacks through real byte-encoded sequences. Primary nonempty label precedence is source-verified and its basic label values remain covered by original positives, though a conflicting nonempty label versus source meaning is not independently executed by that new fixture.

No new trait/generic/wrapper framework, sample buffer per channel, unsafe, tolerance or baseline change appears. The extra temporary string-reference vectors in status joining are small metadata preparation, not a new calibrated-sample copy or render-loop allocation claim. Parser/record/draw code in later slices is still absent and not approved by this review.

The author handoff records32 fixtures, check and clippy passing under its leased execution. Root's separate scoped checks/mutations/cross-target work were in progress when this source verdict was written. They must bind their own actual tree and source hashes. The old4c41 seven-control run remains1positive/6semantic failures and motivates these repairs, not a current green result. This reviewer ran no Cargo/native/npm/browser/security/probe/gate, encoding, memory or performance execution and made no tracked/index/canonical edit.

WFM1 serialization, shared parser and UI/draw, local/remote routes, real worker lifetime, cross-target qualification, full-limit timings and whole-feature completion remain separate obligations. The two remaining source-comment corrections need their own immutable confirmation, without repeating unaffected acquisitions solely for prose.
