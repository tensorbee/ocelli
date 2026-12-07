# F-242, MPEG-2 video decoded in Rust

**Status**: approved
**Epic ref**: E4.12
**Sprint**: S48
**Estimate**: 8w

Story row, `docs/sprints/BACKLOG.md`: "MPEG-2 video decoded in Rust: the four MPEG2 MP@ML and MP@HL transfer syntaxes decoded by a decoder written here from ITU-T H.262 with no dependency, in the program stream and bare PES as well as F-241's containers, so a local MPEG-2 file plays in the folder viewer and @ocelli/core where cornerstone3D 5.8.2 needs a transcoding server, with hand-computed fixtures for inverse quantisation and prediction, IDCT accuracy measured, size and speed recorded, and every MPEG-2 stream this decoder cannot decode refused by name". Layer All, depends on F-241, milestone M20.

`allocation.json` notes: "Decided by the operator on 2026-11-07, F-241 question 4: a Rust MPEG-2 decoder now, so local MPEG-2 files play, beating cornerstone, its own story by question 9. No dependency unless docs/SOURCE-POLICY.md is satisfied. The patent position is what the policy's patent section relies on and is marked for verification. Questions 1 to 6 answered by the operator on 2026-11-07: proceed on patents with the Malaysian risk recorded, f64 IDCT, MONOCHROME2 as the Y plane, libmpeg2 and ffmpeg's decoder source read-blocked, real-time thresholds, synthetic clips with a recorded assessment of the conformance streams."

**Why E4.12.** E4 is the codec epic and F-241 took E4.11. E4.9 stays free for the reason F-241's plan gives, F-145's recorded `E4.9 (UNRESOLVED)` defect.

**Why S48.** It depends on F-241 in S47, for the demuxer, the `VideoStream` interface, the `YBR_PARTIAL_420` conversion and the frame-identity clips, and `docs/sprints/SPRINT_PLAN.md` never places a story at or before the sprint holding what it depends on. S48 holds F-121 and F-122 at 16w, and this story takes it to 24w. If F-241 carries out of S47, this story moves with it.

The operator answered questions 1 to 6 on 2026-11-07. Every answer is applied below and recorded under "Decided by the operator on 2026-11-07". The plan is approved with no deviation row. The approving change writes the two read-blocked rows of question 4 into `docs/SOURCE-POLICY.md`'s "Extensions to the table" and the operator's patent decision into its patent section. The estimate rose from 7w to 8w for the checker enforcement of question 4 and the work of questions 3 and 6. Every repository path below was read on `sprint/s46` at 97b1e93d, and `scripts/source_provenance_check.py`, `scripts/guards/catalogue.py` and `scripts/tests/test_source_provenance_check.py` at 4fede25. ITU-T H.262 was not opened for this draft, and every clause number below is the lead's recollection of its structure, marked for AC14. dwv, Horos and Grok were not opened. No MPEG-2 decoder's source was opened, question 4.

## Normative source, transcribed

### HLD section 21, `docs/hld/18-codec-registry.md`

F-241's plan transcribes the `Decoder` trait and the registry rule. This story adds no `Decoder` implementer. MPEG-2 frames depend on earlier frames, so the decoder is a session behind F-241's `VideoStream` interface, item 1 of F-241's "What the specification does not cover".

### DICOM PS3.5 2026d, sections 8.2.5 and 8.2.6, read at dicom.nema.org on 2026-11-07, reconciled against 2026e by AC14

```text
8.2.5   MPEG2 MP@ML. Photometric Interpretation (0028,0004) shall be
        YBR_PARTIAL_420 in the case of multi-component data, and MONOCHROME2
        in the case of single component data. Bits Allocated 8, Bits Stored 8.
        Rows, Columns, Cine Rate (0018,0040) and Frame Time (0018,1063) consistent
        with Main Profile / Main Level: at most 720 by 480 at 30 per second or
        720 by 576 at 25 per second.
        "For the Non-Fragmentable Encapsulated Transfer Syntax, one Fragment
        shall contain the whole MPEG2 stream. For the Fragmentable
        Encapsulated Transfer Syntax, the stream may be segmented into
        multiple Fragments."
        "The container format for the video bit stream is not constrained.
        For example, it may MPEG-2 Transport Stream (MPEG-TS), MPEG-2 Program
        Stream (MPEG-PS), MPEG-2 Elementary Stream (MPEG-ES), MPEG-2
        Packetized Elementary Stream (MPEG-PES)" or MP4.
        "When decompressing, should the characteristics explicitly specified
        in the compressed data stream be inconsistent with those specified in
        the DICOM Data Elements, those explicitly specified in the compressed
        data stream should be used to control the decompression."
8.2.6   MPEG2 MP@HL. As 8.2.5, and "Rows (0028,0010) shall be either 720 or
        1080", "Columns (0028,0011) shall be 1280 if Rows is 720, or shall be
        1920 if Rows is 1080", at 25, 30, 50 or 60 per second.
```

Read through the site's own summary, as F-241's transcription was, and checked against the text by AC14. The review checked the transcription against PS3.5 2026e, whose 8.2.5 and 8.2.6 carry it unchanged in substance, and noted three things the site's summary omits from 8.2.6: that 1080 by 1920 at 50 and 60 per second progressive is not supported, that Frame Time Vector is an alternative to Frame Time, and that aspect_ratio_information shall be 0011.

### DICOM PS3.6 2026d, Table A-1

`1.2.840.10008.1.2.4.100`, `.100.1`, `.101` and `.101.1`, MPEG2 Main Profile at Main Level and at High Level, each with its fragmentable form. Transcribed in F-241's plan.

### DICOM PS3.3 2026d, C.7.6.3.1.2, YBR_PARTIAL_420

The forward equations, transcribed in F-241's plan, whose conversion this story reuses unchanged.

### ITU-T H.262 | ISO/IEC 13818-2, not yet transcribed

H.262 is the same text as ISO/IEC 13818-2. The in-force 02/2012 edition is payment-only at ITU, and only superseded editions and the Amd.4 (02/2012) prepublished text are served free, so this story reads the editions AC14 could obtain, the Amd.4 text and the superseded 02/2000 edition. The implementer transcribes, before writing code, from the edition AC14 names:

- clause 6, the syntax and semantics of the sequence, sequence extension, GOP, picture, picture coding extension, quantiser matrix extension, slice and macroblock layers,
- clause 7.2 and Annex B, the variable length codes, Tables B.1 to B.16,
- clause 7.3, the zigzag and alternate scans,
- clause 7.4, inverse quantisation: the intra DC rule by `intra_dc_precision`, the formula for the other coefficients with `quantiser_scale` and the weighting matrices, saturation to `-2048 ..= 2047`, and mismatch control on coefficient 63,
- clause 7.5 and Annex A, the IDCT definition and its accuracy requirement,
- clause 7.6, motion compensation: frame and field prediction, 16 by 8 prediction, dual prime, half-sample interpolation with its rounding, and the forming and combining of predictions,
- clause 8, the Main profile and the Main and High levels.

The lead's recollection, not a transcription: inverse quantisation and prediction are exact integer arithmetic, and the IDCT is not. Annex A defines the ideal IDCT and requires an implementation to meet an accuracy test, so two conforming decoders may differ by a level in a block and the difference may accumulate along a prediction chain until the next intra picture. That is why AC9 measures and does not compare for equality.

### ISO/IEC 13818-1, systems

The program stream pack and system headers, the PES packet header and its timestamps, read by the demuxer. F-241 reads the transport stream from the same standard. The implementer transcribes the fields from the edition AC14 names, ITU-T H.222.0 being the same text and free.

### What the HLD does not give

No HLD section mentions video or MPEG-2. Everything below about decoding is the lead's, built on H.262.

