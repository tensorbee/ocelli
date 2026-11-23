# F-241 native Part10 provider independent review pass 2

Date: 2026-11-16. Implementation author: GLM. Independent reviewer: Codex `/root/review_f241_identity`. Root final review remains separate.

**0 defects, 0 smells, 0 nitpicks. Bounded native checkpoint clean.** The three prior findings are closed. This is not approval of later wasm/TS/browser layers or whole-feature completion.

## Identity and review scope

Worker `/private/tmp/ocelli-s48-f241`, unchanged HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`. Reviewed delta `a445a55a12a7bf1744a1ee205167960c0c10b5b0` to staged `a8d31c30f357ac365ef27b9a76b79fea43d8fa7f`.

Only frame_open.rs, video_stream.rs tests and the appended plan clarification differ. The prior plan bytes are preserved as a prefix. All twenty-nine staged union paths remain, including the twenty-four pre-provider paths. The optional dependency, lockfile, shared multiframe parser and all earlier video lifecycle code are unchanged by this repair.

Read the complete repair diff, affected helpers and consumer assertions, selected approved contract, current shared StoredBits and SampleTable contracts, focused progress handoff and author check/test/clippy/mutation records. Own read-only git/hash assertions returned exit 0, proving the exact staged tree and empty unstaged tracked diff. No Rust execution, source/index mutation, artifact build, browser, GPU, benchmark or nested agent was used.

## Closure of prior findings

D1 closed, `crates/ocelli-dicom/tests/video_stream.rs:1201-1247`. The new real-stream control reads the existing 3701-byte identity MP4, builds a one-fragment .102 and a three-fragment .102.1 Part10 object, and asserts exact extracted-byte equality with the input for both. Each form has UV Total Length 3701 and only one final zero pad. Fragment lengths are 1400, 1400 and 902 in the split form, so no interior pad alters the logical stream. The actual payload SHA256 independently remains `521ba8aafed63b63a7414a19c455eb0876d16d60673be0ef6aaf5271983080f9`.

The control invokes production demux on both extracted streams and the independent payload, compares the full SampleTable, and asserts MP4, sixty samples and visible 64×64. SampleTable equality includes sample records, timescale, reconstructed bytes where applicable and codec configuration. Input byte equality supplies exact MP4 sample-data identity as well. The capability-only comment now explicitly says it inspects no stream bytes and proves neither demux nor decode. Browser WebCodecs remains a later obligation.

Evidence qualification: this real-stream test uses `try_prepare`, lines 746-755, which calls `parse_part10` and `prepare_parsed_video_instance`. It does not itself replay the bounded encoded entry. The caller-cap control separately exercises `prepare_video_instance` on the smaller extraction fixture. The encoded wrapper's direct bounded-parser-to-shared-preparer composition is unchanged and inspected. Real-stream demux and bounded-entry cap proof are therefore separate evidence claims, not a newly executed end-to-end bounded identity test. That distinction does not reopen the original real-payload finding.

D2 closed, tests 988-1099 and 940-977. Every one of the eight required US scalar fields now has actual Part10 wrong-SS-VR, empty and VM2 controls naming its own tag. NoF adds wrong US VR and signed32 overflow, alongside prior absent/empty/malformed/zero/negative/VM2 controls. Zero Columns and both-zero dimensions supplement existing zero Rows. Unsupported channel/photometric pairs exercise two samples under H.264 YBR_PARTIAL_420 and three under MPEG-2 MONOCHROME2. Unsupported allocated width, invalid stored widths and checked-conversion cases are added. Existing conditional monochrome Planar absence and readable Planar1/Allocated16 mismatches remain intact. These are composed provider outcomes rather than assertions only against the shared scalar parser.

D3 closed, `frame_open.rs:1709,1759-1765` and tests 940-977. Shared UnsupportedBitsAllocated, InvalidBitsStored and InvalidHighBit now map to 0100, 0101 and 0102 respectively, without copied validation arithmetic or input values in errors. HighBit6 and HighBit256 both name 0102, closing the prior consumer inconsistency across shared-validator and checked-conversion paths. The fallback is outside the current StoredBits constructor's three possible error classes and does not change current refusal behavior.

## Plan and evidence boundaries

The short plan append clarifies the selected policy consistently with the prior root/reviewer ruling: usable Planar means exact US VM1, readable mismatch remains diagnostic, no complete SOP fixed-value validation or enum-range refusal is added, and decoded planes remain stream-owned. Planar1 or Planar2 never reorders the stream. No earlier approved text, budget, tolerance or dependency policy is changed.

Author records report actual check/test/clippy exit 0 and twenty-eight video_stream tests green. I inspected the focused green log and semantic mutation logs: restoring the wrong HighBit tag fails the named bit-layout test, and removing zero-Columns validation accepts the malformed fixture and fails the dimension test. Each mutation has twenty-seven passing tests and one semantic assertion failure, rather than compilation failure. Restored source hash matches the frozen provider and the final focused run has twenty-eight passing tests. Those executions and gate receipts remain author evidence, not independent re-executions by me.

Own identity proof and retained author-log hashes: `/private/tmp/S48-F241-native-provider-review-pass2-identity.json`.

| Path | SHA256 |
| --- | --- |
| plan | `cb66711691df04ef6f1c5c07c9c89b50fb34f2d6ba608271bfb901ac9c0ebd99` |
| frame_open.rs | `a2c288294b3570271adfd9e36236122c7dd42f26079c82f5f21b2a10d6e0769d` |
| video_stream.rs tests | `43bac392d3f92a980221b6fdcf8c6c44262a500428547b7a74eb26963b5074a7` |

No broader malformed-stream safety, decoder availability, actual wasm size/graph, lifecycle integration, browser publication or whole-feature acceptance is inferred. Those later assigned layers remain open and root retains final review ownership.

## Root final native checkpoint ruling

Codex root concurs with the clean bounded review after checking the repair delta, shared error mapping, fixture composition and captured validation. Native checkpoint a8d31c30 is approved for the next wasm-layer assignment. The real identity demux and bounded cap evidence remain separate claims, as described above. The next layer also adds a direct bounded-entry real-identity assertion before extending the production transaction. This is not whole F-241 acceptance or integration approval.
