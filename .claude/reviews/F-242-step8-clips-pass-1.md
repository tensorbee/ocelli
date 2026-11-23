# F-242 Approach step 8, synthetic MPEG-2 clips, independent review pass 1

Reviewer: Claude, independent. Worktree `/private/tmp/ocelli-s48-f242-s6`,
staged tree against HEAD `6134e92e`. Nothing was fixed, staged or committed.
Scratch: `scratchpad/f242-s8-review-1/`.

Spec read: ITU-T H.262 (02/2000) text, 6.1.1.3, 6.1.1.4.1, 6.1.1.6, 6.1.1.7,
6.1.1.8, 6.2.2, 6.2.2.1, 6.2.2.3, 6.2.3, 6.2.3.1, 6.2.4, 6.2.5, 6.2.5.1,
6.3.8, 6.3.9 and 6.3.10. Plan: canonical `.claude/plans/F-242-design.md`,
AC6, AC7, AC9, items 3 to 5 and every Lead amendment. The worktree's copy of
the plan is older and lacks the slice 5, slice 6 and step 7 amendments, so
the canonical one was used.

## Commands and exit codes

| Command | Exit |
|---|---|
| `$V -m unittest discover -s scripts/tests -p 'test_video*.py'` (46 tests) | 0 |
| `$V -m unittest discover -s scripts/tests -p 'test_*corpus*.py'` (135 tests, runs ffmpeg) | 0 |
| `$V scripts/corpus_synth.py --out gen-a --case <c>` for es, es_interlaced, es_fields, ps, es_mono2 | 0 each |
| the same into `gen-b` | 0 each |
| `shasum` over every file of gen-a and gen-b, `diff` | 0, byte-identical |
| `$V scripts/corpus_check.py --manifest-only` | 0 |
| `$V scripts/corpus_check.py --coverage` | 0, prints "12 of 8 required" |
| own header parser `hdr.py` on all four clips, own PS demux, ffprobe, ffmpeg decode | as below |
| no cargo was run | |

## What was verified true

**Bit positions, all against H.262 itself.**

- 6.2.2.1: after the 32-bit start code, horizontal_size_value 12, vertical_size_value 12, aspect 4, frame_rate_code 4. So vertical_size is bits 12 to 23 and frame_rate_code bits 28 to 31. Correct.
- 6.2.2.3: identifier 4, profile_and_level 8, progressive_sequence 1. So bit 12. Correct.
- 6.2.3: temporal_reference 10 then picture_coding_type 3. So bits 0 to 9 and 10 to 12. Correct.
- 6.2.3.1: identifier 4, four f_codes of 4 bits each (bits 4 to 19), intra_dc_precision 20 to 21, picture_structure 22 to 23, then top_field_first 24, frame_pred_frame_dct 25, concealment_motion_vectors 26, q_scale_type 27, intra_vlc_format 28, alternate_scan 29, repeat_first_field 30, chroma_420_type 31 and progressive_frame 32. Every offset in `_rewrite_field_picture_stream` matches.

**6.3.10 rules.**

- In a field picture top_field_first shall be 0 and frame_pred_frame_dct shall be 0.
- repeat_first_field shall be 0 in a field picture.
- progressive_frame 1 requires picture_structure Frame, so a field picture has progressive_frame 0.
- chroma_420_type shall equal progressive_frame in 4:2:0.
- The rewrite writes all five values correctly. f_codes stay 15, as 6.3.10 requires in an I picture with concealment_motion_vectors 0. My parse read (15,15,15,15) on all 120 field pictures.

**Intra macroblock syntax is identical.**

- 6.2.5.1 reads frame_motion_type only for a frame picture with frame_pred_frame_dct 0 and motion. It reads field_motion_type only for motion. It reads dct_type only for a frame picture with frame_pred_frame_dct 0.
- So an intra macroblock in a frame picture with frame_pred_frame_dct 1 carries the same syntax as one in a field picture, with no motion type and no dct_type. The match holds only while concealment_motion_vectors is 0. Otherwise 6.2.5 reads motion_vectors(0), whose field form differs, and the rewrite refuses that case.
- 6.2.4 reads slice_vertical_position_extension only above 2800 lines.
- A 288-line half picture has 18 macroblock rows, the same as one field of a 576-line frame. My parse found slices 1 to 18 in every field picture.

