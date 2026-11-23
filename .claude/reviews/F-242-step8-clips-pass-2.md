# F-242 Approach step 8, synthetic MPEG-2 clips, independent review pass 2

Reviewer: Claude, independent. Worktree `/private/tmp/ocelli-s48-f242-s6`,
staged tree after GLM's fix round. Nothing was fixed, staged or committed.
`crates/ocelli-codec` was read only, never written. Scratch:
`scratchpad/f242-s8-review-2/`. Spec: ITU-T H.262 (02/2000) text at
`$TMPDIR/opencode/f242/h262.txt`, sections 5.3, 6.2.2.6, 6.3.8 and 6.3.9, and
the canonical plan's PS3.5 8.2.5 and 8.2.6 transcription.

## Commands and exit codes

| Command | Exit |
|---|---|
| `$V -m unittest discover -s scripts/tests -p 'test_video*.py'` (62 tests) | 0 |
| `$V -m unittest discover -s scripts/tests -p 'test_*corpus*.py'` (139 tests, runs ffmpeg) | 0 |
| `$V scripts/corpus_synth.py --out gen-a --case <c>` for all twelve video cases | 0 each |
| the same for the four new cases into `gen-b`, then `shasum` and `diff` over all twelve files | 0, byte-identical |
| `$V scripts/corpus_check.py --manifest-only` | 0 |
| `$V scripts/corpus_check.py --coverage` | 0, prints "12 of 12 required" |
| `ffmpeg -debug mb_type` decode of the frame-picture clip (ffmpeg 9.0.2) | 0 |
| my own header parser `hdr.py` and slice parser `dct.py` on both interlaced clips | 0 |
| control encodes with `+cgop+ilme` and `+cgop+ilme+ildct` | 0 each |
| no cargo was run | |

## The four new rows, from my generation

Part 10 instances, which is what `corpus/manifest.tsv` column 8 records:

| Row | sha256 | bytes |
|---|---|---|
| `synthetic/video_mpeg2_es_interlaced.dcm` | `a49df5d7e44054152cfeb65f0d6f3f343a99ebfc3b45f57df5c62ae1f390f589` | 68936 |
| `synthetic/video_mpeg2_es_fields.dcm` | `9d742b004503a9be2eac8479c1e798d33eb6d507f8144da54569c3535f23cbb6` | 383750 |
| `synthetic/video_mpeg2_ps.dcm` | `9e7a88f056656498cb4dbd154f7e93c5e4137073e654ad583541663dd1301801` | 54372 |
| `synthetic/video_mpeg2_es_mono2.dcm` | `3d2199d20ba4d7d2b85a09fa11fb23c2dc3dfd7d0afa43ef75c685c21a6992ff` | 51936 |

The streams are `aa0cec23...f64a` (interlaced), `93973fa4...73cf` (fields),
`4a3ca6ca...0015` (ps) and `becef720...2042` (mono2).

- The ps and mono2 digests equal pass 1's, as expected, because their source is unchanged.
- The two interlaced digests changed, because their source is now field-distinct.
- **If the coordinator accepts D1 below, both interlaced digests change again** once the fix lands. Write the manifest digests after that fix, not from this table.

All eight other rows reproduce their manifest digests byte for byte: `video_h264_mp4`, `_h264_ts`, `_hevc_main_mp4`, `_hevc_main_ts`, `_hevc_main10_mp4`, `_hevc_main10_ts`, `_mpeg2_es` and `_mpeg2_ts`. So the scan parameter leaves every progressive case alone, the HEVC TS rows included.

## Lead rulings

**1. D2, parity. Met.**

- Measured luma, decoded by ffmpeg on all 60 frames of both clips:
  - even-row mean exactly 100.0
  - odd-row mean exactly 156.0
  - largest per-pixel error over the band rows 0
- Both levels are inside studio range 16 to 235. They are 56 apart, against a tolerance of 12, so the margin holds at q 2 with room to spare.
- **Parity-swapped field clip:** I flipped every picture_structure (1 to 2, 2 to 1) in the published `video_mpeg2_es_fields.bin` and ran `decoded_gold` on it. It refused with "decoded interlaced field parity differs from the source levels".
- **Parity-swapped frame clip:** I encoded the frame-picture case from a source with every row pair swapped. `decoded_gold` refused it the same way, after the identity check had passed.
- Generator mutations M1, M3 and M7 below refuse publication. M3 shows that the pixel band refuses on its own, with the header read-back disabled.
- The mocked line-doubling and parity-swap unit tests exist and pass.

**2. S1, field DCT. The fix is wrong. See D2 below.**

- My `-debug mb_type` decode does show zero `=` markers: no field motion.
- **That marker does not report intra `dct_type`.** I parsed the first macroblock of every I-picture slice myself, per 6.2.4 and 6.2.5: quantiser_scale_code, extra_bit_slice, address increment, macroblock_type, then dct_type.
- **160 of 180 have dct_type 1 (field DCT).** These are slice rows 5 to 36 of all five I pictures. Only slice rows 1 to 4, which hold the frame-identical marker, use frame DCT.
- A control encode with `+cgop+ilme` and no `+ildct` gives 0 of 180, and is 404817 bytes against 67797. So the parse discriminates, and `+ildct` is what produces field DCT.
- **Verdict:** keep both flags.
  - `+ildct` buys real field-DCT evidence.
  - `+ilme` costs nothing, though it produced no field motion, because the content is static outside the marker.
