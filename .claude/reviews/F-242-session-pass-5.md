# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 5

## Tree

- Reviewed: staged tree e9fb85c82c9115e43ed45194cedc59829dc0c53b, against pass 4's tree e167e82a.
- Scope: `crates/ocelli-codec` and `docs/lld/codecs.md`. scripts/, corpus/ and scripts/tests/ are out of scope.
- Every command ran on a private `git archive e9fb85c8` copy with its own CARGO_TARGET_DIR under the reviewer's own scratch folder. The worktree was not touched. The copy, its target and the copied mutation runner were deleted afterwards, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 542 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |
| implementer's `run_mutations.py`, copied, with W, S and the target pointed at the private copy | 0 | M1, M7, M17, M18, M19, M20, M22 and M23 re-run by name, plus R1 to R6 |

## Pass 4 findings

| Finding | Status | Evidence |
|---|---|---|
| S1(a), a cut inside a unit refuses the whole stream | Closed for the cuts it named, open for one width (new S1) | headers.rs:437-447 and :522-527 read the header and extension with `.ok()`, so the split never fails. The session tests cut the header 3 bytes in and the coding extension 2 bytes in, in five containers, at EOF and mid-stream. A header cut before its 10th bit still refuses the stream through the demuxer or the order check (new S1). |
| S1(b), a mid-stream 6.3.1 case named as truncation | Closed for the header cases, open for slices (new S2) | session.rs:690-711 names the header, extension and no-slice cases. A slice cut by the next sample's start code still returns `Truncated { "MPEG-2 video" }`. |
| S2, the picture header's refusals at open and the extension's per sample | Closed | `SamplePicture` keeps `picture_coding_type` as a `Result` (session.rs:838), and plan maps an error to `FrameKind::Unknown`. Coding types 000, 100 and 101, full_pel_forward_vector 1 and forward_f_code 110 each open and refuse per sample in five containers (mpeg2_session.rs:1276). M18 is killed. |
| S3, the orphan slice untested | Closed | headers.rs `a_slice_with_no_picture_header_before_it_refuses_the_stream` covers both streams, and codecs.md:2640-2645 gives the line. |
| N1, codecs.md:2659 at 119 columns | Closed | Rewrapped (codecs.md:2686-2690). A new ragged line is N2 below. |
| N2, the stored structure error unpinned | Closed | mpeg2_session.rs:1507, the MP4 first field then header test. M23, which is X6, is killed by it. |
| N3, a reserved structure awaits a second field | Closed | `is_field` (headers.rs:40-42) and `a_reserved_picture_structure_awaits_no_second_field`. M12 and M13 in the implementer's list are the guards. |

## The implementer's points, checked

- **`FrameKind::Unknown` as a reference with no named references.** Sound for pixels. I found no plan that decodes a frame whose real reference was an unknown picture.
  - Unknown is a reference, so `decode_to` never skips it (session.rs:504). It names no reference, so its decode always reaches the picture layer. `picture_structure` and `decode` both run `parse_picture_header` first (picture.rs:508-520), so an Unknown picture always refuses, and the state is dropped because it is a reference.
  - No state can move past an Unknown position. Every later decode that starts at a random access point before it passes through it and is refused. That holds even for a frame whose planned references do not include the unknown picture, such as the B-frames after the second reference past it.
  - Probe RV1 puts a reserved coding type at each coded position of I0 P3 B1 B2 P6 B4 B5, then a new closed group I. Every sample decodes with its own value or is refused, never anything else.
    - Replace P3: samples 1 to 6 are refused.
    - Replace B1, which was really a B-frame: B1, B2, B4, B5 and P6 are refused, and P3, coded before it, decodes. This is conservative but it is the ruling.
    - Replace B2: B1 and P3 decode, and B2, B4, B5 and P6 are refused.
    - Replace P6: B4, B5 and P6 are refused.
    - Replace B4: B4 and B5 are refused, and P6, coded before it, decodes.
    - In every case the next group's I decodes.
  - Mutant R2 makes Unknown a non-reference, so a later P-frame would predict past it. It is killed by `an_unreadable_picture_is_its_own_refused_sample`.
