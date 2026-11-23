# F-202 stage retention independent review, pass2

Verdict: 0 defects, 0 smells, 0 nitpicks in the bounded production/test repair at `29fbdbbe6116ea2d922456acd86700140d859c6d`. Pass1's remaining native OW conversion-vector defect is repaired. The narrow route-owned reuse claim is source-clean. Auto-window/decoder-internal allocation, final artifact evidence and whole-feature acceptance remain separate.

## Exact input and independence

Reviewed full immutable delta against `bdbfca2e84bc61d3d5958c0cc45957e60201dc28`. It changes remote.rs, root-authored additions in remote_independent.rs and the separately reviewer-authored new remote_native_endian.rs. Reviewed production and the root lifecycle addition independently. The authored BE32/odd8 file is not self-approved here. Its staged blob remains `048b917eb552b77a1cd0e5c4a189c53e59a08e62`, and its independent source/math review and execution belong to root. Other previously reviewed presentation/index/UID retention source is unchanged.

## Native word conversion repair

Staged now retains Result<Vec<u8>,RemoteError> for native words. cache_native_words performs the u16 conversion and original-transfer-order serialization once during staging. It uses the actual parsed-value-derived limit, checked word-count multiplication and a fallible exact reservation. Each original native word is serialized into the retained byte buffer. The temporary conversion vector is consumed during this stage operation. It is no longer recreated per decode.

A zero limit returns an empty vector. That correctly covers non-OW and encapsulated paths, and an empty malformed native value still reaches its existing index refusal when decoding. Conversion failures remain stored rather than causing an early staging refusal. Sequence refusal is still applied before the stored conversion result. Existing prepare_instance already requires readable Pixel Data and its byte form, so no missing-element stage/decode boundary is newly weakened.

Per-step OW decode borrows the retained &[u8]. NativeFrameIndex borrows that immutable whole value, checks frame boundaries and emits canonical LE into the existing one-frame buffer. Original BE word order and selected encoded identity bytes remain available, including the checked >=16 aligned raw slice and odd8 logical frame mapping reviewed previously. Unpack remains canonical LE. The old false no-per-frame-allocation comment is replaced by the precise no-per-step-integer-conversion-vector statement.

OB still uses to_bytes, which is borrowed for the actual parser's native OB U8 primitive representation. The native index owns no vector and per-step UID comparison/hash input stays borrowed. Encapsulated range/byte storage and presentation/error results remain stage-owned from pass1. No route-owned integer, requested UID, presentation slot or encapsulated-index collection is introduced per step by this repaired source.

This is deliberately not a blanket no-allocation assertion. Auto-window remains an existing per-step operation, and registered decoder libraries may allocate their own working storage. Stage-time reservations/conversion can allocate. Their costs and any broader performance/memory rule remain subject to the declared separate work and measurement. No allocation benchmark or memory counter was run here.

## Root lifecycle regression

The new invalid-frame-window test uses the complete actual Explicit VR LE Window Center DS element as its search needle. It asserts exactly one occurrence before mutating only the four payload bytes2000 to oops. Tags, VR, lengths, identities, frame count, encoded samples, other frames and transport content length remain unchanged. This repairs the previous author setup collision that matched digits in a UID. The earlier setup failure is not semantic evidence.

The test requires staging to retain all three frames, frame0 to decode, frame1 to return Attribute without changing either public output samples or the full facts record, and frame2 to remain decodable with independently literal400 f32 bytes. It also requires parse_count1. These assertions distinguish an early global stage refusal, an error that poisons other frames, overwritten published state on the malformed window and repeated parsing. The test does not derive expected sample bytes from the cached presentation implementation.

The cached window Result is applied after raw decode/unpack but before public sample writes, matching that failure's previous boundary. The test's full sample/facts preservation assertion therefore exercises the intended public lifetime rather than simply inspecting an internal cache shape. Other existing typed presentation refusals retain their separately reviewed application order.

## Receipts and limits

Inspected `/private/tmp/F202-root-stage-retention/native-word-cache-results.json`: exact29fb records native18 tests and decode-only all-target clippy own0. Root independently reviewed the authored BE32/odd8 fixtures and reports both passing as part of that separately executed suite. Their review is not duplicated as this author's approval.

Subsequently inspected `/private/tmp/F202-root-native-word-cache-final/results.json`: exact29fb wasm32 clippy, release-decode and actual caller each record own0, with artifact SHA256 `eacebd6f55859e8a7c0b486ccd3ac16260e4396ff2b6fdb378e9e6ad298d1b88`. This supersedes the earlier bdb-only artifact limitation for that bounded caller procedure. The separately recorded BE32 identity mutant compiled and returned101, then exact29fb restoration returned0 with identical source. These are root executions, not reviewer executions or self-approval of the authored fixture. Existing full-facts expected content/series literals and memory-growth procedure are not a performance observation.

Pass1's rejected encapsulated_total suspicion remains rejected. No redundant validation guard was added. Current strict parser structure and bounded actual fragments still provide the proven admission boundary. No policy, tolerance, size baseline, parser or gate was loosened.

No Cargo, rustc build, browser, guard, security/CSP check, probe, encoding, memory or performance acquisition was executed by this reviewer. Own work was immutable source/hash and receipt inspection. No tracked source, index or canonical record was edited during this review. Full native-route identity, final integration and feature/sprint acceptance remain broader obligations beyond this source slice.
