# F-242 Approach step 8, synthetic MPEG-2 clips, independent review pass 3

Reviewer: Claude, independent. Worktree `/private/tmp/ocelli-s48-f242-s6`,
staged tree after GLM's second fix round. Nothing was fixed, staged or
committed. `crates/ocelli-codec` and `docs/lld/codecs.md` were not touched.
No cargo was run. Scratch: `scratchpad/f242-s8-review-3/`. Spec: ITU-T H.262
(02/2000) text at `scratchpad/h262/all.txt`, sections 6.1.3, 6.2.2.6 with
Table 6-11, 6.2.4, 6.2.5, 6.2.5.1 and 6.3.17.1 with Table 6-19.

## Commands and exit codes

| Command | Exit |
|---|---|
| `$V -m unittest discover -s scripts/tests -p 'test_video*.py'` (77 tests) | 0 |
| `$V -m unittest discover -s scripts/tests -p 'test_*corpus*.py'` (139 tests) | 0 |
| `$V scripts/corpus_synth.py --out gen-a --case <c>` for all twelve video cases | 0 each |
| the same for the four new cases into `gen-b`, then `cmp` of every `.dcm`, `.bin` and `.gold.json` | 0, byte-identical |
| `$V scripts/corpus_check.py --manifest-only` | 0 |
| `$V scripts/prose_check.py` | 0 |
| my own parser `indep.py`, sharing no code with `video_synth`, over both interlaced clips and two progressive controls | 0 |
| my own band measurement `bands.py` on the ffmpeg decode of both interlaced clips | 0 |
| `ffmpeg -debug mb_type` decode of the frame-picture clip | 0 |
| fifteen mutations through `mut.sh` (below) | as tabled |

## The twelve digests

Part 10 instances from `gen-a`, which is what `corpus/manifest.tsv` column 8 records.

| Row | sha256 | bytes | manifest |
|---|---|---|---|
| `video_h264_mp4.dcm` | `1175dac2b126b5baab02121eaa3ff67827e76dea5c007b3e1ac045c8272d1887` | 4890 | match |
| `video_h264_ts.dcm` | `255eaf9935cbae9f91e744be37255db70b262a485a970fec681a1d76ebbb8f2f` | 21632 | match |
| `video_hevc_main_mp4.dcm` | `be78a770b09659ceb66ba58621d0c5feda0e63f55deddf76a14d292dcdb25233` | 6814 | match |
| `video_hevc_main_ts.dcm` | `8e1e2546babf8c9ed160900ffa9f22891829ff66f3aab52ce47e1630f1229c28` | 34030 | match |
| `video_hevc_main10_mp4.dcm` | `fa5ea6bebbf5ae2e6b5cf129f1e268ff8f9b25f646330cd77147b31a15bbbc58` | 6622 | match |
| `video_hevc_main10_ts.dcm` | `37ee802cf6b84f525ed8795204eed01f52d0547f8752ebc6be9ea4b7ddde8d14` | 34032 | match |
| `video_mpeg2_es.dcm` | `c90fae5da5435a6baca3e386b7699519eebe3f30be39545ce6c84504e1dc885d` | 51944 | match |
| `video_mpeg2_ts.dcm` | `ab68f027092fa4676e5abe679d3dc923a6fff886aded5cefef61a21ab672006e` | 67884 | match |
| `video_mpeg2_es_interlaced.dcm` | `7251b4a8c47381bdf86fc8e35f6e32c88ea686efba43e5f9fcab9bc5f31fa33a` | 227336 | zeros, coordinator |
| `video_mpeg2_es_fields.dcm` | `8418913685fe44deefc15cb8624f736bf87de929713067aef3dbe7e51164ceaf` | 387590 | zeros, coordinator |
| `video_mpeg2_ps.dcm` | `9e7a88f056656498cb4dbd154f7e93c5e4137073e654ad583541663dd1301801` | 54372 | zeros, coordinator |
| `video_mpeg2_es_mono2.dcm` | `3d2199d20ba4d7d2b85a09fa11fb23c2dc3dfd7d0afa43ef75c685c21a6992ff` | 51936 | zeros, coordinator |