- **The order check's guess.** Sound for a valid table. A real B-frame is output as it is decoded, so the table shows it next, and the guess takes it for a B. A real reference with a held predecessor makes the table show the held one next, so the guess takes it for a reference. The guess differs only for the first reference of the stream when the table shows it next, and then both readings give one order. The check feeds no decode, so a wrong guess could refuse a stream but never change a pixel. M20 and R4 are killed.
- **A header too short for temporal_reference, given the position after the previous picture's.** Not acceptable as built. It refuses whole streams in common IBBP layouts, at EOF and mid-stream (S1).
- **A truncation inside the slices keeps `Truncated` mid-stream.** Against the ruling and against codecs.md:2627 (S2).
- **picture_coding_type 000 named "reserved".** Table 6-12 (H.262 line 3163 on) says 000 is Forbidden, 100 "Shall not be used" and 101 to 111 Reserved. The name is wrong for 000. The LLD's own sentence (codecs.md:2612-2614) gets the table right (N1).
- **`named`'s order of checks.** Correct for the cases it lists. The header is read first, so a header that cannot be read is named before anything else. One unit is a header with no extension. A failing structure read is a cut extension. No slice code is no slice. Swapping the second and third checks (R3) is killed. Two cases come out true but not as the clearest name:
  - A quant matrix extension cut by the next sample is named "a picture with no slice" (RV5, N3).
  - "a picture with no slice" duplicates the picture layer's own "a picture with no slice, which 6.2.3.7's picture_data forbids" (S2).
- **Unknown never a random access point, with no killing test.** It is observable, so the test is owed (S3). Mutant R1 makes an Unknown after a sequence header a random access point and survives. Probe RV2 runs a sequence header and group, an I-frame whose coding type is reserved, a P-frame, then a new sequence. As built, samples 0 and 1 are refused with "a sample with no random access point before it whose matrices are known, plan item 1". Under R1 both are refused with "a reserved picture_coding_type".

## New findings

### Smell

**S1. A picture header too short for temporal_reference still refuses the whole stream in ordinary IBBP layouts, at EOF and mid-stream.** headers.rs:591-595, with docs at headers.rs:227-232 and codecs.md:2616-2618.
- The stand-in position, the previous picture's temporal_reference plus one, can be a position another picture of the group already holds. It can also be one that 6.1.1.11's order cannot give to a picture of any kind.
- (a) Collision. Coded I0 P3 B1 B2 followed by `00 00 01 00 00`, at EOF or before a new sequence: the stand-in is 2 + 1 = 3, which is P3's. `demux` refuses the whole stream with `DuplicatePresentationTime { pts: 3 }` (table.rs:107) in the elementary stream, the program stream and bare PES, the three containers whose order comes from the splitter (probes RV3 and RV6 A). The transport stream and MP4 carry their own times and open.
  - A cut after the last B-frame before a later-displayed reference is the usual case in IBBP, so the window is the first byte after any such picture start code.
- (b) Impossible order. Coded I0 P3, the short header, then B1 B2 and a new sequence: the stand-in is 4. That puts the unknown picture after P3 in display, though it is coded before B1. Taken as a B-frame, it would show before B1. Taken as a reference, it would show P3 before B1. So `open` refuses with "a presentation order other than the frame re-ordering of 6.1.1.11" in the elementary stream, the program stream and bare PES (RV6 B).
- The implementer's tests miss both because the only short-header cut follows a lone I0 (headers.rs `a_picture_cut_inside_its_headers_is_a_final_access_unit`). There, 0 + 1 = 1 collides with nothing.
- The ruling says a cut inside the last unit becomes a final sample, and that only a stream with no readable sequence header or no picture start code refuses at open. codecs.md:2616 says "the splitter never fails on it and never drops it", which is true of the splitter alone, but the stream still does not open. Nothing in "What still refuses the stream" (codecs.md:2640) mentions it.
- Rule for the fix: the stand-in display position must be one that no other picture of its group holds and that the order check accepts for an Unknown frame, at EOF and mid-stream. The test should cut after a B-frame and after a reference in an I P B B stream, in the three containers that take the splitter's order.

**S2. A slice cut by the next sample's start code is still `Truncated` mid-stream, and one defect gets two names depending on where the sample boundary falls.** session.rs:690-711 and codecs.md:2626-2628.
- (a) Probe RV4 cuts 1, 2 or 3 bytes off a P picture's slice, followed by a new sequence. Decoding that sample returns `Truncated { "MPEG-2 video" }`, "the MPEG-2 video ends early", although the stream goes on and the next sample decodes. The ruling says `Truncated` is used only at the end of the stream. codecs.md:2627 says "`Truncated { "MPEG-2 video" }` names only a picture that the end of the stream cuts", which this case contradicts. session.rs:688 does admit it ("A truncation inside the slices keeps its name"), so the code comment and the LLD disagree.
- (b) The same defects give other names when the next start code lies inside the sample, as when a sequence_end_code follows the picture in one sample (RV7).
  - The cut slice is then "a start code prefix where VLC data was expected" (vlc.rs:80).
  - The picture with no slice is "a picture with no slice, which 6.2.3.7's picture_data forbids" (picture.rs:776).
  - `named` gives "a picture with no slice" (session.rs:708) for the same defect at a sample boundary.
  - A caller matching on the reason sees two strings for one 6.2.3.7 violation.
