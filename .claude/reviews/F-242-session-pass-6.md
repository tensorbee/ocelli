# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 6

## Tree

- Reviewed: staged tree 9907e5a0825bde88b2da9b2eae1ad86b4e5a5efa, against pass 5's tree e9fb85c8.
- Scope: `crates/ocelli-codec` and `docs/lld/codecs.md`. GLM's scripts/ paths are out of scope.
- Every command ran on a private `git archive 9907e5a0` copy with its own CARGO_TARGET_DIR under `scratchpad/review-f242-s6-p6/`. Probes PV1 and PV4 were also run on a private `git archive e9fb85c8` copy with its own target, for comparison. The worktree was not touched. Both copies, both targets, the probe file and the copied runner were deleted afterwards, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 547 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |
| implementer's `run_mutations.py`, copied, with W, S and the target pointed at the private copy | 0 | M24 to M31, M33, M34 and M37 re-run by name, plus R1 to R6 |
| scratch probe file `tests/review_probe.rs` in the private copy, PV1 to PV7, `--nocapture` | 0 | prints only and asserts nothing. Deleted with the copy. |

## Pass 5 findings

| Finding | Status | Evidence |
|---|---|---|
| S1, a short header refuses IBBP streams | Closed | headers.rs:599-610 gives `(group, STAND_IN_BASE + index)` and leaves `previous` alone. The order check ignores unknown positions (session.rs:1140-1206). `a_picture_header_too_short_for_temporal_reference_still_opens` cuts after B2 and after P3, at EOF and mid-stream, in ES, PS and bare PES. Probe PV2, coded I0 P3 X B2, now opens. Pass 5's tree refuses it with the 6.1.1.11 order name. One consequence is new Smell S2. |
| S2, one name per cause | Closed for every cut whose next sample starts with a start code. Open where the next MP4 sample does not (new D1). | `picture_bytes` (session.rs:716-722) and `cut_by_start_code` (picture.rs). Probe PV6 checks a slice code with no body and a slice header with no macroblock, mid-stream, with a sequence_end_code inside the sample, and at EOF. Each gives the same name in the first two positions, and `Truncated` appears only at EOF. |
| S3, an unknown first frame names the plan | Closed | session.rs:479-490. M30 and M31 (pass 5's R1) are killed by `an_unreadable_first_frame_names_its_own_fault`. When a random access point serves an Unknown target, the decode reaches it as a reference and `decode_coded_frame` returns its stored structure error, which `parse_picture_header` makes the same error as its coding type. That is correct. |
| N1, Table 6-12 names | Closed | picture.rs has `0b000 => "a forbidden picture_coding_type"` and "reserved" for 101 to 111. This matches Table 6-12 (H.262 lines 3164-3175). M32 is the guard. |
| N2, ragged LLD line | Closed. A new ragged line is N1 below. | |
| N3, cut quant extension | Closed | "a quant matrix extension that a start code cuts short". M34 is killed. |
| N4, header_downloads mapping | Closed | The mapping is gone, and `header_downloads` reads `picture_bytes`. M25 is killed by `a_header_read_b_frames_cut_download_is_named_by_its_cause`. |
| N5, citation | Closed | The doc comment now cites 6.3.9 for the header fields. |

## The implementer's design points, checked

- **The overflow bound.** It holds. `count` starts at a temporal_reference of at most 1023 and rises by at most 511 a picture. The step is -512 to 511, so 511 is the upward bound and 512 the downward one, which does not matter here.
  - Below 2^41 needs fewer than about 2^31 pictures. Reaching 2^48 would take about 5.5 * 10^11 pictures, a stream of terabytes.
  - `STAND_IN_BASE + index` cannot overflow i64. `i64::try_from(found.len())` is checked. There is no `as` in the diff.
  - The prose says "over the table's 2^31 - 1 samples", but the splitter runs before `presentation_order` checks `MAX_SAMPLES` (table.rs:97). The bound actually rests on stream size, which still holds by a wide margin.
- **How the demuxer uses the stand-in.** `presentation_order` sorts by `(group, count)` and gives each sample its rank as pts (table.rs:101-118, annexb.rs, pes.rs). There is no arithmetic on the count, so 2^48 never reaches a time.
  - The stand-in sorts last in its own group and never crosses into the next one.
  - TS and MP4 take container times, so the stand-in plays no part there.
  - The known frames keep their relative order. A known frame shown after the lost picture's true slot moves one index earlier (S2).
- **The order check's set of readings.** It is bounded and sound.
  - `held` is only ever None, the last known reference or `usize::MAX`. Two readings that differ by one in `matched` cannot both survive a known B-frame, and two readings merge at the next known reference. So the set stays at about three.
  - Probe PV3, 40,001 samples alternating unknown and P, opens in 195 ms in a debug build.
  - A table passes only if some kind given to each unknown frame produces the known frames in the table's order. So it accepts no known-frame order that 6.1.1.11 cannot produce.
  - `display` is a permutation by construction (session.rs:345-353), so filtering by `unknown` cannot hide a duplicate.
  - R2, which drops the `matched == known.len()` test, survives. It is an equivalent mutant. A reading that survives has output every known frame, each matched in sequence, so `matched` is always `known.len()`.
- **`picture_bytes`.**
  - Elementary stream, PS, PES and TS: samples are contiguous access units, and each starts at a prefix. So the appended bytes are exactly the next unit's start code.
  - The header and extension readers go through `Vlc`, which refuses at a prefix.
  - The slice window ends at the next prefix plus three. `skip_stuffing` and `code_at` read the code as a code. So in these containers the appended code cannot be read as data.
  - The MP4 case is not sound (D1).
- **`parse_sample` returns ranges only.** This is sound for memory and order. `pictures` is filled in coded order once `stream` is complete, and holds ranges, not copies. The old per-sample `Result`s are the same size.
- **S3.** Checked above. It is correct with and without a serving random access point.
- **The pixel question, re-checked.** Unknown is still a reference that names no reference, and it is never a start. Every plan through it reaches the picture layer and is refused.
  - In PV2, B2, whose planned backward reference is the stand-in X, is refused with X's own name. P3, coded before X, decodes.
  - In the splitter containers I found no plan that decodes a frame whose true reference was an Unknown picture or a stand-in.
  - The one wrong-pixel path I found is a container-boundary path (D1), not a reference path.
- **The remaining stream refusals.**
  - These are sound: no readable first sequence header and extension, no picture start code, a sample with no picture, and an orphan slice.
  - The ones the LLD does not list are S1.

## New findings

### Defect

**D1. In MP4, `picture_bytes` appends everything up to the first start code of the next sample, so a picture is decoded with bytes that the container puts in another sample.** session.rs:716-722, at `let end = units(rest).next()...`.
- In an MP4 the next sample need not begin with a start code. Leading bytes before it are then appended to the previous sample's last picture and decoded as that picture's last slice.
- Probe PV4 cuts the last 1, 2 or 3 bytes off sample 1, an I picture of luma 20, and moves those bytes to the start of sample 2.
  - 9907e5a0 decodes sample 1 as uniform 20 from bytes the container gives to sample 2.
  - Pass 5's e9fb85c8 refuses it with `Truncated`.
  - The same cut with no moved bytes is refused with "a slice that a start code cuts short".
- Probe PV5 is the quietly wrong pixel. Sample 1 holds the first 24 or 25 bytes, which are the same for a (20, 128, 128) picture and a (20, 140, 128) picture. Sample 2 begins with the rest of the 140 picture. Sample 1 decodes `Ok` with Cb 140, and 128 and 100 give the same result.
  - Which chroma the viewer shows for sample 1 depends on bytes outside sample 1. Nothing is refused or named.
- Probe PV1 is the regression. Sample 1 is a whole, valid I picture of luma 20. Sample 2 begins with bytes that are not a start code. Pass 5's tree decodes sample 1 as 20 in every case. 9907e5a0 refuses it:
  - `FF EE` gives "a macroblock address past the end of its row".
  - `00 FF` gives "a macroblock_address_increment code no table holds".
  - `00 00 01 01`, a slice code that opens the next sample, gives `Truncated { "MPEG-2 video" }` mid-stream. That is also against the S2 ruling.
- No test covers an MP4 sample that does not open with a start code. That is why M24 to M26 kill only start-code-led cases.
- Fix rule:
  - The appended bytes must be the next sample's own leading start code, after zero stuffing at most. Otherwise nothing is appended, and the picture ends at its sample's end as in pass 5.
  - A slice start code from the next sample must never become a slice of this picture.
  - Test with an MP4 whose next sample begins with non-zero bytes, and with a slice code. Run it on a whole picture and on a cut one, and check that the whole one decodes and the cut one is refused.

### Smell

**S1. Three cuts inside a unit still refuse the whole stream at open, as `Truncated` mid-stream, and the LLD's list of what still refuses the stream does not name them.** session.rs:767, :789 and :762. The list is at codecs.md:2657-2664.
- (a) A picture header followed by a bare `00 00 01 B5`, a coding extension cut right after its start code.
  - The splitter tolerates it, because `extension_bits(body).ok()` gives no coding extension.
  - `parse_sample`'s `bits.bits(4)?` then refuses `open` with `Truncated { "MPEG-2 extension" }`. Probe PV7 shows this in ES mid-stream, ES at EOF and MP4.
  - The same extension cut 2 bytes in opens. So the case contradicts codecs.md's "a coding extension too short for its picture_structure leaves the picture without one" and the pass 4 S1(a) ruling.
- (b) A group of pictures header cut 1 byte into its body, mid-stream: `open` gives `Truncated { "MPEG-2 group of pictures header" }`.
- (c) A repeat sequence header cut 4 bytes into its body, mid-stream, after a readable first one: `open` gives `Truncated { "MPEG-2 sequence header" }`. The LLD's "no readable sequence header" reads as the first one only.
- Rule:
  - (a) should leave the picture without a coding extension, as the 2-byte cut does.
  - (b) and (c) either become per-sample refusals or are added by name to "What still refuses the stream".
  - Whichever stays a refusal at open must not be `Truncated` mid-stream.

**S2. The stand-in sorts last in its group, so a decodable known frame shown after the lost picture's true slot gets the wrong frame index, and in ES, PS and PES the wrong pts.** headers.rs:599-610 and codecs.md:2615-2625.
- Probe PV2 is coded I0 P3 X B2, then a new sequence, where X is the lost B1.
- 6.3.9 puts the true display at I0 X B2 P3, at indices 0 to 3. The table gives I0 at 0, B2 at 1 (refused through X), P3 at 2 and X at 3.
- So `decode_to(2)` returns P3's pixels at an index where the stream displays B2, and P3's own index 3 returns a refusal.
- In general, when the lost picture is a B-frame, the reference coded before it is shown one index early. Frames between are refused, and the group's end realigns.
- Not every slot is unknowable. 6.3.9 counts temporal_reference up by one per frame, so in this group the known values 0, 2 and 3 leave exactly one gap, 1.
- The ruling asked for uniqueness and acceptance, and both hold. It did not address the index, and the LLD says only that the order "holds every sample". A DICOM frame number, or an SR reference to one (D13), names a different picture after the cut than the stream's own numbering.
- The lead should decide one of two things:
  - fill a single gap in the group's counts when there is exactly one, keeping `STAND_IN_BASE` otherwise
  - or state the shift in the LLD as accepted

### Nit

**N1.** headers.rs:236 is a ragged one-word line, `/// picture_structure`, left by the rewrap of the paragraph above.

**N2.** Two wording points in the bound's prose, at headers.rs:45-48 and codecs.md:2618-2620:
- It says "moves at most 511 per picture" where the step can be -512. Only the upward bound matters, so it should say "rises at most 511".
- It cites "the table's 2^31 - 1 samples" for a count the splitter computes before that limit is checked. The bound really comes from stream size.

**N3.** The "past every count" property of `STAND_IN_BASE` is untested. R3 sets it to `1 << 10` and survives, because every test refers to the constant symbolically and no test group runs past 1024 counts. A group of more than 1024 pictures with a short header would show the gap.

No em-dash, no prose semicolon and no `as` cast in the added lines.

## Mutations

Each ran through the implementer's runner, copied and pointed at the private copy and its own target, over `--lib mpeg2::`, `--test mpeg2_session` and `--test mpeg2_refuse`. Each file was restored from a saved copy and compared byte for byte, and every restore matched.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| M24 | `picture_bytes` appends nothing | Killed | three session tests |
| M25 | `header_downloads` reads the bare range | Killed | `a_header_read_b_frames_cut_download_is_named_by_its_cause` |
| M26 | `open` reads coding type and structure from the bare range | Killed | unreadable and short-header session tests |
| M27 | every stand-in shares one count | Killed | headers stand-in tests |
| M28 | stand-in is the bare index | Killed | headers and session stand-in tests |
| M29 | the order check keeps unknown positions | Killed | six session tests |
| M30 | S3's own-fault branch off | Killed | `an_unreadable_first_frame_names_its_own_fault` |
| M31 | Unknown counted as a random access point | Killed | same |
| M33 | slice cut not renamed | Killed | unreadable session test, refuse keeps-last-good test |
| M34 | quant cut not renamed | Killed | two session tests |
| M37 | Unknown read only as a B-frame | Killed | `an_unknown_frame_the_table_shows_later_is_ordered_as_a_reference` |
| R1 | append the prefix without its value byte | Killed | 33 tests |
| R2 | order check's `matched == known.len()` replaced by true | Survived, equivalent | see the order-check note above |
| R3 | `STAND_IN_BASE` = `1 << 10` | **Survived** | none (N3) |
| R4 | `cut_by_start_code` renames every malformed read | Killed | 25 tests |
| R5 | a reference reading outputs nothing it held | Killed | 32 tests |
| R6 | stand-in marked `random_access` | Survived, benign | The session plans its own starts from coding type and ignores the table's flag, so no session behaviour changes. |

Scratch probes, which print and assert nothing:
- PV1: a whole MP4 picture followed by a sample that opens with non-start-code bytes or a slice code. Run on both trees.
- PV2: a short header as the lost B1 in I0 P3 X B2.
- PV3: 40,001 samples alternating unknown and P, to time the order check.
- PV4 and PV5: a cut MP4 sample completed by the next sample's bytes, its own and foreign. Run on both trees.
- PV6: whole-slice cuts mid-stream, before a sequence_end_code inside the sample, and at EOF.
- PV7: a bare extension code, a cut group header and a cut repeat sequence header, mid-stream, at EOF and in MP4.

## Counts

Defects 1, Smells 2, Nits 3.