- All eight non-interlaced rows that have manifest digests reproduce them byte for byte.
- The ps and mono2 digests equal pass 2's, as expected.
- All four new digests equal GLM's reported values, and a second generation into `gen-b` reproduces them.
- The streams are:
  - interlaced `fafe38baea168693097a0397ade8e05f65cba2d183db30a2a7f46dec89e1ca54`
  - fields `ba9e79a4bf6ff15f9392d1904a6150eca6542af242157448d90d6c90a219a014`
  - ps `4a3ca6ca...0015` and mono2 `becef720...2042`, both unchanged from pass 2
- The interlaced instance grew from 68936 to 227336 bytes. That is the cost of the alternating chroma rows, which are the highest vertical frequency in 4:2:0 frame-organised chroma blocks.

## Lead rulings

**1. D1, group header. Met.**

- Hand check of the miniature against 6.2.2.6 and Table 6-11:
  - Layout: time_code is 25 bits (drop_frame_flag 1, hours 5, minutes 6, marker_bit 1, seconds 6, pictures 6), so the marker is header bit 12. Then closed_gop is bit 25, broken_link is bit 26, and bits 27 to 31 are next_start_code stuffing.
  - Input `00 08 12 C0`. Bits 0 to 11 are 0. Bit 12 is the 0x08 of byte 1, set. Seconds (bits 13 to 18) are 0. Pictures (bits 19 to 24) are `10010` from byte 2 plus the top bit of 0xC0, so `100101` = 37. Closed_gop (bit 25) is 1, and broken_link is 0.
  - Output 4096 into bits 0 to 24 gives `00 08 00`, with bit 24 = 0. Bits 25 and 26 are kept, so byte 3 is `0100 0000` = 0x40.
  - So `00080040` is right, `_set_bits(block, 0, 25, 4096)` (`scripts/video_synth.py:271`) writes exactly that, and drop_frame_flag is 0 as a 25 Hz sequence requires.
- My independent parse of the published clips:
  - field clip: 60 group headers, every one (time_code 4096, closed_gop 1, broken_link 0)
  - frame clip and progressive controls: 4096, 4108, 4120, 4171 and 4183. These are 00:00:00:00, :12, :24, 1 s + 11 and 1 s + 23 at 25 Hz, all with the marker set and closed_gop 1.
- `_assert_group_headers` (`:368-384`) is called on every interlaced clip. Its bad-header unit test covers marker 0, closed_gop 0 and both cleared. M1, M2, M9 and M15 are red.

**2. D2, field DCT. Met.**

- Parser against the spec, for the first macroblock of a slice:
  - 6.2.4: no `slice_vertical_position_extension` (vertical_size 576 is at most 2800), and no priority_breakpoint (no scalable extension). quantiser_scale_code is 5 bits. Then `if nextbits()=='1'` brings in the slice extension, else extra_bit_slice is 0. So bit 5 == 0 is the right test, and a 1 refuses.
  - 6.2.5: macroblock_escape needs a leading `0000 0001 000`, so a first bit 1 excludes it. Table B.1 codes increment 1 as `1`, which is column 0, and ffmpeg starts every slice there.
  - 6.2.5.1: Table B.2 for I pictures codes `1` as intra and `01` as intra+quant. There is no spatial_temporal_weight_code outside spatial scalability and no motion type for intra. dct_type then follows at once in a frame picture with frame_pred_frame_dct 0. The macroblock quantiser_scale_code comes after dct_type (6.2.5), and the code reads dct_type before it in both branches.
  - The gating in `_probe_field_dct` matches 6.2.5.1's condition: picture_coding_type 1, picture_structure 3 and frame_pred_frame_dct 0, at picture coding extension bits 22 to 23 and 25.