- **What AC7 has as interlaced frame-picture evidence:**
  - progressive_sequence 0
  - frame pictures with frame_pred_frame_dct 0, top_field_first 1 and progressive_frame 0
  - intra macroblocks coded with field DCT over field-distinct content, so a native decoder that mis-places field-DCT rows changes the y digest
- **Not covered:** field motion in P frame pictures.

**3. S2, read-back. Met.**

- `_probe_picture_headers` reads the clip's own sequence extension and every picture coding extension. My parser agrees:
  - frame clip: 60 pictures, all structure 3, tff 1, pf 0, progressive_sequence 0
  - field clip: 120 pictures alternating 1 then 2, all tff 0, progressive_sequence 0
- M1 (picture_structure swap) fails generation with "field picture clip does not alternate top and bottom fields".
- M6 (setfield dropped) fails it with "interlaced frame clip is not top field first".
- The corpus suite catches both too, because `test_corpus_synth.setUpModule` generates the corpus. But disabling either check (M4, M5) survives every suite. See N2.

**4. S3, MONOCHROME2. Met.**

- The plan's PS3.5 8.2.5 transcription carries the MONOCHROME2 sentence and the fragmentable and non-fragmentable sentences together, and 8.2.6 is "As 8.2.5". So `.100`, `.100.1`, `.101` and `.101.1` are all right.
- The registry (`crates/ocelli-codec/src/registry.rs:50-52`) lists the same four.
- The list is now single-sourced in `video_synth.MONO_VIDEO_MPEG2_SYNTAXES` (`scripts/video_synth.py:385`), and `corpus_check` imports it.
- M9 (drop `.101.1`) goes red.

**5. S5, the miniature. Met.** M2, deleting the top_field_first write, now goes red: 3 failures.

## Pass 1 findings

| Finding | State |
|---|---|
| D1 all-zero digests | Open by design. The coordinator writes them, see the table above and D1 below |
| D2 identical fields | **Closed** |
| S1 field DCT claimed | **Replaced by an inverse false claim, D2 below** |
| S2 no read-back | Closed |
| S3 MONOCHROME2 syntaxes | Closed |
| S4 gop | Closed. `gop` is 1, the test pins it, and `probe_corpus_clip` and `validate_native` need no special case |
| S5 miniature blind | Closed |
| N1 "12 of 8" | Closed |
| N2 VL Photographic | Closed, `corpus.md:262` |
| N3 8.2.5 only, field paragraph gaps | Closed |
| N4 hardcoded height and rate | Closed. Table 6-4's 2, 3, 5, 6 and 8 checked |
| N5 50 Hz time_code | **Fixed in a way that breaks syntax, D1 below** |
| N6 probe argv, rewrite record | Mostly closed. The probe argv is renamed and `picture_headers` is recorded. The field case's `encoder_argv` still reproduces a stream whose digest is not `clip_sha256`, and the gold says so nowhere in words. Acceptable |
| N7 mono8 bits_allocated untested | Closed, M10 red |
| N8 `mpeg` format name | Open, judged below as N3 |
| N9 mono outside MPEG-2 | Closed, M11 red |
| N10 gaps unrecorded | Closed, `corpus.md:342-345` |

## New findings

### Defects

**D1. The field clip's group header now carries a forbidden marker_bit 0, and closed_gop is cleared.**

- Location: `scripts/video_synth.py:251-255`. The fix's comment says "Bits 0 to 26 are the drop flag, the four time_code fields and their markers, closed_gop is bit 27", and the code calls `_set_bits(block, 0, 27, 0)`.
- H.262 6.2.2.6 gives time_code 25 bits, then closed_gop 1 bit, then broken_link 1 bit. Table 6-11 puts a marker_bit inside time_code, at bit 12. 5.3 says of a marker_bit that "the value zero is forbidden".
- So the rewrite clears that marker and clears closed_gop (bit 25), which `+cgop` had set.
- My parse of the produced clip:
  - all 60 field-clip GOP headers read (time_code 0, closed_gop 0, broken_link 0)
  - the frame-picture clip reads time_code 4096 (marker set) with closed_gop 1
- The miniature enshrines the error. `scripts/tests/test_video_synth.py:107` feeds `00080040`, whose 0x08 is the marker and whose 0x40 is closed_gop, and `:127-128` expects `00000000`. Mutating to `_set_bits(block, 0, 25, 0)` (M8) turns 2 tests red.
- `docs/lld/corpus.md:338` says only that the rewrite "zeroes the group `time_code`".
- Failure scenarios:
  - Any conformance-checking demuxer or decoder refuses or flags the clip, so the corpus row is not a valid H.262 stream.
  - If the native `headers.rs` later reads the GOP marker as it already reads the sequence extension's (`crates/ocelli-codec/src/video/mpeg2/headers.rs:154`), AC7's field row turns red for a fixture fault.