## What the specification does not cover

1. **Where the decoder sits.** A session behind F-241's `VideoStream`, in `ocelli-codec/src/video/mpeg2/`, fed the sample table F-241's demuxer builds, decoding from a random access point to the requested sample. A random access point is an I picture that begins a GOP or follows a sequence header. Both targets call the same session: the folder viewer's local process natively, and `@ocelli/core` in the wasm module F-241's AC21 places video in. No WebCodecs object is involved, so D-32 does not apply and nothing crosses the boundary but encoded bytes.
2. **Output.** Three 8-bit planes, `I420`, the shape F-241's conversion already accepts, so stage 4 is unchanged. Display order is the sample table's presentation order, and B pictures are reordered as H.262's display process gives, never by time multiplied by rate.
3. **Interlace.** A field picture pair is woven into one frame, as are frame pictures with field DCT. The page names the stream interlaced and no deinterlacing is applied, as F-241 item 11 does for H.264.
4. **Colour.** The sequence display extension's `matrix_coefficients`, when present, selects the matrix by F-241 item 6's rule, and its absence selects PS3.3's. MPEG-2 has no full-range flag, so the range is studio.
5. **MONOCHROME2.** PS3.5 8.2.5 allows a single-component MPEG-2 file, and an H.262 4:2:0 stream always carries chroma. **Decided by the operator, question 2:** when Photometric Interpretation is MONOCHROME2, the Y plane is the frame, an 8-bit MONOCHROME2 frame through the monochrome LUT chain with its stored values unchanged, so studio-range black stays stored value 16 and the window decides how it is shown. The chroma planes are decoded, because prediction needs them, and not drawn, and the page says the file carried chroma that was not drawn. PS3.5 8.2.5's precedence sentence, repeated in 8.2.6, is not read as overriding this, because the stream does not signal a photometric interpretation.
6. **IDCT.** **Decided by the operator, question 1:** a separable IDCT in `f64` written directly from H.262 Annex A's definition, its result rounded once to an integer and saturated once. The saturation is H.262 (02/2000) Annex A's `saturate()`, clause 7.5 saying nothing of saturation in either edition. A fixed-point IDCT replaces it only if AC16 or AC17 miss their threshold, and only after it passes AC5's Annex A accuracy test, the same test the `f64` form is held to.
7. **Size limits.** A coded size above the level's limit or F-239's `MAX_PIXELS` is refused by name before any plane is allocated. Every table index and every motion vector is range-checked against the reference picture, and a vector pointing outside it is a named refusal, never a clamped read.
8. **Errors.** A corrupt slice refuses the frame by name and keeps the last good frame. No error concealment is applied, because concealment draws pixels the stream does not contain.
9. **Patents.** `docs/SOURCE-POLICY.md`'s patent section, written in F-241's approving change, records the operator's decision that MPEG-2 is decoded in Rust and what it relies on. **Decided by the operator, question 3:** proceed with the risk recorded. The approving change of this plan writes into that section the two Malaysian patents, MY 163465-A and MY 177139-A, their possible expiry in 2032 and 2035, that the operator decided to proceed knowing them, and that this is not legal advice.

## Source policy and patent assessment

Copyright. The decoder is written here from H.262 and ISO/IEC 13818-1, with no dependency added, so the copyright half of `docs/SOURCE-POLICY.md` is met by a `cargo tree` listing showing no new crate, AC12. No decoder's source is opened. libmpeg2 is GPL-2.0 and ffmpeg's MPEG-2 decoder is LGPL-2.1-or-later, and the policy's reason for blocking dwv, that translating source into Rust is a translation, applies to both. **Decided by the operator, question 4:** both are rows in "Extensions to the table" with Read **NO** and Depend no, written in the approving change. ffmpeg is allowed only as a host tool that is run, for the synthetic clips and AC9's comparison.

**Enforcement, checked for the approving change.** `scripts/source_provenance_check.py` enforces dwv, Horos and Grok three ways: a dependency name in a manifest, matched by prefix after one `lib`, by `blocked_in_name`, a URL in `BLOCKED_URLS`, and any mention outside `POLICY_FILES` with no negation within 200 characters. The new rows are only prose until the checker reads them, which is the gap the checker exists to close, so enforcement is in this story's scope, Approach step 10. libmpeg2 gets all three. ffmpeg cannot take the mention rule, because ffmpeg is named as a host tool in four tracked plans today and that use is allowed, so ffmpeg's decoder source gets the dependency and URL rules only: a manifest naming `ffmpeg` or `avcodec` after one `lib` prefix, which catches `ffmpeg-next`, `ffmpeg-sys-next` and `libavcodec`, and a URL to its source repository or its generated source listings. `scripts/guards/catalogue.py`'s `_blocked_project` reads the first `**NO**` Read row of the policy, which stays dwv, so the existing probes are unchanged. Measured at 4fede25: no tracked file outside this plan names libmpeg2, and no tracked file links ffmpeg's source.

Patents, as read by the lead on 2026-11-07. The operator decided to proceed knowing them, question 3, and the third-party rows stay marked unverified:

| What is relied on | Source | Status |
|-------------------|--------|--------|
| The last United States patent in the MPEG-2 pool, US 7,334,248, expired on 13 February 2018 | The pool administrator's MPEG-2 page at via-la.com, and press reports of February 2018 | Read, not verified against the patent record |
| The pool's list dated 1 January 2026 says patents remain active only in Malaysia | The same page, which links "Final-January-1-2026-MPEG-2-Attachment-1.pdf" | The attachment was not opened. The page was read through a summary |
| The Malaysian patents are MY 163465-A and MY 177139-A, "Synchronization arrangement for a compressed video signal", possible expiry 15 September 2032 and 8 September 2035 | A third-party tracker of the pool list, bryanquigley.com | Not verified against the list or the Malaysian register. The title suggests a systems-layer claim and the lead draws no conclusion from it |
| A pool's list covers only the patents its members contributed | General knowledge | Not checked for MPEG-2 |

So the premise that MPEG-2's patents have expired holds for the United States by the pool's own statement and does not hold for Malaysia by the same list. The operator decided on 2026-11-07 to proceed knowing that, and the decision is recorded in `docs/SOURCE-POLICY.md`. The operator may take counsel, and nothing here is legal advice.

## Problem and reproducer

After F-241, a DICOM file with transfer syntax `1.2.840.10008.1.2.4.100` and Photometric Interpretation `YBR_PARTIAL_420` is demuxed and then refused by name with a sentence naming this story, F-241 AC5, on both targets. No browser's WebCodecs registry has an MPEG-2 entry, so F-241's route cannot reach it. An MPEG-PS file is refused before demux. A new decoder is absent, so this is a story.

## What cornerstone3D 5.8.2 does

Read for F-241's plan from the shipped ESM under `tools/oracle/node_modules/@cornerstonejs/`. cornerstone3D has no MPEG-2 decoder and plays video only through a server's `/rendered` resource in an HTML `<video>` element, which no browser plays as MPEG-2. Inference, as F-241 states it: an MPEG-2 file plays only through a server that transcodes it, and a local MPEG-2 file never plays.

## Scope, API and compatibility

In scope:

