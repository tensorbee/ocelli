# F-202 native endian repair independent review, pass1

Bounded source-delta verdict: 0 defects, 0 smells, 0 nitpicks. The canonical-output unpacking defect is repaired in source. Native big-endian32-bit and odd8-bit OW route execution, complete identity qualification, new-tree wasm artifacts and known D3 allocations remain separate requirements. This is not whole-feature approval.

## Exact input

Reviewed immutable full tree `ee696a730bae060a9dff1bda1800ec1711506cd4` versus `c669a7026a615af2f53400e872dd8e8833e319b1`. Only remote.rs and tests/remote_independent.rs change. Complete source/test diff inspected, with actual NativeFrameIndex word mapping, output-length and whole-value validation, StoredPixelDescription unpack contract and the actual wasm caller source/receipts. No changing worktree content was used.

## Canonical output and encoded native identity

Every decoded frame is now unpacked as LittleEndian, matching the actual native decoder and registry canonical-container contract. Original transfer order remains used only to reconstruct parsed OW words for native input indexing and to select encoded identity bytes. This removes the double-endian interpretation of canonical output.

For BE samples with Bits Allocated at least16, frame byte lengths and starts are word aligned. The encoded identity selects the original reconstructed native value slice at frame_index*frame_bytes.len(), with checked multiplication/addition and checked range. It hashes those bytes with the actual transfer syntax and proven staged instance UID. It does not hash the canonical byte-swapped raster for this branch. An unavailable range still refuses Decode after existing index validation.

The change from the intermediate ==16 condition to >=16 correctly includes32-bit samples carried as OW words. OW's physical exchange is per16-bit word, not an unconditional reversal of a32-bit integer. For example the canonical little-endian32-bit container78,56,34,12 for0x12345678 has BE OW physical word bytes56,78,12,34. The unchanged NativeFrameIndex XOR1 mapping restores the canonical container. The new identity slice retains the original four physical bytes. Checking32-bit frame alignment rather than assuming per-sample full reversal is important here.

For8-bit cells, the fallback retains the logical decoded cell byte values after complete-value OW mapping. A frame with an odd logical byte count can cross a physical word shared with the next frame. Taking a contiguous physical slice for that frame would include the wrong neighbor byte. Actual existing native tests describe two three-byte frames with physical bytes2,1,4,3,6,5 and canonical frames1,2,3 and4,5,6. The retained index resolves that global pair mapping before selecting frame bytes. This also avoids including another frame's cell in the selected frame's content input. Final unused physical-word bits stay under the existing NativeFrameIndex contract. No new per-frame padding rule is introduced.

These are source/independent arithmetic conclusions. The new independent route fixture directly exercises16-bit, not32-bit or odd8-bit OW. Full route acceptance and any claim to close all native identity cases need the additional controls. D3 word materialization/index allocation is unchanged.

## Independent16-bit fixture review

The fixture writes little-endian Part10 file meta naming Explicit VR Big Endian, then independently converts each dataset tag, explicit length and US/OW payload word to BE. File meta stays LE. Its dataset uses only the short VR forms and OW long form handled by that conversion. It encodes the non-symmetric stored value4660=0x1234 as physical bytes18,52. The literal expected f32 output bytes are0,160,145,69, and the literal content identity is7832604162562479415.

Independently recomputed both expectations: exact scalar4660 has that binary32 representation, and length-prefixed FNV1a64 over instance2.25.2020001, syntax1.2.840.10008.1.2.2 and encoded bytes18,52 gives7832604162562479415. Reviewer arithmetic receipt `/private/tmp/F202-reviewer-native-endian-arithmetic.json`, own0. That receipt also independently checks the32-bit word and odd8-bit pair examples above without invoking product code.

Inspected actual pre-fix compiled semantic RED: tree43cd7620dbff29ed6932aba0e9f9bdfa9b5fa131, own101, decoded samples differed from the literal expected value. This is a real wrong-sample assertion, not setup failure. Repaired-results records four native tests and scoped all-target clippy own0 at intermediate4234580e8dd902e7f05ea1f009db0cce5cecb38d. Exactee696 subsequently broadens16 to>=16. Therefore those receipts are not silently attributed to executing the new32-bit branch at ee696.

## Address cfg and actual previous-tree wasm evidence

next_address and its initializer are now cfg(not(wasm32)), matching the sole branch that reads them. Actual wasm address_for still obtains addresses from real slices. No host counter replaces a real wasm pointer or vice versa, and ticket state remains present on both targets.

Inspected the separately executed actual generated-module caller for c669: receipt own0, wasm SHA256 `4e2366c5d9a9333a0c3a4b61ed758698ed759659cf50163b54577ed56561bed3`. Its source imports the actual built bulk.js holdSessionBytes/exportDecodedFrame adapter, stages the real synthetic multipart body, checks ticket ownership, observes frame sequence0,1,2,1,0 with literal sample/masked-facts expectations, retains addresses, performs functional memory.grow and checks stale-ticket refusal on a new allocation. This provides the previously pending actual boxed-facts/bulk-caller observation for that earlier tree. It explicitly excludes content and series identity and is not a benchmark or memory measurement.

The first wrong built-caller path is retained as setup evidence, not a semantic negative. No actual wasm rebuild/caller result for ee696 was available at this review point, so old-tree artifact evidence is not promoted to final-tree acceptance. The public bulk caller source is unchanged by this two-file delta.

## Limits

No Cargo, rustc build, browser, guard, security/CSP check, probe, encoding, timing, memory or performance acquisition was executed by this reviewer. Own execution was independent integer/scalar arithmetic only. No tracked source, index, canonical record or artifact was edited. The repaired source is suitable for the next bounded verification stage. Remaining allocation work, full identity tests, final matched wasm/caller and overall feature acceptance remain open.