- My independent parse (`indep.py`, its own bit reader, no `video_synth` import):
  - 180 I-picture slices in 5 I pictures, all first macroblocks of type `1`
  - **160 with dct_type 1**, in slice rows 5 to 36
  - frame DCT in rows 1 to 4, the rows that hold the marker
  - this equals the gold's `{"slices": 180, "fieldDct": 160}`
- `-debug mb_type` on the frame clip:
  - 83526 S, 8166 i and 3888 `>` markers
  - zero `=` markers, so no field motion. That matches the LLD's "not exercised"
- The claim and its wording: `docs/lld/corpus.md:324-334` now states field DCT as measured and field motion as an evidence gap, and the code comment at `scripts/video_synth.py:475-481` agrees. See N1 for the stated reason.
- The probe refuses at zero (`:438-439`) with unit coverage. M3, M4 and M10 are red at unit level.

**3. S1, chroma. Met.**

- Source levels: Cb and Cr are 100 on even and 156 on odd chroma rows from row 32, and 128 above it (`scripts/video_synth.py:75-88`).
  - Both values are inside the chroma studio range of 16 to 240, and they are 56 apart.
  - I checked the BT.601 corners (Y 100 or 156 against CbCr 100 or 156). All four stay in RGB gamut.
- Measured on the ffmpeg decode of all 60 frames:
  - field clip: every luma and chroma band row mean is exact (100.000 and 156.000) with a per-pixel maximum error of 0
  - frame clip: luma is exact, chroma means are 100.094 and 155.906 with a per-pixel maximum error of 1
  - chroma rows above the band are 128 exactly in both clips
- Tolerance 12 against the measured 0.094 has ample margin. The defects it must reject sit at least 28 away: a swap is off by 56, line-doubling by 56, and a blend toward 128 by 28.
  - M7 (tolerance 56) turns 4 unit tests red.
  - M8 (tolerance 0) refuses the frame clip, which shows the tolerance is needed.
- `decoded_gold` checks both chroma planes (`:689-692`).
  - M5 (chroma band calls removed) turns 2 unit tests red.
  - M6 (chroma source parity swapped) is refused at generation by the band.
- An observation, not a finding: 6.1.3 says 4:2:0 chroma blocks are always frame-organised for DCT.
  - So in the frame clip the chroma band evidences chroma row order under frame DCT. It also catches a decoder that wrongly applies dct_type to 4:2:0 chroma.
  - The field clip carries the chroma field-weave evidence.
  - Nothing in the LLD claims otherwise.

**4. Nits. Met.**

- `allIntra` is consumed at `scripts/video_synth.py:539-540`, and the gop 2 unit test refuses it. M12 is red.
- The read-back conditions now have bad-header-set unit tests. M13 (progressive_frame dropped from the frame condition) and M14 (top_field_first dropped from the field condition) are red, so pass 2's M4 and M5 survivors are closed.
- Both program-stream spellings remain (`:549`). The first pack header is checked for `01` (`:552-556`).
  - The published ps clip's first pack byte is `0b01000100`, and ffprobe reports `mpeg`.
  - M11 (marker check dropped) is red.

## Pass 2 findings

| Finding | State |
|---|---|
| D1 forbidden marker_bit 0, closed_gop cleared | **Closed** |
| D2 LLD denied field DCT | **Closed** |
| S1 chroma uniform 128 | **Closed** |
| N1 `allIntra` unread | Closed |
| N2 read-back conditions untested | Closed |
| N3 `mpegps` spelling unexercised | Closed by the pack-marker check, both spellings kept per ruling |
| pass 1 D1 manifest digests | Open by design for the coordinator, digests above |

## New findings

### Defects

None.

### Smells

None.

### Nits

**N1. The stated reason for "no field motion" is wrong, though the claim is true.**