- Scenario: a transport stream with one lost packet inside a slice shows a truncation for a mid-stream frame, as in pass 4's S1(b).
- Rule for the fix: a defect's name must not depend on whether the next start code falls inside the sample or just past it. Mid-stream, a cut slice gets the name the picture layer gives when it sees the start code, and the no-slice case reuses picture.rs:776's string.

**S3. "Unknown is never a random access point" is observable and untested, and the refusal it gives an unknown first frame names the plan, not the picture.** session.rs:1077-1080.
- Mutant R1 counts an Unknown frame after a sequence header or group as a random access point and survives every test.
- RV2 shows the difference. When the stream's first I-frame has a reserved coding type, that sample and the P-frame after it are refused with "a sample with no random access point before it whose matrices are known, plan item 1", not with "a reserved picture_coding_type".
- The behaviour follows the lead's ruling, "neither a random access point nor a usable reference". The ruling also says the picture "is refused by name at decode", and here the sample's own defect is never named.
- A test must pin whichever name the lead wants for an unknown frame that no random access point precedes. As built, nothing stops a later change from flipping it.

### Nit

**N1.** picture.rs:1324 names picture_coding_type 000 "a reserved picture_coding_type", where Table 6-12 says Forbidden. The new test at mpeg2_session.rs:1265 says "000, which Table 6-12 marks forbidden" and then pins the "reserved" name for it. A separate name for 000, or "a forbidden or reserved picture_coding_type", would match the table.

**N2.** codecs.md:2636 is a ragged 47-column line ("picture layer's own name, such as "a reserved") inside a paragraph wrapped at about 72.

**N3.** A quant matrix extension that the next sample's start code cuts mid-download is named "a picture with no slice" (RV5). That is true, but the cut extension is the cause.

**N4.** The `named` mapping in `header_downloads` (session.rs:610-612) has no killing test. Mutant R5 removes it and survives. Either test a B-frame whose headers are refused mid-stream on the header-only path, or drop the mapping if that path cannot reach a `Truncated`.

**N5.** The doc comment at mpeg2_session.rs:1262 says the names cover "what 6.2.3 and 6.3.10 forbid". Table 6-12, full_pel_forward_vector and forward_f_code are all 6.3.9 (H.262 lines 3119-3216), which the list below it cites correctly.

No em-dash and no prose semicolon in the added lines.

## Mutations

Each ran through the implementer's runner, copied and pointed at the private copy and its own target, over `--lib mpeg2::`, `--test mpeg2_session` and `--test mpeg2_refuse`. Each file was restored from a saved copy and compared byte for byte. Every restore matched.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| M1 | drop `same_parity` from the second-field test | Killed | headers field-parity test, session same-parity test |
| M7 | EOF closes only a picture with a coding extension | Killed | headers cut and 6.3.1 tests, session EOF and 6.3.1 tests |
| M17 | short-header stand-in temporal_reference 0 | Killed | headers `a_picture_cut_inside_its_headers_is_a_final_access_unit` |
| M18 | `picture_coding_type` back to `?` at open | Killed | three session tests |
| M19 | a group's Unknown first frame refused | Killed | `an_unreadable_picture_is_its_own_refused_sample` |
| M20 | Unknown always a reference in the order check | Killed | `an_unknown_frame_the_table_shows_next_is_ordered_as_a_b_frame` |
| M22 | `decode_coded_frame` drops `named` | Killed | `an_unreadable_picture_is_its_own_refused_sample` |
| M23 | an `Err` structure decoded as `Frame` (X6) | Killed | the MP4 first-field test |
| R1 | Unknown counted as a random access point | **Survived** | none (S3) |
| R2 | Unknown not a reference | Killed | `an_unreadable_picture_is_its_own_refused_sample` |
| R3 | `named` checks the structure before the unit count | Killed | `an_unreadable_picture_is_its_own_refused_sample` |
| R4 | Unknown always a B-frame in the order check | Killed | EOF test and unreadable test |
| R5 | `header_downloads` drops `named` | **Survived** | none (N4) |
| R6 | Unknown leaves the group's pending flag for the next I-frame | Survived, benign | Every B-frame it could change is either decoded through the unknown picture and refused, or planned without a forward reference after a sequence header I-frame, which the picture layer refuses if the B-frame predicts forward. No wrong pixel follows. |

Scratch probes, which print and assert nothing:
- RV1: an Unknown at each coded position of the 6.1.1.11 pattern.
- RV2: an Unknown first frame.
- RV3 and RV6: short-header collisions and the impossible order.
- RV4: a cut slice mid-stream.
- RV5: a cut quant matrix extension mid-stream.
- RV7: final pictures followed by a sequence_end_code in the same sample.

## Counts

Defects 0, Smells 3, Nits 5.