**Sequence and GOP headers.**

- 6.1.1.6 says "a repeat sequence header shall not precede the second of these two field pictures". 6.1.1.7 says a GOP header is followed by a coded I-frame. Keeping both headers only before top fields is therefore required, not merely allowed.
- 6.1.1.6 also requires that, once the first sequence display extension is dropped, no later one appears. Dropping every display extension satisfies that.
- My parse found no SH, SE, GOP or SDE unit between the two fields of any pair.

**temporal_reference.** 6.3.9 says both fields of a coded frame carry the same value, and the first frame after a GOP header carries 0. Every field reads 0, which is correct because every frame follows a GOP header.

**The `bb` from ffprobe is not a bit error.**

- My parse reads picture_structure 01, Top Field in Table 6-14, on the first field of every pair, then 10 on the second. 6.1.1.4.1 says field pictures are coded in output order, so the stream codes top first.
- ffprobe's per-frame `top_field_first` reads 1 on all 60 frames.
- With mutation M1 applied, the clip reads per-frame 0 on all 60 frames, and the stream-level `field_order` stays `bb` in both.
- So `bb` reflects the top_field_first bit, which 6.3.10 requires to be 0 in a field picture. It does not reflect the coded order.

**Hand-built miniature.** I worked out every expected byte in `test_the_field_pair_is_rewritten_byte_for_byte` by hand. All of them are correct:

- vertical 288 to 576 gives `02 40`
- rate 6 to 3 gives `13`
- byte 1 of the sequence extension goes from `8a` to `82`
- picture_structure gives `f1` and `f2`
- bytes 3 and 4 of the coding extension become `00 00`
- temporal_reference 5 to 2 makes the bottom field's header equal to the top field's

**The interlaced frame-picture clip, from my own parse.**

- progressive_sequence 0
- top_field_first 1, frame_pred_frame_dct 0, progressive_frame 0, chroma_420_type 0 and picture_structure Frame on all 60 pictures
- GOP 12, 5 I pictures and 55 P pictures

**The program stream.**

- Pack header marker bits are `01`, which is MPEG-2 per H.222.0, on all 26 packs.
- The streams are 0xBB system header, 0xE0 video and 0xBE padding.
- The video PES payload is byte-identical to `video_mpeg2_es.bin`, which suits AC6.
- `validate_native` maps `mpegps` to `ProgramStream`, and M11 proves the test bites.

**MONOCHROME2.**

- The wrapper has SamplesPerPixel 1, MONOCHROME2, Bits 8/8/7, PixelRepresentation 0 and no PlanarConfiguration element.
- The clip is byte-identical to `video_mpeg2_es.bin` (`becef720...`), so AC7's Y-plane comparison is well posed.
- The manifest token is `mono8`.

**Decode identity.**

- ffmpeg decodes all four clips to 60 frames.
- My own marker read gives code n for frame n on all four.
- The largest absolute difference against `raw_frame` over the marker rows is 0.

**Determinism.** Two runs into two directories are byte-identical across all 15 files, including the gold. The gold carries no absolute path.

## Findings

### Defects

**D1. Four manifest rows carry an all-zero digest.** `corpus/manifest.tsv:143-146` (`video_mpeg2_es_interlaced`, `_fields`, `_ps`, `_mono2`) record `0000...0000` as sha256.

- The generator is deterministic and the real digests are known:
  - interlaced `92f4de9a...a5c9`
  - fields `85d93c73...aef7`
  - ps `9e7a88f0...1801`
  - mono2 `3d2199d2...92ff`
- The existing `video_mpeg2_es` row's `c90fae5d...` matches my regeneration exactly, which proves the host reproduces.
- Failure scenario: once `corpus/data` is regenerated, `corpus_check.py` verify reports four digest mismatches.
- `audit_video_rows` raises "Part10 size or digest differs from manifest" on the first of them, so `--decode-digests`, and with it `gate --all`, goes red. `--manifest-only` and `--coverage` pass because they do not read digests.

**D2. The two interlaced clips carry identical top and bottom fields, so they cannot reject a parity or weave defect.**

