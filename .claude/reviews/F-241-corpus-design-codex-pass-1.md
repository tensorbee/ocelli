# F-241 synthetic corpus design independent review, pass 1

Authority: canonical `.claude/plans/F-241-design.md`, final Synthetic corpus and evidence completion amendment. Reviewed full plan SHA-256 `38e0c922b7484e800b311367a518c3b97f339a1fde026287f5e5b825fc81d4ec`, preserved at `/private/tmp/S48-F241-corpus-design-review-pass-1-plan.txt`. Native provider reference is immutable accepted `75ad453628d4564974c1a19771003a6d8d309ca7`. Benchmark fixture helper reference is immutable `1b647d5e37792565b92e11273c9194cd859b3fc1`. Existing canonical corpus and oracle scripts were read without changing them.

Result: 0 defects, 1 smaller issue, 0 nitpicks. Clarify S1 before implementation grant.

## S1. Explicit empty Basic Offset Table for the non-fragmentable MPEG-2 case

The draft says the .1 rows carry three fragments and an empty offset table, then says only that non-fragmentable rows carry one fragment. PS3.5 8.2.5 requires an empty Basic Offset Table for MPEG-2 Main Profile / Main Level, independently of fragmentability. The existing `scripts/corpus_synth.py:1173` encapsulate_codestream helper calls pydicom encapsulate with its populated-table default. The accepted native `video_stream` at `crates/ocelli-dicom/src/frame_open.rs:1046` concatenates fragments without validating the table. Therefore a natural implementation using that helper for .100 can publish BOT=[0], and successful native extraction plus correct host digests would not detect this conformance error.

Concrete resolution: require the existing empty_table helper for all eight generated video cases, including every non-fragmentable single-fragment case. Add an independent audit or generator control refusing a populated table on the MPEG-2 cases. All eight using an empty table is a valid explicit fixture policy. Preserve even split positions and allow padding only on the final fragment. [PS3.5 8.2.5](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.5.html) is the normative requirement.

## Other challenged boundaries

The image registry remains exactly nineteen required syntaxes. A distinct known sixteen-UID stream set and required video category avoid weakening either image completeness or unknown-UID refusal. Eight positive codec/container cases are not sixteen profile-conformance claims. The specific .103 BD restrictions, .105 packing and .106 dependent-view gaps remain explicit, and bare Annex B fixtures do not become conforming H.264 or HEVC DICOM positives by relabelling.

The proposed bounded native example can compose existing Part 10 preparation and codec demux once, preserving the parsed object's own UID and declarations. Host ffmpeg then checks the actual extracted bytes independently. The audit must bind each encoded digest, source fact and decoded native-depth plane digest to the same case and fail an extraction error. It correctly leaves MPEG-2 Ocelli decoding to F-242. This is not WebCodecs, wasm or GPU evidence.

Main10 retains unsigned16/10/9 declarations and right-aligned yuv420p10le words. Its scaled marker levels64/356/648/940 and neutral512 preserve the original symbol spacing without an eight-bit gold conversion. Independent actual-picture identity and short/extra/nonzero-exit checks prevent frame-position-derived or modulo256 gold. The draft requires exact host commands and versions for this future extension rather than claiming the current H.264 helper already supports Main10.

The existing image digest route can remain intact alongside a separate stream audit. Every new manifest row still enters the existing reference attempt accounting. Actual unsupported dispositions remain pending and cannot be invented before a reference error. No image tolerance, unknown syntax allowance or corpus gate is disabled.

Normative current pages were read directly and identify themselves as PS3.5 2026d. MPEG-2 PAL720x576 at25 is allowed. H.264 and HEVC require MP4 or MPEG-TS, and their listed colour declarations agree with the proposal. HEVC Main10 uses the stated16/10/9 descriptor. Stereo distinctions agree with the named gaps. Sources: [8.2.7](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.7.html), [8.2.8](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.8.html), [8.2.9](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.9.html), [8.2.10](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.10.html), [8.2.11](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html).

No product edits, corpus generation, host encode/decode, process acquisition, Cargo, browser, GPU, performance, security or broad check was run. This is design review, not implementation acceptance or a corpus coverage pass.
