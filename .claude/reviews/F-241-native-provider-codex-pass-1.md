# F-241 native Part10 provider independent review

Date: 2026-11-16. Implementation author: GLM. Independent reviewer: Codex `/root/review_f241_identity`. Codex root independently reviewed the same provider, fixtures, manifest and selected contracts and concurs with the three findings.

**3 defects, 0 smells, 0 nitpicks. Changes required.** This is the native provider checkpoint only. No missing later wasm/TS/browser work is newly counted as a defect here.

## Exact scope and evidence

Worker `/private/tmp/ocelli-s48-f241`, delta `e321b15ec666b3c9bebca4089800f6525d30e057` to frozen staged `a445a55a12a7bf1744a1ee205167960c0c10b5b0`. Six changed paths: Cargo.lock, ocelli-dicom frame_open/lib/multiframe/video_stream tests, and ocelli-wasm Cargo.toml. All old twenty-four staged paths remain in the twenty-nine-path union. Cached comparison to the supplied checkpoint and unstaged comparison each returned actual exit 0.

Read approved Part10 provider/declaration/native-fixture clauses, current implementation and tests, relevant parser/metadata/pixel validators, canonical DICOM skill, focused progress handback and captured check/test/clippy/mutation evidence. Own activity was read-only source inspection and git/hash assertions, not execution of Rust code. No source/index/build artifact was mutated and no build, test, browser, GPU, benchmark or nested agent was run. Own identity proof: `/private/tmp/S48-F241-native-provider-review-identity.json`.

## D1: approved real-stream native composition fixture is absent

`crates/ocelli-dicom/tests/video_stream.rs:47-63,744-780,990-1011`.

New provider positives still wrap the old twelve arbitrary A1..C4 bytes. Those are useful extraction sentinels but not the approved independent 64×64 H.264 identity payload. The test comment at 990 says “The prepared stream decodes”, yet the body only calls `Registry::capability` for the UID. That answer does not inspect a single stream byte and cannot establish successful demux or the expected sample table. The twelve-byte body is not the existing identity MP4.

The approved native clause explicitly requires wrapping the independent payload in one .102 fragment and three nonempty even .102.1 fragments, extracting byte-identically including the last fragment. Actual production demux is an available native consumer, rather than a browser-only requirement. Use the existing identity.mp4 and generator/gold provenance, assert both extracted forms equal that exact payload and produce the same real demux facts, including visible extent and sixty samples. Keep arbitrary-byte A.4 unit fixtures where appropriate. Correct capability-only comments and distinguish native demux from later WebCodecs/browser decode.

Actual existing payload: 3701 bytes, SHA256 `521ba8aafed63b63a7414a19c455eb0876d16d60673be0ef6aaf5271983080f9`. Its odd length requires the approved A.4 final-pad/UV treatment when placed in even DICOM fragments. The fixture must not insert a pad inside the logical stream.

## D2: required composed malformed-declaration controls are incomplete

`crates/ocelli-dicom/tests/video_stream.rs:849-900,903-931`.

The nine-element table covers absence only. It does not exercise wrong VR, empty or multiple US values for the required scalar attributes. The zero-dimension comment names both dimensions but only zero Rows is constructed. Number of Frames covers empty, zero, negative, malformed and multi-valued text, but not wrong VR or overflowing signed32 IS. The required unsupported SamplesPerPixel/photometric-layout case is absent, and the bit-layout test has no invalid BitsStored case. These are explicit approved native obligations, not a request for a new general malformed-input suite.

Add actual Part10-to-provider cases for each required scalar's invalid VR/VM shape, both zero dimensions, invalid stored-bit/sample-layout values, and NoF wrong VR/overflow. Preserve monochrome conditional Planar absence and valid Planar1/Allocated16 readability controls. Assert the typed public provider outcome and correct tag/class. Existing shared multiframe tests at `tests/multiframe.rs:225-234` already cover overflow, VM and VR in the shared value parser. That is valid inherited validation evidence, but it does not demonstrate this composed provider's mapping or justify the new “each required declaration” coverage claim. No production arithmetic bug is inferred merely from those missing tests.

## D3: bit-layout failures falsely identify Bits Allocated as invalid

`crates/ocelli-dicom/src/frame_open.rs:1702-1709` and `tests/video_stream.rs:920-929`.

All shared StoredBits errors map to Attribute(0028,0100). The actual existing test supplies valid Allocated8/Stored8 and invalid HighBit6, then explicitly expects the BitsAllocated tag. `StoredBits::new` distinguishes UnsupportedBitsAllocated, InvalidBitsStored and InvalidHighBit, so that information is already available. PreparedVideoError describes an Attribute refusal as the named unusable declaration, and the test prose says the tag is the declaration's own. Both are false for this outcome.

Map the existing shared variants to their respective 0100/0101/0102 tags, or use an explicitly named layout error class that does not falsely accuse one attribute. The latter would require keeping the boundary's typed safe-class contract consistent. Update the assertion rather than preserving the misleading tag. No input values or upstream debug string should enter an error.

This also challenges an untested public-consumer combination: a HighBit value of 256 fails checked conversion and names 0102, while a HighBit6 that converts successfully fails the shared validator and names 0100. The same declaration's diagnostic currently changes to the wrong attribute depending on its numeric range. This is source-derived evidence, not a newly executed runtime probe.

## Confirmed implementation and policy bounds

The encoded entry correctly passes the caller's explicit dataset cap to `parse_part10_with_limits`. Preparation uses one ParsedDicom's own top-level Pixel Data, transfer syntax and projected metadata, reuses video_stream's extraction/A.4/photometric gate, requires NoF presence before the unchanged shared absent-default parser, and returns narrow owned facts. No declared-frame-sized allocation is added. Checked scalar conversions, nonzero dimensions, unsigned representation and SampleLayout validation are present. No new production dicom-to-codec dependency is added. The optional ocelli-dicom edge is activated only by video-worker, with one corresponding local lockfile edge and no version/pin update. Actual activated graph, size and browser proofs remain later obligations as the handback states.

Planar policy clarification, not an additional finding: root interprets “usable scalar” here as exact US VM1, with readable numeric mismatch retained for diagnostics and no full SOP fixed-value conformance gate. This is consistent with the approved no-complete-SOP-validation scope, stream authority, and explicit prohibition on a blanket refusal for readable non-fixed declarations. Multi-sample PlanarConfiguration2 therefore remains a recorded scalar under that selected policy, just as Planar1 does, while the decoded layout stays stream-owned. A short clarification stating this is consistent with the approved contract and does not require a new refusal. No declaration may reinterpret the decoded planes.

Author evidence records check/test/clippy exit0, sixteen suites including twenty-three video_stream tests, and declaration-presence mutation exit101 with the absent-NoF semantic assertion failing, followed by exact source restore and green exit0. Logs were inspected and do prove that presence discriminator. They do not supply the missing real-payload demux or malformed-shape evidence. All wasm candidate transaction, bulk, TS, actual browser and whole-feature acceptance remain separately open.

Pinned provider SHA256: `70aff89a09e34b2129399fbe06a1aec4281e9b50c878f560387218ccf7682afb`. Pinned video_stream test SHA256: `9185be1e1fad4acba372ec52f989c29860dbb61df9991627cc58acf023bad629`. Complete six-path hashes are retained in the identity proof.

Root policy reference: [DICOM PS3.3 C.7.6.3.1.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.3.html#sect_C.7.6.3.1.3) defines the planar declarations and distinguishes the compressed component layout. The selected reader policy above retains readable discrepancies and never reinterprets the stream.