- `raw_frame` (`scripts/video_synth.py:34-45`) pads with neutral rows, and every marker band starts on an even row with an even height. So `_field_planes(raw_frame(n))` gives top == bottom for every n. I checked n = 0, 1, 12345 and 65535.
- Proof by mutation M1: swapping picture_structure (`video_synth.py:239`) so every pair codes bottom first still publishes. `corpus_synth.py --case video_mpeg2_es_fields` exits 0, ffprobe accepts and the decoded gold identities all pass.
- Only the miniature unit test sees the swap. The end-to-end evidence AC7 and AC9 inherit is blind to it.
- Failure scenarios in the native decoder, each passing AC7's identity and AC9's against-ffmpeg comparison exactly:
  - the session weaves the second field into the wrong parity
  - it decodes only the first field and line-doubles it
  - it writes both fields to the even lines
- Plan item 3 says a field picture pair is woven into one frame. This clip cannot evidence that.

### Smells

**S1. "Field DCT and field motion" in the frame-picture clip is claimed, not measured.**

- `docs/lld/corpus.md:304-306` says the encoder "writes field DCT and field motion estimation through `+ilme+ildct`". The flags make dct_type and frame_motion_type present in the syntax, and my parse confirms frame_pred_frame_dct 0.
- I ran ffmpeg `-debug mb_type` over all 60 pictures. It shows no interlaced marker on any macroblock: 81204 skipped, 3780 forward and 7941 intra. A control clip with genuinely interlaced content does show the `=` marker on P macroblocks.
- Whether any intra macroblock chose dct_type 1 is unmeasured, because I did not write a full macroblock parser. With identical fields, frame DCT is the likely choice everywhere.
- Failure scenario: a native decoder that mis-places field-DCT rows, or mis-reads field motion, passes this clip because neither path is exercised.

**S2. No interlace property of a produced clip is read back.**

- `probe_corpus_clip` (`scripts/video_synth.py:318-351`) checks codec, size, rate, count, random access and container. It checks nothing about progressive_sequence, picture_structure, top_field_first or frame_pred_frame_dct.
- These are pinned only by argv unit tests, and the rewrite's output only by the miniature.
- Failure scenario: an ffmpeg upgrade that ignores `setfield` or `+ildct` silently publishes a progressive or bottom-first "interlaced" clip, with valid gold.

**S3. MONOCHROME2 is accepted under `.100` and `.101` only.**

- `scripts/corpus_check.py:86-90` says "Only the two MPEG-2 syntaxes". There are four MPEG-2 syntaxes.
- PS3.5 8.2.5 and 8.2.6, as transcribed in the plan, govern both the non-fragmentable and fragmentable forms, `.100.1` and `.101.1`, under the same MONOCHROME2 sentence.
- Failure scenario: a valid MONOCHROME2 MPEG-2 instance in the fragmentable syntax, for example a TS sibling of the mono2 row, is reported as "monochrome video is only accepted under an MPEG-2 stream syntax".

**S4. The field case declares `"gop": 12` but the clip has a GOP header and a random access point on every frame.**

- The declaration is `scripts/video_corpus_cases.json:172`. The encode uses `-g 1` (`video_synth.py:269`).
- `probe_corpus_clip:335-342` and `validate_native` special-case `scan == interlaced-field`, and `test_exact_twelve_video_cases...` asserts gop 12 for every case.
- Failure scenario: any consumer that reads the case's `gop` to predict random access, such as a Rust AC7 test or an AC16-style seek measurement, expects RAPs at 0, 12, 24... and reads a false fact from the source of truth.

**S5. The miniature cannot see the top_field_first write or damage to the preserved flags (mutation M2 survives).**

- The miniature coding extension `8ffff34180` (`scripts/tests/test_video_synth.py:99`) already has top_field_first 0, and q_scale_type, intra_vlc_format and alternate_scan all 0.
- Deleting `_set_bits(block, 24, 1, 0)` leaves every test green.
- A rewrite that wrongly cleared bits 27 to 29 would also pass.
- Failure scenario: a later edit drops or mis-offsets the top_field_first write. Field pictures then carry top_field_first 1 in violation of 6.3.10, and nothing turns red.

### Nits