- `ocelli-codec/src/video/mpeg2/`: `headers.rs`, `vlc.rs` with Annex B's tables as `const` arrays, `quant.rs`, `idct.rs`, `motion.rs`, `picture.rs` and `session.rs`. `Mpeg2Session::open(&SampleTable, &[u8]) -> Result<Mpeg2Session, VideoError>` and `decode_to(&mut self, sample: usize, out: &mut PlaneBuffer) -> Result<(), VideoError>`, behind F-241's `VideoStream`, with reference pictures pre-sized from the sequence header and reused.
- `ocelli-codec/src/video/ps.rs` and `pes.rs`: the program stream and a bare PES, into F-241's `SampleTable`.
- `Registry::capability` reports the four MPEG-2 syntaxes available through `Capability::Stream`, replacing F-241's refusal.
- Both targets: the F-241 MPEG-2 refusal sentence is replaced by playback, through F-241's video source and the folder viewer's held frame, with no new shell API.
- Refusals by name: a profile other than Main or a level above High, 4:2:2 or 4:4:4 chroma, scalable extensions, a coded size above the level or `MAX_PIXELS`, a motion vector outside its reference and a corrupt slice. A MONOCHROME2 file is drawn by item 5, not refused.
- `scripts/source_provenance_check.py`, Approach step 10: `libmpeg2` in `BLOCKED` with its reason, a URL pattern for its hosting, and a dependency-and-URL-only set for ffmpeg's decoder source, `ffmpeg` and `avcodec` by `blocked_in_name`'s rule and URL patterns for its source repository and generated listings, with no mention rule. Cases in `scripts/tests/test_source_provenance_check.py`, and one guard probe per new refusal in `scripts/guards/catalogue.py`, so `python3 scripts/guard_census.py`'s unwatched bucket stays empty.
- `scripts/corpus_synth.py`: the synthetic clips, made by running ffmpeg as a host tool, never reading it, question 6.
- `docs/SOURCE-POLICY.md`: the licence assessment of the ISO/IEC 13818-4 conformance bitstreams against "The rule for anything not yet listed", recorded as a row with its date and a short subsection, question 6.

Non-goals: error concealment, deinterlacing, 4:2:2 Profile, scalable profiles, MPEG-1 streams, audio, encoding, and a GPU decode.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Folder viewer local process | `Mpeg2Session` through `VideoStream` | Native, one session per open stream | Held converted frame, as F-241 |
| `@ocelli/core` worker | The same session in the video wasm module | One per stream per worker, D5 | Frames through F-231's session cache |
| F-241's conversion | `ColorTransform` with `YbrPartial420` | Unchanged | Display bytes |
| Registry callers | `Registry::capability` | The four MPEG-2 syntaxes become available as streams | `Capability::Stream`, and `decode_frame` still refuses |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Opened | `decode_to(n)` | Decode from the random access point at or before `n`, sample `n` in `out` | Out of range refused, `out` untouched |
| Decoded up to `m` | `decode_to(n)`, `m < n` in the same GOP | Decoding continues from `m` | As above |
| Any | A corrupt slice | The frame refused by name | The last good frame kept, the session reset to the next random access point |

Invariant: the frame returned for sample `n` is the same whatever order the samples were requested in, AC7.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Reference pictures | `Mpeg2Session::open`, sized from the sequence header | The session | None, internal | A new sequence header with a different size refuses by name |
| Output planes | The caller, F-241's `PlaneBuffer` | Generation, as F-241 | `decode_to` returns `Ok` | On error `out` is not written, and a repeated `decode_to(n)` returns the same bytes |

## Numbered acceptance inventory