- Location: `docs/lld/corpus.md:330-333` and `scripts/video_synth.py:476-478`.
- Both say field motion is absent "because the clip is all-intra in its I pictures and the content outside the marker is static".
  - "All-intra in its I pictures" is true of every clip.
  - The clip has 55 P pictures, and they carry 3888 forward-predicted macroblocks inside the changing marker. ffmpeg's `+ilme` search coded all of them with frame motion.
- The honest form is "field motion was measured absent (zero interlaced macroblocks under `-debug mb_type`) and the generator does not measure it". That form stays true if the source changes.
- Failure scenario: a step 9 reader concludes the frame clip has no P-picture motion at all, and treats the P frame-picture `frame_motion_type` and coded-macroblock `dct_type` paths as untested. Those paths do run in this clip.

**N2. "160 of the 180" is a prose count beside the gold that records it, and nothing pins it.**

- Location: `docs/lld/corpus.md:327`.
- The probe refuses only at zero, as ruled.
- M3 (dct_type read one bit late in the type `1` branch) is caught by the unit test. But on the real clip it yields `fieldDct` 180, and generation publishes.
- So an ffmpeg upgrade or a parser regression that the miniatures miss changes the recorded count, and the LLD's number goes stale silently. This is the CLAUDE.md "count in prose beside the command that prints it" pattern.
- Failure scenario: the gold says 120 after a host upgrade, the LLD still says 160, and AC7's evidence record copies the LLD.
- Fix shape: either name where the count lives (`observed.field_dct` in the gold) instead of the number, or pin the count in the gold check.

**N3. Two prose semicolons in comments.**

- Locations: `scripts/video_synth.py:430`, a comment on the picture coding type bits, and `scripts/tests/test_video_synth.py:406`.
- Both are outside `prose_check.py`'s scope, so no gate fails. CLAUDE.md's rule is "tracked prose".
- Failure scenario: none at runtime, it is house style only.

## Mutations

Each mutation is an exact single-match replacement by `mut.sh`. The video unit suite was run, and where a case is named, one generation into scratch. The file was then restored from `scratchpad/f242-s8-review-3/saved/` with `cp`, and `cmp` confirmed it. At the end, all nine in-scope files compared identical to the saved copies. No git checkout, restore or stash was used.

| # | Mutation (`scripts/video_synth.py`) | Result |
|---|---|---|
| M1 | time_code value 4096 to 0 | unit red (2), fields generation refused "marker_bit 0" |
| M2 | GOP write widened to 27 bits, `4096 << 2` (clears closed_gop) | unit red (2), fields generation refused "closed_gop 0" |
| M3 | dct_type read at `offset + 3` in the type `1` branch | unit red (1 failure, 1 error). **Generation publishes with fieldDct 180**, see N2 |
| M4 | slice offset 6 to 5 (extra_bit_slice skipped) | unit red (1 failure, 1 error). Generation publishes |
| M5 | both chroma band calls removed | unit red (2) |
| M6 | chroma source parity swapped | unit red (2 failures, 1 error), fields generation refused by the band |
| M7 | band tolerance 12 to 56 | unit red (4) |
| M8 | band tolerance 12 to 0 | unit green, frame generation refused (chroma 100.094) |
| M9 | closed_gop read-back removed | unit red (1) |
| M10 | frame_pred_frame_dct gate removed from the probe | unit red (1) |
| M11 | pack-header `01` check removed | unit red (1) |
| M12 | `allIntra` check disabled | unit red (1) |
| M13 | progressive_frame dropped from the frame read-back | unit red (1) |
| M14 | top_field_first dropped from the field read-back | unit red (1) |
| M15 | marker_bit read-back removed | unit red (2) |

On M4, the published clip there would carry a wrongly measured count. The unit miniature is the guard, which is adequate since the production path is the same function.

## Counts

Defects 0, Smells 0, Nits 3.

Pass 1 D1, the manifest digests, stays open by design for the coordinator. The four values in the table above are the ones to write.