- Fix shape: zero bits 0 to 24 except the marker, so the 25-bit value is 4096, leave bits 25 and 26 alone, and correct the miniature's expected bytes by hand.

**D2. The LLD now states, as measured, that no macroblock of the frame-picture clip is coded interlaced. That is false for field DCT.**

- Location: `docs/lld/corpus.md:318-323`, ending "not field DCT or field motion".
- Ruling 2 has the measurement: 160 of 180 sampled intra macroblocks carry dct_type 1, and the ilme-only control gives 0.
- The `-debug mb_type` `=` marker did not reveal this, so it is the wrong instrument for intra dct_type.
- The code comment at `scripts/video_synth.py:362-363` still says the opposite of the LLD ("field DCT and field motion estimation"), and is itself half wrong, because no field motion was measured.
- Failure scenarios:
  - AC7's evidence record and the step 9 design are written from the LLD, so field DCT gets logged as an uncovered gap, and someone builds a second clip for evidence this one already provides.
  - Or someone decides `+ildct` is dead and drops it, which silently removes the only field-DCT evidence in the corpus while every check stays green. Ruling 1's band check passes the 404817-byte ilme-only clip too.
- The corrected sentence states field DCT measured by slice parse, and field motion not exercised.

### Smells

**S1. Chroma is uniform 128 in both interlaced clips, so no chroma field-placement defect is visible.**

- Location: `scripts/video_synth.py:75`.
- In a field picture each field's chroma occupies alternate chroma rows of the frame, which is a separate code path from luma in the weave.
- Measured: decoded chroma deviates from 128 by 0 on every frame. So a decoder that swaps or line-doubles chroma fields produces byte-identical cb and cr planes, and the cb and cr digests in the gold cannot see it.
- Failure scenario: the native field-pair weave places chroma rows of the bottom field on the top field's lines. AC7 and AC9 pass, and real interlaced colour video shows chroma combing.
- The same banding applied to Cb or Cr below the marker, with the band check extended, would close it.

### Nits

- **N1.** `"allIntra": true` (`scripts/video_corpus_cases.json:179`) is read by no code, only by `test_video_corpus.py:44`. The rewrite's own "not intra" refusal is the real enforcement. Either consume it or drop it.
- **N2.** The read-back conditions at `scripts/video_synth.py:485` and `:489` have no unit test feeding a mismatching header set. M4 and M5 each replace a condition with `False` and survive both suites, because the real clips are correct. A regression that weakens either condition (an `and` for an `or`) goes unseen until a clip also regresses.
- **N3, was pass 1 N8.** ffprobe 9.0.2 reports the program stream as `mpeg` (the gold records `"format": "mpeg"`). So the `mpegps` alternative at `scripts/video_synth.py:428` is unexercised on the pinned host, and the comment's "depending on the ffmpeg build" is unmeasured. `mpeg` is also MPEG-1 system. The risk stays low, because the argv test pins `vob` and the native audit maps the container. My judgement: acceptable as is, but the cheap airtight form is to check the first pack header's `01` marker bits in the probe, and to drop the dead spelling or cite the build that emits it.

## Mutations

Each was applied by exact single-match replacement with `mut.py`, then the two suites and, where named, one generation were run. The file was restored from `scratchpad/f242-s8-review-2/saved/` with `cp`, and `cmp` confirmed it. At the end, all ten in-scope files compared identical to the saved copies.

| # | Mutation | Result |
|---|---|---|
| M1 | picture_structure parity swapped, `video_synth.py:279` | video unit red (3), corpus red, generation refused by read-back |
| M2 | top_field_first write deleted | video unit red (3). **S5 closed** |
| M3 | M1 plus field read-back disabled | generation refused by the pixel band alone |
| M4 | frame read-back tff and pf condition set to `False`, `:485` | **survives both suites, N2** |
| M5 | field read-back condition set to `False`, `:489` | **survives both suites, N2** |
| M6 | `-vf setfield=tff` dropped | unit red, generation refused by read-back ("not top field first") |
| M7 | source parity swapped in `raw_frame` | unit red (5), generation refused by the pixel band |
| M8 | GOP zeroing limited to the 25 time_code bits (the D1 fix direction) | unit red (2), which **proves the miniature pins the defect** |
| M9 | `.101.1` dropped from `MONO_VIDEO_MPEG2_SYNTAXES` | red |
| M10 | `bits_allocated == 8` dropped from the mono8 check | red, pass 1 N7 closed |
| M11 | MONOCHROME2 syntax check in `case_photometric` disabled | red, pass 1 N9 closed |

Two post-hoc variants were also built without touching any source: the parity-flipped field clip and the row-swapped frame clip. Both refused, as described under ruling 1.

## Counts

Defects 2, Smells 1, Nits 3.

Pass 1 D1, the manifest digests, stays open by design for the coordinator.