Synthetic clips are written by `scripts/corpus_synth.py` with ffmpeg's MPEG-2 encoder, a host tool, with F-241's embedded frame code, never a real patient video.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Inverse quantisation, H.262 7.4. Hand-computed blocks for an intra DC at each `intra_dc_precision`, a non-intra coefficient under the default matrix and a loaded matrix, linear and non-linear `quantiser_scale`, saturation at both bounds, and mismatch control on an even sum. The implementer computes each value from the transcribed formula and records the working | `crates/ocelli-codec/tests/mpeg2_quant.rs`, H.262 7.4 | The intra rule applied to a non-intra block, a missing sign term, mismatch control on the wrong coefficient | implementation |
| AC2 | VLC and scan. A hand-assembled bitstream for one macroblock decodes to the coefficients its codes say, under both scans and both intra VLC tables, B.14 and B.15 | `tests/mpeg2_vlc.rs`, Annex B | Table B.15 read for B.14, the alternate scan ignored | implementation |
| AC3 | Half-sample prediction, H.262 7.6. A 4 by 4 block over a 5 by 5 reference with distinct values, a vector of half a sample in x, in y and in both, gives the hand-computed averages with H.262's rounding | `tests/mpeg2_motion.rs` | Truncating division, or rounding the two-tap and four-tap cases alike | implementation |
| AC4 | Field and dual-prime prediction. Hand-computed predictions for field prediction in a frame picture, 16 by 8 prediction in a field picture and dual prime, from H.262 7.6's transcribed rules | same | The wrong parity field, or the dual-prime differential vector unscaled | implementation |
| AC4a | Dual prime through picture assembly, H.262 7.6.3.6 and 7.6.3.7, in 4:2:0, in P-pictures only as 7.6.1 allows. In a frame picture both fields predict their same parity with chroma(vector'[0][0]) from the reference field of the predicted field's parity, and their opposite parity from the other field of the same reference frame, the top field with chroma(vector'[2]) and the bottom field with chroma(vector'[3]), each vector derived by 7.6.3.6 before 7.6.3.7 scales it. In a field picture the same parity prediction uses chroma(vector'[0][0]) and the opposite parity prediction uses chroma(vector'[2]), each read from the most recently decoded reference field of that parity, 7.6.2.1, which for the second field of a coded frame is that frame's own first field when it has the opposite parity. The implementer hand-computes one `decode_picture` fixture per field of a frame picture and one per field of a field-picture P frame, the second field's first field a P field as 7.6.3.5 requires, each citing 7.6.3.6 and 7.6.3.7 with the working shown | `tests/mpeg2_picture.rs`, the frame-picture fixtures with P frame-picture assembly and the field-picture fixtures with P field-picture assembly, under Approach steps 5 and 6 | Chroma scaled before the derivation, the bottom field given vector'[2], the same parity and opposite parity planes swapped, or a second field picture's opposite parity read from the previous frame instead of its own first field | implementation |
| AC5 | IDCT accuracy, H.262 Annex A, question 1. The `f64` IDCT passes the accuracy test Annex A specifies, over the input ranges and block count it specifies, each statistic recorded beside its limit. A fixed-point IDCT, if AC16 or AC17 force one, passes the same test before it replaces the `f64` form, and both results are recorded | `tests/mpeg2_idct.rs` | A fast IDCT adopted without the test, or one whose error exceeds the limit at the range edges | implementation |
| AC6 | Demux. The same synthetic clip in MPEG-PS, a bare PES, an elementary stream, MPEG-TS and MP4 gives the same sample table | `tests/video_demux.rs` | A pack header read as a PES, a PTS wrap | implementation |
| AC7 | Frame identity, natively. For each synthetic clip, frame `n` requested in a shuffled order carries the embedded code `n`, all `N` of `N`, for progressive, interlaced field-picture and interlaced frame-picture clips. A MONOCHROME2 file of the progressive clip gives each frame's Y plane as its stored values, byte for byte against the YBR_PARTIAL_420 file's Y plane, through the monochrome chain, and the page shows the chroma-not-drawn sentence, question 2 | `examples/folder-viewer/tests/video.rs` | Decode order shown as display order, a field pair shown as two frames, a MONOCHROME2 file range-expanded or drawn in colour | implementation |
| AC8 | Frame identity through `@ocelli/core` on Chrome stable on the F-216 host | `packages/core` browser test | The native session correct and the wasm build not | integrated, Chrome |
| AC9 | Measured divergence from ffmpeg. Every plane of every frame of each clip against ffmpeg's decoded planes, largest and mean absolute difference per plane and per frame recorded with ffmpeg's version and command, and the frame code read back exactly from every frame. Recorded under D14, never claimed equal, because Annex A does not define one IDCT | Recorded in `docs/lld/codecs.md` | A stride or plane-order defect, which shows as a large difference where an IDCT difference is small | implementation, reviewer |
| AC10 | Refusals by name, each keeping the last frame: 4:2:2, a scalable extension, a level above High, a coded size above `MAX_PIXELS`, a vector outside its reference and a corrupt slice | `tests/mpeg2_refuse.rs`, `examples/folder-viewer/tests/video.rs` | A clamped read, a grey frame, a panic | implementation |
| AC11 | Mutation. Removing mismatch control, rounding half-sample averages down and swapping field parity turn AC1, AC3 and AC4 red | Recorded in the review | Tests that pass on wrong code | implementation, reviewer |
| AC12 | No dependency. `cargo tree` for `ocelli-codec`, `ocelli-wasm` on `wasm32-unknown-unknown` and `ocelli-native` names no crate absent at base | Recorded in `docs/lld/build-targets.md` | A decoder crate added under another name | implementation |
| AC13 | Size. The module carrying video, by F-241's AC21, measured on base and tip with a listing by symbol. The delta is held to that module's recorded budget and its tolerance, and the render and decode modules are unchanged. A delta beyond the tolerance stops the story for an operator decision | Recorded in `docs/lld/build-targets.md` | A budget raised to make room | implementation |
| AC14 | The reviewer checks every transcription against PS3.5, H.262 and H.222.0, names the editions read, and confirms the clause numbers this draft gives from recollection | Review note | Fixtures and code that share one wrong transcription | reviewer |
| AC15 | Patents, question 3. `docs/SOURCE-POLICY.md`'s patent section names MY 163465-A and MY 177139-A with their possible expiry, states the operator decided to proceed knowing them, and states this is not legal advice. The tracker's rows stay marked unverified until someone checks the pool's attachment | Review note | A belief recorded as a fact | reviewer |
| AC16 | Speed, natively, question 5. A new `tools/bench` subject `codec.mpeg2_decode`, release build on the F-216 host, over a 720 by 576 clip at 25 per second and a 1920 by 1080 clip at 30 per second of 300 frames each. Recorded: decoded frames per second over the clip, the GOP length, median and 95th percentile of 50 random `decode_to` calls, and peak resident memory. Acceptance: real time at both sizes, decoded frames per second over the whole clip at or above the stream's rate | Recorded in `docs/lld/benchmarks.md` | A decoder measured against nothing, or a real-time claim from one fast GOP | external, sprint verification |
| AC17 | Speed in the browser, question 5. The same clips through `@ocelli/core` on Chrome stable on the F-216 host, sustained frames per second and late frames as F-241's `viewer.video_playback` counts them. Acceptance: real time at 720 by 576, sustained frames per second at or above the stream's rate. 1920 by 1080 is measured and recorded with no threshold | same | A native-only claim | external, sprint verification |
| AC18 | Better than cornerstone3D. F-223's video mode, F-241's AC25, on the same MPEG-2 clips: cornerstone's bare page given a local file records its failure, and Ocelli's frame identity and frames per second are recorded beside it | same | A claim of better with no cornerstone observation | external, sprint verification |
| AC19 | Provenance enforcement, question 4. `scripts/source_provenance_check.py` refuses a `Cargo.toml` or `package.json` naming `libmpeg2`, `ffmpeg-next`, `ffmpeg-sys-next` or `libavcodec`, a tracked URL to libmpeg2's hosting or ffmpeg's source repository, and a mention of libmpeg2 with no negation, and stays clean on a plan naming ffmpeg as a host tool and on the tracked tree. Each refusal has a guard probe | `scripts/tests/test_source_provenance_check.py`, `scripts/guards/catalogue.py` | Rows in the policy that nothing reads, or an ffmpeg mention rule that refuses legitimate host-tool prose | implementation |
| AC20 | Conformance bitstreams, question 6. The ISO/IEC 13818-4 streams are assessed against the policy's three questions and the answer recorded in `docs/SOURCE-POLICY.md` with its date. They enter `corpus/manifest.tsv` only if all three answers permit it, and otherwise the record says why not, as the pydicom files' record does. This story's evidence uses the synthetic clips either way | Recorded in `docs/SOURCE-POLICY.md` | Conformance streams used on a belief about their terms | implementation, reviewer |

## Approach

1. Transcribe H.262 clauses 6 to 8, Annex A and Annex B, and the H.222.0 program stream and PES fields, into `docs/lld/codecs.md` before code.
2. `ps.rs` and `pes.rs`.
3. Headers and slices, then the macroblock layer and VLCs.
4. Inverse quantisation and the `f64` IDCT, item 6.
5. Prediction, frame first, then field, 16 by 8 and dual prime. Field pictures must tighten the vertical f_codes f_code[s][1] to 1 to 4, Table 8-8's field picture rows at the Main, High-1440 and High levels and 1 to 3 at Low, where frame pictures accept 1 to 5, or 1 to 4 at Low, and the horizontal f_codes f_code[s][0] are bounded at 7, 8, 9 and 9 from Low through High, each bound refused by name one above it. Above the two 9 bounds, a value in 10 to 14 is refused as a reserved f_code when the f_code is read, 6.3.10.
6. The session, display reordering and the random access rule. After any refused picture the session must reset the quantiser matrices at the next sequence header, and decode no picture before it, because a refused picture's quant matrix extension may never have been read.
7. Registry capability, both targets' refusal replaced by playback.
8. Synthetic clips through `scripts/corpus_synth.py`, AC9's comparison, size and speed.
9. MONOCHROME2 by item 5.
10. The provenance checker's new rules, tests and guard probes, AC19, and the conformance-stream assessment, AC20.

Rejected: binding a C decoder, which needs `unsafe` outside the two permitted files and a dependency. A WebCodecs route, which has no MPEG-2 entry. Error concealment, item 8.

## Dependencies, write ownership and resources

Depends on F-241 for `VideoStream`, `SampleTable`, `PlaneBuffer`, the conversion, the refusal this story replaces, the video wasm module decision and the frame-identity clips. Writes `crates/ocelli-codec/src/video/mpeg2/`, `ps.rs`, `pes.rs`, `registry.rs` and their tests, the folder viewer's video sentences, `scripts/corpus_synth.py`, `corpus/manifest.tsv`, `tools/bench/`, `scripts/source_provenance_check.py`, its tests, `scripts/guards/catalogue.py`, `ci/guard-probe-budget.json` if the probe count needs it, and `docs/SOURCE-POLICY.md`. The guard catalogue is a shared file, so item 10 integrates on its own commit. Chrome on the F-216 host is exclusive for AC8, AC17 and AC18.

The estimate, 8w, is the lead's: transcription and headers 1w, the macroblock layer and VLC tables 1.5w, inverse quantisation and IDCT 0.5w, prediction 1.5w, the program stream and PES 0.5w, the session and both targets 1w, clips and measurements 1w, the provenance checker with its probes 0.5w, and the MONOCHROME2 path with the conformance-stream assessment 0.5w.

## Verification and evidence reuse

`bin/ocelli.sh check ocelli-codec` and `check ocelli-folder-viewer` while iterating, then the feature profile once at the integration tree. AC13 runs F-241's wasm measurement on base and tip. AC16 to AC18 run on the F-216 host with the release build. MPEG-2 is proven natively first, F-241's question 8, and AC8 and AC17 add the browser. No oracle row is claimed, because the reference decodes no MPEG-2.

## Boundary and tier

- wasm-bindgen: not touched. The decoder is plain Rust in `ocelli-codec`.
- Pixels across the boundary: no. Encoded bytes go down, and decode happens in the core on both targets.
- Render-loop allocation: none. Reference and output planes are pre-sized from the sequence header.
- unsafe: none
- Tier A (WebGPU): full. Decode and conversion are CPU code, and the converted frame is drawn as any colour frame.
- Tier B (WebGL2): full, for the same reason.
- Tier C (CPU): full, the same code on every tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Inverse quantisation, H.262 7.4 | `tests/mpeg2_quant.rs`, AC1 |
| fixture | Half-sample, field and dual-prime prediction, H.262 7.6 | `tests/mpeg2_motion.rs`, AC3, AC4 |
| fixture | VLC decode and scan, Annex B and 7.3 | `tests/mpeg2_vlc.rs`, AC2 |
| fixture | IDCT accuracy, Annex A | `tests/mpeg2_idct.rs`, AC5 |
| unit | Program stream and PES demux, ISO/IEC 13818-1 | `tests/video_demux.rs`, AC6 |
| integration | Frame identity and refusals natively | `examples/folder-viewer/tests/video.rs`, AC7, AC10 |
| browser | Frame identity in `@ocelli/core` | `packages/core` browser test, AC8 |
| conformance | Measured divergence from ffmpeg | AC9 |

## cornerstone3D 5.8.2 is the floor

| Behaviour | cornerstone3D 5.8.2 | Ocelli after F-242 | Axis and measurement |
|-----------|---------------------|--------------------|----------------------|
| A local MPEG-2 file | Never plays | Plays on both targets | Better, AC7, AC8, AC18 |
| MPEG-2 from a DICOMweb server | Plays only if the server transcodes to a `<video>` format through `/rendered` | Plays the bulk stream | Better where the server does not transcode, AC8 |
| Which frame is frame N | `1 + round(currentTime * fps)` | Sample N of the stream's table | Better, AC7, AC18 |
| Interlaced MPEG-2 | The transcoder's and the browser's choice, unstated | Woven, named interlaced, not deinterlaced | Visible rather than unstated |
| Window, invert, readout, statistics | As F-241's table | As F-241's table | As F-241 |
| Speed | The browser's hardware decoder on a transcoded stream | CPU decode in Rust | Real time natively at both sizes and in Chrome at 720 by 576, AC16 to AC18 |

## Parity surface covered

Appendix B's VIDEO viewport type for MPEG-2 content, beyond cornerstone's reach for local files. No scored oracle row.

## Deviations

None. The two read-blocked rows and the patent record are policy changes in `docs/SOURCE-POLICY.md`, not deviations. The decoder sits behind F-241's interface, adds no dependency and needs no `unsafe`. D-32 does not apply, because no WebCodecs object is involved.

## LLD impact

- `docs/lld/codecs.md`: the MPEG-2 session, the transcribed clauses, AC5's statistics and AC9's divergence.
- `docs/lld/build-targets.md`: AC12 and AC13.
- `docs/lld/benchmarks.md`: AC16 to AC18.
- `docs/lld/corpus.md`: the synthetic MPEG-2 rows and AC20's outcome.
- `docs/lld/guards.md`, if it exists at implementation, else the guard catalogue's own notes: the new provenance refusals.

## User-facing documentation impact

- `README.md`: MPEG-2 video plays locally, decoded in Rust, and the video refusal list loses MPEG-2.
- `examples/folder-viewer/src/use.html`: the MPEG-2 route and the functions it calls.
- `examples/folder-viewer/src/more.html`: the video card F-241 adds, if it exists at implementation, else no change.

## Decided by the operator on 2026-11-07

Each answer is the operator's unless it says lead. The original options and recommendations are kept in the history of this file at 4fede25.

1. **IDCT.** `f64` straight from H.262 Annex A, rounded once. A fixed-point version only if the speed rows miss, and only after it passes Annex A's accuracy test. Applied in item 6, AC5 and Approach step 4.
2. **MONOCHROME2 MPEG-2.** The Y plane through the monochrome chain, and the page says chroma was present and not drawn. Applied in item 5, Scope and AC7.
3. **Patents.** Proceed, recording the risk. `docs/SOURCE-POLICY.md`'s patent section names MY 163465-A and MY 177139-A with their possible expiry, says the operator decided to proceed knowing them, and says this is not legal advice. Written in the approving change. Applied in item 9, the assessment and AC15.
4. **Copyleft decoder source.** Rows in `docs/SOURCE-POLICY.md` marking libmpeg2, GPL-2.0, and ffmpeg's MPEG-2 decoder source, LGPL-2.1-or-later, as not to be read or depended on, ffmpeg allowed only as a host tool that is run. Written in the approving change. Lead, applied: the checker should enforce them, and does so in this story, libmpeg2 by all three rules and ffmpeg's source by the dependency and URL rules only. Applied in the assessment, Scope, AC19 and Approach step 10.
5. **Speed.** Real time natively at 720 by 576 and 1920 by 1080, real time in Chrome at 720 by 576, 1080p in Chrome measured and recorded. Applied in AC16, AC17 and the floor table.
6. **Conformance streams.** Synthetic clips now, made with ffmpeg as a host tool and wrapped by `scripts/corpus_synth.py`, plus a recorded licence assessment of the ISO/IEC 13818-4 conformance streams. Applied in Scope, AC20 and Approach steps 8 and 10.

## Lead amendment on the field picture API, slice 5, 2026-11-21

A field picture decodes one field of a coded frame, and 7.6.2.1 lets the second field predict from the first, so the picture layer has to carry the first field into the second field's decode. The smallest change that keeps the session able to drive it:

- `decode_picture` keeps its signature and decodes frame pictures alone. A field picture handed to it is refused by name, naming the field entry point.
- `decode_field_picture(picture, sequence, matrices, first: Option<&FirstField>, forward, backward) -> Result<FieldOutcome, VideoError>` decodes a field picture. With no first field it returns `FieldOutcome::First(FirstField)`, which holds the frame with the field's lines written, its parity and its picture_coding_type. With the first field it copies that frame, writes the other parity's lines and returns `FieldOutcome::Complete(Frame)`. A frame picture handed to it is refused by name.
- `picture_structure(picture)` reads Table 6-14's picture_structure from the header and coding extension, so the session chooses the entry point before decoding.

The first field is borrowed and copied rather than consumed or written in place, so a refused second field leaves the session's first field, references and matrices as they were, the same refusal contract every picture keeps. The copy costs one frame of samples per field-coded frame. The session holds one `FirstField` between the two field pictures of a frame and uses the completed frame exactly as a decoded frame picture, as a reference and for output, so a field pair is one frame, AC7.

The reference fields follow 7.6.2.1 from the same `forward` and `backward` the session already holds. A P first field reads both fields of `forward`. A P second field reads the other parity from its own first field and its own parity from `forward`, and after an I first field it reads the first field alone, with 7.6.3.5's four restrictions refused by name. A B field reads `forward` and `backward` and never its own first field. 6.1.1.4.1 and 6.3.10's pairing rules, opposite parity and the coding types an I, P or B first field admits, are refused by name.

## Lead amendment on the session, slice 6, 2026-11-21

The session refuses a Simple profile stream, because this plan admits the Main profile alone, and accepts the Low and High 1440 levels beside Main and High, each held to its own Table 8-11 bound for the Main profile, 352 by 288, 1440 by 1088, 720 by 576 and 1920 by 1088. 7.6.1's rule that dual prime is used only in P pictures with no B pictures between the predicted and reference fields or frames is a deliberate non-check: whether a P picture uses dual prime is a fact of its macroblocks that the picture layer does not report, and 7.6.3.6 with Table 7-11 defines the decoder's arithmetic whatever the stream does, so a stream that breaks the rule decodes by the clause and not by a guess of the encoder's intent. Reference and output frames are not yet pre-sized from the sequence header and reused, because the picture layer allocates a frame per picture, and that is deferred to AC16's speed run, which decides whether the allocation matters. The session writes the picture layer's `Frame`, three 8-bit planes at the macroblock-aligned coded size, and the crop to the visible size and the mapping to the viewer's planes belong to Approach step 7.

## Open questions

None. Questions 1 to 6 are answered above. AC14's reviewer check of the cited standards and of the clause numbers this plan gives from recollection, and AC15's unverified tracker rows, are evidence rows with an owner and a stage, not open decisions.

## Lead amendment on Approach step 7, 2026-11-21

The step 7 design note is `.claude/plans/F-242-step7-design-note.md`. The
lead ruled on its eight questions and its three findings.

- **The registry already reports MPEG-2 as a stream capability**, so step 7
  changes no registry row. It replaces the two targets' refusals.
- **The session's frame is padded to whole macroblocks**, so one shared
  crop to the visible size, in `ocelli-codec`, feeds both targets.
- **The folder viewer decodes MPEG-2 in its local process (Q1),** as item 1
  says. The process decodes on the want request and the page skips the
  worker for that source.
- **The colour default stands (Q2).** H.262 6.3.6 says that with no sequence
  display extension, or with colour_description 0, the matrix coefficients
  are implicitly defined by the application, so PS3.3's selection is the
  application's definition and no BT.709 default exists. The LLD records the
  clause.
- **The MPEG-2 refusal keeps its error code 3 (Q3),** now meaning the MPEG-2
  decoder refused, with no new code.
- **A native decode refusal is named by its structure name alone (Q4),** so
  no number read from the stream is echoed.
- **MONOCHROME2 in `@ocelli/core` draws through the monochrome route (Q5),**
  and a query the engine cannot answer for one channel is refused by name.
- **The size is measured before wasm glue is written (Q6).** A measured
  delta beyond the video module's tolerance goes to the operator, as AC13
  says.
- **AC7 closes at step 8 (Q7),** on the identity clips. Step 7 asserts that
  container and request order do not change the frames.
- **A second request for one source waits on the source's lock (Q8)** rather
  than failing.
- The folder page's container list gains the program stream and the bare
  PES, which F-242 adds and the list did not accept.
- Each target drops its own copy of the stream once the session holds one,
  so the stream is held once.

## Lead amendment after the step 7 native review pass 1, 2026-11-21

Review pass 1 of slices 7a to 7c found two defects, five smells and three
nits. The lead ruled on each.

- **MPEG-2's colour comes from the stream alone (D1).** The range is always
  studio and the matrix comes only from the stream's own sequence display
  extension, so a container colour box is never a colour source for MPEG-2.
  A container box that contradicts the stream, by a full-range flag or by a
  matrix other than the stream's own or BT.601 where the stream has none, is
  refused by name at prepare, because the file is mis-authored and the
  viewer cannot know which declaration is true.
- The More page agrees with itself that MPEG-2 plays locally (D2).
- A source the local process decodes refuses an uploaded frame (S1).
- The matrix and the chroma order are pinned by hand-computed values from
  H.262 Table 6-9 in the folder viewer's own tests (S2), and the MONOCHROME2
  readout is compared with the colour file's Y plane (S3).
- A colour file with an odd visible size is refused by name at prepare, as
  F-241's conversion refuses it, and a MONOCHROME2 file of odd size plays,
  because it draws Y alone (S4).
- The session's memory bound covers every per-sample table and is pinned by
  a test (S5).
- The step's tests live in `serve.rs` and `video_source.rs` rather than the
  plan's `tests/video.rs` (N1). A decode panic refuses that source by name
  from then on rather than poisoning it in silence (N2). The momentary
  third copy of the stream at prepare is accepted (N3).

## Operator decision on AC13, 2026-11-22

Step 7d measured the video module with the decoder reachable at 3,155,038
bytes against a base of 3,080,762 and a ceiling of 3,090,962, a delta of
74,276 bytes and 27,950 gzipped, 64,076 bytes over. The operator chose a
fourth lazily loaded module now. The MPEG-2 decoder ships in its own wasm
module, loaded only when an MPEG-2 file opens, with its own size record and
budget. The video module does not grow, and the render and decode modules
stay unchanged.

## Lead amendment on the lazy MPEG-2 module, 2026-11-22

The design note is `.claude/plans/F-242-lazy-module-design-note.md`. The
module is the video module's build plus the decoder, behind a new Cargo
feature, so the frame is decoded, converted and drawn inside one instance
and D3 holds. The plain video build keeps the decoder unreachable and its
bytes unchanged. The lead accepted the note's five recommendations.

- `pkg-mpeg2` follows `pkg-video`'s shipping status and does not ship in
  `@ocelli/wasm` in this story (Q1).
- The shell's list of MPEG-2 transfer syntaxes is one named constant, held
  equal to the Rust registry's by a test (Q2).
- An instance or DICOMweb source that the video module finds to be MPEG-2 is
  refused by name with code 3, and the caller opens it with the MPEG-2
  module. There is no automatic retry (Q3).
- The folder destination keeps its refusal in both builds, so each target
  keeps one decode path (Q4).
- Each slice that touches the video build proves `pkg-video` byte-identical
  to its base, and the size checks run on every module (Q5).

## Lead amendment on proving pkg-video unchanged, 2026-11-22

Slice A's plain video build measured 3,080,762 bytes, the base's size, and
differed from the base module in eight bytes. All eight are the line fields
of five panic `Location` records for `crates/ocelli-wasm/src/video.rs`
(lines 1223, 1226, 2049, 2089 and 2345 at base), each shifted by exactly 83,
the number of lines the `cfg(feature = "mpeg2-worker")` additions insert
above them. The base rebuilt at another worktree path is byte-identical to
itself, so the build is path-independent, and the compiled code is
identical. "Byte-identical" for `pkg-video` therefore means identical apart
from the line fields of the panic locations of files the slice edits, each
decoded and listed with its shift. A slice that changes any other byte, or
the size, has changed the plain build.

## Lead amendment after the lazy module slices A and B review pass 1, 2026-11-22

- **The plain video module's MPEG-2 refusal names its remedy (D3).** Its
  sentence says the stream is opened with the MPEG-2 module and names no
  story. This is a deliberate change to the plain build, so the
  byte-identity proof for this slice lists the changed string bytes beside
  the panic location shifts. The new sentence is no longer than the old
  one, so the module does not grow.
- **The shell's MPEG-2 list is held equal to the Rust registry's by a test
  that reads both (D2),** so a change on either side goes red.
- Every refusal slice A adds is claimed by a probe, and the census budget is
  recorded by hand for the counts this slice changes (D1).

## Lead amendment after the lazy module slices A to C review, 2026-11-22

- The lazy module's worktree now holds the closed step 7 native tree, so it
  carries the reviewed `mpeg2::colour` rule, and the wasm target calls that
  one copy with its two arguments (D1).
- The colour rule is tested at open in the MPEG-2 module, through a fixture
  whose container box contradicts the stream (D2).
- A caller opens an MPEG-2 stream with `mpeg2ModuleUrl`, and the shell
  refuses an MPEG-2 stream that names only `moduleUrl`, so the design note's
  allowance for passing the MPEG-2 build as `moduleUrl` is withdrawn (S4).
- The glue's frame identity, each shown index carrying its own picture in
  presentation order, is asserted in the browser suite at integration,
  because the glue compiles only for wasm32 (S1, S2).
- The `mpeg2-worker` host tests run in a gate arm (S5).

## Carried to S49, 2026-11-23

The operator closed S48 with the ready set and carried F-242. The decoder,
both native and browser playback, the lazy MPEG-2 module and MONOCHROME2 in
the codec and wasm session are integrated and reviewed slice by slice. The S48 whole-sprint review found
the story incomplete. These remain.

- **AC9, measured divergence, done in S49 slice B.** The corpus audit's independent decode compares ffmpeg
  with ffmpeg's own gold and never calls Ocelli's decoder. The
  `mpeg2_divergence` example in `ocelli-codec` now decodes the six MPEG-2 corpus clips through `Mpeg2Session`,
  keeps ffmpeg's raw planes, and records per plane and per frame the largest
  and mean absolute difference, the frame code read back from every frame,
  and the ffmpeg version and command in `docs/lld/codecs.md` under D14.
- **AC7, native frame codes, done in S49 slice B.** `crates/ocelli-codec/tests/mpeg2_corpus_identity.rs` reads frame `n`'s embedded
  code from all five colour clips in a fixed-seed shuffled order, all 60 of
  60, with the interlaced field bands checked and each clip's Part 10
  wrapper held to the gold's recorded `part10_sha256`. The test is
  `#[ignore]`d with the corpus reason and run by `bin/ocelli.sh gate
  corpus`. AC7's MONOCHROME2 clause is not pinned by that suite, because a
  second native decode of the mono clip's stream, which is the progressive
  clip's own stream under the MONOCHROME2 wrapper, proves nothing about
  the monochrome chain. The clause is pinned through the real page by
  `examples/folder-viewer/tests/browser/video.mjs`'s mono row
  (`monochrome2Case`, slice A) and natively, on a still MONOCHROME2 frame, by
  `examples/folder-viewer/tests/preview.rs`'s
  `colour_server_channels_and_held_window_survive_a_refusal`, which holds
  the preview server's one-channel reply to a MONOCHROME2 frame.
- **AC5, IEEE 1180 statistics, done in S49 slice C, met against H.262 (02/2000)
  Annex A, ISO/IEC 23002-1 conformance open.** The statistics are those of
  H.262 (02/2000) Annex A, the IEEE 1180 accuracy test, and AC5 is met
  against that edition. The in-force 02/2012 edition keeps the IDCT
  definition and replaces Annex A's requirements by a reference to
  ISO/IEC 23002-1 and its Annexes A and B, which is a payment-only standard
  nobody on the project has read, so conformance to ISO/IEC 23002-1 is open
  evidence for that reason, never a pass. `tests/mpeg2_idct.rs` now runs
  the 02/2000 standard's six conditions over IEEE 1180's own deterministic
  generator and records every measured statistic, all zero for the `f64`
  IDCT, beside its limit in `docs/lld/codecs.md`.
- **AC14, done in S49 for the editions named here.** The reviewer's note,
  `.claude/reviews/F-242-AC14-review.md`, checked every transcription
  against H.262 02/2012 (Amd.4 consolidated text), H.262 02/2000 for the
  diff, H.222.0 v9 08/2023 (superseded) and DICOM PS3.5 2026e, and found no
  clause, table or figure the code and docs cite renumbered. The in-force
  H.262 Amd.1 (03/2013), the in-force H.222.0 04/2025, ISO/IEC 23002-1 and
  IEEE Std 1180-1990 were not read, all payment-only or otherwise
  unobtained, and the differences between the two H.262 editions are
  recorded in `docs/lld/codecs.md`'s editions table.
- **AC13, attributed by symbol, done in S49 slice C.** `pkg-video` measures 3,087,206 bytes against a recorded
  2,943,774 and a 3,090,962 ceiling. The largest attributed contributor to the growth is F-241's owned
  DICOMweb input path, and no record attributed the growth by symbol before this slice. The tip build
  is byte-identical to a build of the base 410a747f, so the growth predates
  the sprint, and the largest growing symbols of the recorded gap are
  attributed in `docs/lld/build-targets.md` from unstripped builds.
- **AC16 to AC18, deferred by the operator with every performance and
  memory acquisition.** The `codec.mpeg2_decode` bench subject and the
  300-frame clips AC16 needs do not exist yet.
- **F-241 is not done,** and F-242 depends on it.
- The last fix rounds of the lazy module and its MONOCHROME2 slice were
  verified by mutation and by the browser suite, not by a further clean
  review pass, so S49 opens with that review.
- **The folder viewer's MONOCHROME2 video refusal, found by
  `.claude/reviews/F-242-s49-lazy-mono-pass-1.md` D1, is fixed by this
  slice A:** the page now accepts exactly one channel for a monochrome
  video row and exactly three for a colour row, pinned by the
  `page-video.test.ts` regression and the MONOCHROME2 row in
  `examples/folder-viewer/tests/browser/video.mjs`, so plan item 5 and the
  page clause of AC7 hold for the folder viewer.

## S50 implementation design, benchmark carry

The S49 close records F-241 done and carries its browser Main 10 evidence
separately. F-242 resumes AC16 to AC18 only. Decision 5 and those rows set the
thresholds. AC9's independent frame-identity measurement and the completed
decoder remain the baseline. The S50 comparison may add a newer reference
when the sprint's D-11 review qualifies it. AC18 observes the pinned 5.8.2
local-file result directly.

### Inputs and production consumers

| Consumer / entry point | Concrete provider | Qualified input and observation |
|------------------------|-------------------|---------------------------------|
| `uv run scripts/corpus_synth.py --benchmark-mpeg2 sd\|hd --out DIR` | `scripts/video_synth.py` and `write_video_instance` in `scripts/corpus_synth.py` | Reuse the existing eight-block identity generator. Use a host-only encoder and independently check stream facts and raw decoded identities. Publish the clip, DICOM and digest and identity JSON in ignored benchmark output |
| `codec.mpeg2_decode` | New release example `mpeg2_decode_bench` in `ocelli-codec`, called by the standing bench runner | Exercise `video::demux`, `Mpeg2Session::open` and `decode_to`. Read the actual decoded luma identity using the existing divergence reader's method |
| AC17 Chrome stable | Published `@ocelli/core` `loadVideo`, `VideoSource.setFrame`, `play`, `pause` and `lateFrames`, with the built `pkg-mpeg2` module | Open the same stream bytes in the production worker. Read opaque canvas pixels using the existing browser identity probe. Count distinct physical frame changes in a ten-second interval |
| AC18 reference | Add a local-file observation path to `tools/bench/page/video-cornerstone.mjs`, using the same pinned `VideoViewport` | Select the same original encoded file through a browser file input. Observe its physical result or attributable media refusal |

Generate 300 progressive YUV 4:2:0 frames at 720 by 576 and 25 fps in
MPEG-2 Main Profile at Main Level, and 300 at 1920 by 1080 and 30 fps in Main
Profile at High Level. Use the supported MPEG-2 transport-stream route and
closed groups of 30 frames with reordered B pictures. Confirm the actual
group lengths and random-access indices with host ffprobe and the Ocelli
sample table. Record generator and tool identities, stream and DICOM digests
and all embedded frame indexes. Keep the H.264 workloads, commands and gold
schema compatible. An incorrect level, stream rate, group structure, missing
frame or wrong identity invalidates the fixture before timing starts.

### Measurement and controls

- Register `codec.mpeg2_decode` with owner F-242 in `tools/bench/subjects.json`.
  Record native SD frames per second as the scalar, with both sizes and all
  observations in detail. Measure with release `Instant` inside the Rust
  process from before the first `decode_to` to after the last. Session setup
  and fixture generation take place before timing. Qualify all identities on
  a fresh session in a separate pass. A failed call or incomplete count
  refuses the observation. For each clip time 50 seeded random `decode_to`
  calls on a separate fresh session, verify each output's physical identity
  and report all samples, median and nearest-rank p95. Report the sampler's
  peak RSS of the owned decoder process, interval and sample count, using
  the existing 20 ms process sampling method.
- Exercise Chrome stable serially with the packaged worker and release wasm.
  Qualify all 300 shuffled physical requests before timing, in an independent
  page session. Start timed play on identity zero with looping active. Count
  distinct physical changes including wrap in a fixed 10,000 ms wall-clock
  interval. Record raw presentation timestamps, expected and observed
  indexes, late-frame delta and any lost or out-of-order observation. The
  seed, repaint duplicates, a blank canvas and worker-only reported indexes
  contribute no change. Wrong physical sequence refuses the speed verdict.
- The existing F-223 reference page opens a served URL. Add a separate
  local-file input for AC18. After the new reference viewport is enabled,
  observe its underlying video element's `error` event before assigning the
  source. Pass the selected file's object URL to the viewport's existing
  `setVideoURL` method. The pinned method waits for `loadedmetadata`, so the
  probe must independently settle a media error and retain its code, ready
  state and zero-publication witness. A metadata success still requires an
  opaque canvas and an embedded frame identity. Record actual playback or
  refusal. An unattributed timeout remains incomplete. Detach the observer
  and revoke the object URL on every outcome. Use an existing H.264 fixture
  through the same file-input route as a positive control. Keep the
  existing served-URL workflow and its evidence unchanged.
- Permanent benchmark controls refuse missing final frames, inconsistent
  clip or build receipts, wrong identities with valid elapsed times, blank
  output claiming identity zero and duplicate repaints counted as frames.
  Report native and browser results independently. When a required floor
  misses, retain the observation and profile before changing the decoder.
  Any IDCT replacement must pass AC5 first. Browser HD has no floor.

The available host fingerprint matches the tracked F-216 Apple
M4 Max, 16 cores, 48 GiB, Darwin 27.0.0 class. Host ffmpeg, ffprobe and
Chrome are present. The default sandbox denies the uptime read that the
standing driver needs to record conditions. Run qualified acquisition with
normal host access and no concurrent browser or GPU job. Capture actual
conditions at both ends. Before acquisition, run the benchmark registry
gate, the new runner's permanent controls, `mpeg2_corpus_identity` and the
built library video browser tests. The acquisition entry point is
`bin/ocelli.sh bench codec.mpeg2_decode --out DIR` with an ignored output
directory. Record raw receipts, digests, host and build identities and AC
decisions in `docs/lld/benchmarks.md`. Native process and browser-owned
render measurements retain their own labels.

## S50 first-play dwell qualification

On 2026-12-07 the operator authorized qualifying the already displayed
starting-frame time for MPEG-2. The selected SD metric still counts
ordered physical changes in exactly 10,000 ms, starting at the existing
Play boundary. The floor is 25 fps. The fixture, starting frame,
browser measurement and rendering tolerances stay fixed.

The controlled run currently holds a seed before Play, then the
scheduler anchors that same frame at Play and waits its full first
interval. In the recorded trace, frame 250 first became eligible at the
cutoff and appeared afterward. This remains an unsuccessful run under
AC17. The next candidate can credit only the elapsed time supported by
its current mounted canvas. It may credit a partial interval and must
cap credit at the media PTS gap to the next frame at the selected rate.
A partial credit can still leave too little headroom. Qualify through
a new physical run of the existing protocol.

### Scope and ownership

Limit this behavior to the first clean Play on the current adopted
MPEG-2 stream identified by the normalized input UID of its own adopted
open intent. Carry that private fact on the accepted open entry. General
instance and DICOMweb entries have no such shell-level stream identity
and follow the ordinary schedule. Use the existing
current shown index and accepted presented index from the production
worker. Capture monotonic time on a fresh, successful same-epoch frame
acknowledgment whose canvas revision advances and whose actual presented
index matches that frame. This is accepted canvas dwell, with actual
display checked by the browser oracle. Do not count the seed as a
physical change.

The real `loadVideo` path binds its mounted HTML canvas internally,
without changing the public constructor or method signatures. A connected
canvas with a visible owning document and a positive `checkVisibility`
observation can hold the credit. Enable the CSS visibility, opacity and
content-visibility checks. Use the same owning Document at acknowledgment
and Play. These are endpoint observations of the accepted canvas and a
document-visibility invalidation fence. The browser scorer independently
witnesses what is actually drawn. A document
visibility event, close, failure, source replacement, new canvas
effect, explicit rate or range change or consumed first Play retires
the prior observation and its listener. Test the mounted canvas again
at consumption. Pending source, frame, geometry or presentation intent
refuses credit. An unset, unavailable or throwing browser visibility check also
refuses credit. Direct mock sources without a mounted canvas and other
codecs continue through the existing schedule. Open adoption resets
first-play eligibility to the new source. Pause and rate restart after
the first play cannot acquire another credit. A valid loop setting
before first play continues to allow an in-range seed with a successor.

The first ready Play consumes eligibility even when it falls back.
On a credited Play start, skip the redundant controller step for the
already accepted seed. Anchor its PTS at Play time minus the capped credit,
then schedule the next sample from that same anchor. Never skip that
next sample or reorder later samples. End of range, singleton, absent
timing, nonpositive first gap and invalidation all follow the existing
start path. Existing loop, overrun, rate, frame-choice and error
behavior remains under its existing controls.

### Evidence

Unit controls over the actual source use a monotonic fake clock and
qualified worker acknowledgments. Exercise no prior seed, half and
full available dwell, long-held cap, actual next PTS spacing with
irregular samples, stale state, pending frame/resize/presentation,
hidden or detached viewport, missing visibility support, no usable PTS,
singleton or end of range, rate and range changes and pause/resume.
Prove the seed is neither reissued nor counted late when credit applies.
Retain existing order and accumulated PTS tests and add a forced-zero
credit mutation that fails on the shortened first interval.

Run the existing Chrome AC17 SD and HD procedures with production
packaged modules, the approved host conditions and its fixed physical
scorer. Obtain the original native and reference evidence or reacquire
those operands as required by the final exact review. Keep observed
initial dwell and timing facts separate from measured throughput.
Do not add an untimed seed hold to the formal procedure or change its
minimum throughput. If the unchanged test still misses the floor,
keep the actual refusal and F-242 open.

## S50 one-to-one converted video draw qualification

The formal first-play dwell attempt showed 249 ordered SD frame changes in
ten seconds. The delegated stage diagnostic placed the final request
13.2 ms before cutoff. Decode and commit took 12.1 ms, then rasterization
took 8.0 ms. The bitmap was written 8.3 ms after the final eligible
canvas sample. Three separate clock traces confirmed the initial dwell
credit follows the real seed age. The trial that cached the exact IDCT
cosine basis preserved all 300 SD frame hashes, with no measured improvement
in median decode and commit and 249 SD changes. Keep that trial in the
private receipt archive.

The operator approved qualifying a direct converted-video draw when the
source and device grids match exactly. This is a shared converted-video
path. Keep the existing source admission, finite-channel checks, scratch
reservation contract, generation and output-length gate, and publication
transaction. Use the existing f64 affine basis and image origin to confirm
the exact one-to-one map at DPR 1. The eligible draw is full-size,
settled Nearest with the identity colour window and no pixel mask.
Write each accepted interleaved RGB triple through the current final byte
sink into the same opaque RGBA destination, with no allocation.
Scaled or shifted, rotated or flipped, masked, filtered, windowed and
reduced draws use the existing sampling path.

Qualify the geometry and byte contracts with exact CPU controls, including
a sub-f32 shift at a texel boundary, fractional zoom, flip, DPR, window,
mask and reduced draws. Use production WASM and the built public video
worker for exact full-frame RGBA comparisons, shared converted video
regressions, and a paired stage diagnostic. The formal AC16 to AC18
acquisition retains the existing fixed ten-second physical observation
and the 25 fps SD floor. Verify the existing release module budgets
and the full feature profile before completion.