- **N1.** `scripts/corpus_check.py:379` prints "12 of 8 required". The 8 is stale.
- **N2.** `docs/lld/corpus.md:262` says "XC VL Photographic instance". SOP class `1.2.840.10008.5.1.4.1.1.77.1.4.1` is Video Photographic Image Storage. VL Photographic is `.77.1.4`.
- **N3.** `docs/lld/corpus.md:318` says every row is wrapped "under PS3.5 8.2.5", which is MPEG-2 only. The H.264 and HEVC rows fall under PS3.5's other sections, as the docstring at `corpus_synth.py` says ("8.2.5/7/10/11"). The field paragraph (`corpus.md:309-316`) also omits three facts:
  - the rewrite also requires concealment_motion_vectors 0
  - sequence and GOP headers are kept only before top fields
  - the sequence display extension, and with it the colour description, is dropped from that one clip
- **N4.** Two values are hardcoded:
  - `_rewrite_field_picture_stream` writes vertical_size 576 whatever the case's height (`video_synth.py:199`)
  - `_FIELD_PICTURE_RATE_CODES` holds only 25 (`video_synth.py:117`)

  Both fail loudly, through the probe's height check or a KeyError. Even so, the height should come from the case.
- **N5.** The GOP time_code in the field clip counts at 50 Hz while frame_rate_code says 25. ffprobe shows `00:00:00:48`, an impossible 25 Hz time code. 6.3.8 says time_code plays no part in decoding.
- **N6.** In the gold, `observed.probe_argv` ends in the temporary `clip.bin` while the other argv carry the published name (`video_synth.py:351`). For the field case, `encoder_argv` reproduces the pre-rewrite half-height 50 fps stream, and the gold has no field saying the clip was rewritten (`video_synth.py:398`).
- **N7.** The `mono8` check's `bits_allocated == 8` term is untested, and mutation M9 survives (`corpus_check.py:217-221`). The video tuple covers it for video rows only.
- **N8.** The probe accepts format name `mpeg` (`video_synth.py:343-349`), which ffprobe also reports for an MPEG-1 system stream. Only the argv test pins `vob`, as M12 shows, though the native audit would likely refuse an MPEG-1 pack.
- **N9.** `case_photometric` (`video_synth.py:305-315`) does not refuse MONOCHROME2 on a non-MPEG-2 case. `corpus_check` catches it later.
- **N10.** Two gaps are recorded nowhere, and each LLD entry would say what the evidence does not cover:
  - The field clip is all-intra, so a second field never predicts from its first (7.6.2.1, 7.6.3.5), and AC7's field-picture evidence covers I field pairs only. `docs/lld/corpus.md` does not say so.
  - No MPEG-2 bare PES or MP4 corpus row exists for AC6's five containers.

Observation, not counted: no MPEG-2 elementary stream clip, old or new, ends in a sequence_end_code, although 6.2.2's syntax ends with one. This is ffmpeg's behaviour and predates step 8.

## Mutations

Each was applied by exact single-match replacement and the two suites re-run. The file was then restored from `scratchpad/f242-s8-review-1/saved/` and confirmed with `cmp`. All restores were byte-identical.

| # | Mutation | Result |
|---|---|---|
| M1 | picture_structure parity swapped, `video_synth.py:239` | unit red (miniature). **Generation still exits 0 and publishes, D2** |
| M2 | top_field_first write deleted, `:240` | **survives, S5** |
| M3 | progressive_sequence offset 12 to 13, `:208` | red |
| M4 | chroma_420_type offset 31 to 30, `:243` | red |
| M5 | frame_rate_code offset 28 to 27, `:200` | red |
| M6 | sequence header kept before bottom fields, `:197` | red |
| M7 | `.102` added to MPEG2_MONO_VIDEO_SYNTAXES | red |
| M8 | mono expected PlanarConfiguration -1 to 0 | red |
| M9 | `bits_allocated == 8` dropped from the mono8 check | **survives, N7** |
| M10 | writer always writes PlanarConfiguration | red |
| M11 | audit maps `mpegps` to `MpegPs` | red |
| M12 | `vob` muxer changed to `mpeg` | red (argv test only) |
| M13 | mono-outside-MPEG-2 check disabled | red |

## Counts

Defects 2, Smells 5, Nits 10.
