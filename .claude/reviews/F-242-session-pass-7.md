# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 7

## Tree

- Reviewed: staged tree 6cd48312dda8914d53b129ddfb99a081e8602ff9, against pass 6's tree 9907e5a0.
- Scope: `git diff 9907e5a0 6cd48312 -- crates/ocelli-codec docs/lld/codecs.md`. docs/lld/corpus.md and scripts/ are out of scope.
- Every command ran on a private `git archive 6cd48312` copy under `scratchpad/review-f242-s6-p7/src`, with its own CARGO_TARGET_DIR `scratchpad/review-f242-s6-p7/target`. The worktree was not touched. The copy, the target, the probe file and the copied runner were deleted afterwards, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 553 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |
| the implementer's `run_mutations.py`, copied, with W, S and the target pointed at the private copy | 0 | M38 to M51 all re-run by name, plus R7 to R12 |
| scratch probe file `tests/review_probe_p7.rs`, P1 to P7, `--nocapture` | 0 | prints only and asserts nothing. Deleted with the copy. |

## Pass 6 findings

| Finding | Status | Evidence |
|---|---|---|
| D1, MP4 picture completed from the next sample's bytes | Closed | `SAMPLE_END` (session.rs:788) sits between every two samples, and `picture_bytes` (session.rs:799) appends only the 4 bytes after a range, and only when they are a non-slice start code. M38 is killed by `an_mp4_sample_never_reads_the_next_samples_bytes`. Probe P4 shows that an MP4 sample ending in a dangling `00 00 01`, or in its own B7, still decodes its whole picture. |
| S1, three cuts refused at open | Closed | (a) `bits.bits(4).ok()` gives no extension for a bare B5, and M51 is killed. (b) and (c) are now per-sample faults, named "a group of pictures header cut short" or "a sequence header cut short", and M47 to M50 are killed. The LLD's stream refusals now say "a first sequence header". |
| S2, the stand-in shifts the known frames after it | Closed for headed groups. **Open for group 0 when it has no group header (new D1).** | `place_stand_ins` fills the single open place, or flags every known frame above the lowest possible place. |
| N1, ragged line at headers.rs:236 | Closed. A new ragged line is N1 below. | |
| N2, bound wording | Partly closed. See N2 below. | "rises at most 511" is fixed, and the table-limit citation is gone. |
| N3, STAND_IN_BASE untested | Closed | `an_unplaced_short_header_lies_past_every_real_count` runs 1100 counts through the wrap. M39 is killed. |

## The three departures

### 1. SAMPLE_END between samples: accepted

- **Confusion with a real sequence_end_code.** Nothing can confuse the two, because nothing gives B7 any meaning.
  - The splitter ignores B7 (headers.rs `_ => {}`), and so does `parse_sample`.
  - The picture layer only ends a picture at it (picture.rs:807, the same arm as 00, B3, B4 and B8).
  - A real B7 inside a sample stays inside that sample's last picture range, because ranges run to the next picture prefix or to the sample's end. A picture that has one then sees `.. B7 | B7`. The first B7 ends the slices, and nothing after it is read.
  - Probe P5, two concatenated sequences with real B7s in an ES, decodes all four samples.
- **Semantics.** H.262 6.3.2 says B7 "terminates a video sequence", and the 6.2.2 grammar puts a sequence_header after it. Nothing in the splitter, the plan or the decode loop acts on that:
  - no state reset
  - no demand for a new sequence header
  - no matrix reset, which `plan` does only at a readable B3
  - no refusal of the next sample
- **The re-split.** B7 is not a `starts_unit` code. It only falls into the preceding access unit, so the unit count and order are unchanged.
  - `coding_due`, `pending` and second-field pairing reach the same decisions with B7 between the samples, because the next sample never begins with an extension.
  - The `unknown.len() != frames.len()` guard catches any drift.
- **MP4 samples that span a group.** A sample holding a group header and its I-frame is unaffected. A field pair split across two MP4 samples now ends at B7 instead of at the next picture code, and the picture layer treats the two alike.
- **Memory.** It is `4 * (n - 1)` extra bytes. The arithmetic is checked, the allocation is fallible, and `samples.len() - 1` is safe after the `is_empty` guard. Every sample holds at least a 4-byte picture start code, so the stream at most doubles.
- **The slice exclusion in `picture_bytes`.** It is dead code. A range only ever ends at a picture prefix of its own sample, at SAMPLE_END or at the end of the stream. R9 removes the exclusion and survives as an equivalent mutant. It is harmless as a guard.

### 2. An unreadable repeat sequence header blocks random access: accepted

- 6.3.11 resets both matrices at a sequence_header_code and loads them from that header's load flags. A cut header's flags are unknown, so every matrix after it is unknown until the next readable B3.
  - A group-headed I-frame in between therefore has unknown matrices, so `!unread_header` in `is_start` is required. M48 is killed.
- When the cut header in fact carried no matrix change, the refusal is over-conservative, but the session cannot know that. It refuses and never guesses, so the refusal is correct.
- I checked that the fault cannot be bypassed:
  - The check sits at the top of the decode loop, before the skip of non-reference B-frames (session.rs, `if let Some(fault) = frame.fault`).
  - Probe P3 puts the cut header on a B-frame. That is a case `plan` accepts, because `after_header` is cleared on `Some(Err)`.
    - The B-frame and the B-frame after it are refused with the fault, in ES, MP4 and TS.
    - P3, coded before the fault, decodes as 80.
    - P6 and B4 after it are refused.
    - The next readable sequence decodes as 70.
  - A resumed state reaches the faulted position and is refused there too.

### 3. Stand-ins filled in coded order: the swap is possible but harmless. The fill rule has a different hole (D1).

- **The swap.** Coded I0 X1 X2 P3 can truly be I0 P2 B1 P3. 6.1.1.11 allows this: B1 lies between I0 and P2 and is coded after P2. So X1 is truly 2 and X2 is truly 1, and coded order assigns them 1 and 2.
- **Why the swap shows no pixels.** A stand-in is by construction a header too short for its 10-bit temporal_reference, so it is also too short for picture_coding_type. Its kind is always Unknown or UnknownB, and `decode_to` of it is always refused by the picture layer.
  - Probe P2 refuses indices 1, 2 and 3 and decodes 0 and 4.
- **Why the known frames still sit correctly.** In the placed case, a known frame's rank in the table depends only on how many open values lie below it, not on which stand-in holds which value.
  - `order_readings` ignores the positions of unknown frames, so placement cannot change an UnknownB reading.
- So the swap is not a Defect under the governing rule. The LLD and the unit test still state coded order as "the values they display at", which is S2.
- **Coded order for B-frames.** B-frames between the same two references do display in coded order: 6.1.1.11 outputs a B-frame as it is decoded. A reference and a B-frame that are both stand-ins can swap.

## Also checked

- **`place_stand_ins` after a group header.** It is sound, and the argument rests on 6.1.1.11.
  - 6.3.9 anchors the first displayed frame of a headed group at 0.
  - The samples present are a prefix of coded order, because truncation or a splice removes a suffix. So the display values present are `[0, g - 1]` plus at most the one reference R that is coded before g and displayed after it.
  - So the known counts can only have a gap below `length` when that gap is a stand-in. A stand-in truly above `length - 1` is R, which lies above every known count.
  - The flagging rule with `start = 0` is right, because a stand-in's true value is at least the lowest value no known frame holds.
- **`place_stand_ins` without a group header.** It is not sound. See D1.
  - The unplaced branch's `start = lowest - stand_ins` gives `lowest_open < lowest`, so every known frame of the group is flagged. That is conservative and correct, and R11 is killed.
- **`order_readings`.**
  - In the forward pass, each layer holds readings deduplicated by `(held, matched)`. Merging every held unknown frame into `usize::MAX` is sound, because its output checks nothing.
  - The backward pass marks `feasible[i][choice]` only when that choice reaches a live reading of the next layer. Each reading in a layer is reachable from the start by construction.
  - `UnknownB = as_b && !as_reference`. R10 drops `!as_reference` and is killed.
  - Given a table whose known-frame order is true, a true reference always has a passing reading. So "only B" implies the frame is truly not a reference.
- **Can an UnknownB become a reference?** No.
  - `plan` updates `older` and `newer` only when `kind.is_reference()`, which is false for UnknownB.
  - `needed` uses the non-reference branch.
  - An UnknownB that carries a quant matrix extension is not skipped. It reaches `header_downloads`, which refuses on its unreadable header and drops the state.
- **The ES, PS and bare PES re-split.**
  - It is the same algorithm over the same bytes plus non-semantic B7s, so the flags line up with the coded positions of `frames`.
  - It does repeat the demuxer's own split, and that bears on the allocation claim (N3).
- **MP4 and TS.**
  - TS takes one PTS per access unit, the first access unit commencing in its PES packet (2.4.3.7). `timestamps` refuses any unit without one, `MissingTimestamp`, and interpolates nothing.
  - MP4 takes its composition times from the container. F-241 sorts by the key `(0, pts)` (table.rs:90-118).
  - So display order there does not depend on the stand-in, and flagging nothing is right for the index. S1 covers what UnknownB adds there.
- **`as` casts.** There is no `as` cast in the added lines. The new integer conversions are `i64::try_from`, `usize::try_from`, `checked_add` and `saturating_*`.
- **Prose.** There is no em-dash and no prose semicolon in the added lines.

## New findings

### Defect

**D1. When group 0 has no group of pictures header, `place_stand_ins` trusts the known span. A lost frame can fake a gap there, so known frames decode at the wrong frame index without refusal.** The rule is at headers.rs:610, `(highest - lowest + 1 == length).then_some((lowest, highest))`. The claim it breaks is at session.rs:96-101, "a frame is shown at its own index or not at all".
- **Why the rule is wrong.** Without a group header, 6.3.9 puts no floor under the group's counts. A stand-in may be the lowest-displayed frame of the group.
  - A suffix lost to the end of the stream, or to a splice, can leave a gap inside `[lowest, highest]`. The span then equals `length`, and the stand-in is placed in that gap.
  - Every known frame between the stand-in's true value and the gap then sits one index early, and none of them is flagged.
- **Probe P1, ES, PS and bare PES alike.**
  - The stream is a sequence header with no group header, then coded I2 X B1 P5 B3. X is the short header of B0, and B4 is lost at the end of the stream. Every picture is intra and uniform, luma 20, 30, 40 and 60.
  - Known counts {1, 2, 3, 5}, length 5, and a span of 5 put X at 4.
  - True display is X B1 I2 B3 P5. The session shows:

    | Sample | Shows | True picture at that index |
    |---|---|---|
    | 0 | B1, luma 20 | X |
    | 1 | I2, luma 30 | B1 |
    | 2 | B3, luma 40 | I2 |
    | 3 | refused | B3 |
    | 4 | P5, luma 60 | P5 |

  - Each decode is `Ok`. With B4 present, the same stream is unplaced and every known frame is refused with the position name.
- **Probe P6, no leading B-frame needed.** The stream has no group headers at all and repeats a sequence header before each I-frame. That is a legal and common layout, since 6.1.1 makes the group header optional.
  - It is coded X P3 B1 B2 [B3] I6 B4 B5 P9 B7, where X is I0's short header and B8 is lost at the end of the stream.
  - Sample 5 decodes `Ok` as I6, luma 16, at true index 6. Sample 6 decodes `Ok` as B7, luma 17, at true index 7. Sample 7 refuses X, whose true index is 0.
- **Why the tests miss it.** No test reaches a placed group with no header. R8 turns that placement off and survives the whole suite.
- **Fix rule.**
  - A group with no group of pictures header takes the unplaced branch. It flags every known frame, which `start = lowest - stand_ins` already does.
  - Or it is placed only where 6.3.9 anchors a bound, which only a group header does.
  - Add a session test with P1's or P6's shape, in all three splitter containers, that asserts the position refusal on every known frame of the group.

### Smell

**S1. In MP4 and TS, UnknownB lets the container's order decide an unknown frame's references, and the order check cannot verify that order through an unknown frame.** The planning is at session.rs:1256 and session.rs:1448.
- Before this round, an unknown frame was always planned as a reference, so a wrong container order could at worst misplace an index. Now the table alone decides whether a later B-frame uses the unknown frame as its backward reference, or passes over it to the reference before it.
- Probe P7 is an MP4 of coded I0 X B1, where B1 is a backward-copy macroblock.
  - With B1 shown before I0, B1 decodes `Ok` as I0's pixels, 60.
  - With B1 shown after I0, B1 is refused.
- Both orders are 6.1.1.11-consistent for some kind of X. So a muxer that wrote the second stream's times onto the first stream's bytes would get B1 decoded from the wrong reference, with no refusal.
- For a conforming container this is sound. The rule should still be stated in the LLD: "an unknown frame's kind is inferred from the container's times and is only as good as they are". Otherwise, restrict UnknownB to the containers whose order comes from the stream's own temporal_reference.

**S2. The LLD and a unit test state that the short headers "take them in coded order" as "the values they display at", and 6.1.1.11 does not guarantee it.** See headers.rs at the `place_stand_ins` doc, codecs.md:2624-2627, and `a_short_header_takes_the_value_its_group_leaves_open` ("I0 X X P3", `vec![0, 1, 2, 3]`).
- Coded I0 X1 X2 P3 can truly be I0 P2 B1 P3, which swaps the two.
- There is no pixel consequence (departure 3). But the test locks in an unproven claim: R7, the reversed fill, is killed only by that assertion.
- The LLD should say that the stand-ins' own order among the open values is arbitrary, and that only the known frames' indices are claimed.

### Nit

**N1.** headers.rs:240 is now 102 characters, "picture is a sample of its own and never dropped. A reserved picture_structure is no field and". The rewrap left it ragged and long.

**N2.** headers.rs:45-50 says "rises at most 511 a picture ... so no stream this build addresses brings a real count near `i64::MIN`".
- The sentinel is approached from below, and a count can fall by 512 a picture.
- Reaching `i64::MIN` takes about 2^54 pictures, about 2^56 bytes. That is far past any real stream, but a 64-bit build can address it in principle.
- It should state the falling bound and the byte count.

**N3.** `open`'s doc still says "Nothing larger than the stream's own bytes is allocated here".
- The re-split `super::headers::split(&stream)` now collects a `Vec<Unit>` of 24 bytes for every unit of at least 4 bytes, plus the access units. That can be several times the stream, and the allocations are infallible.
- The demuxer already ran this same split, so either correct the sentence or carry the demuxer's flags in the table.

## Mutations

Each ran through the implementer's runner, copied and pointed at the private copy and its own target, over `--lib mpeg2::`, `--test mpeg2_session` and `--test mpeg2_refuse`. Every file was restored from a saved copy and compared byte for byte, and every restore matched.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| M38 | no SAMPLE_END | Killed | `an_mp4_sample_never_reads_the_next_samples_bytes` |
| M39 | unplaced count starts at 1024 | Killed | three headers tests |
| M40 | placement off | Killed | headers fill test, session keeps-every-index |
| M41 | flag every frame | Killed | headers marks test, session keeps-every-index |
| M42 | position refusal off | Killed | session keeps-every-index |
| M43 | re-split for every container | Killed | three MP4 tests |
| M44 | no B-frame reading | Killed | two session tests |
| M45 | no reference reading | Killed | three session tests |
| M46 | UnknownB off | Killed | two session tests |
| M47 | fault check off | Killed | both header-cut session tests |
| M48 | `!unread_header` dropped | Killed | `an_unreadable_repeat_sequence_header_holds_random_access_to_the_next` |
| M49 | group fault dropped | Killed | `a_header_cut_mid_stream_refuses_its_own_sample` |
| M50 | cut not renamed | Killed | both header-cut session tests |
| M51 | bare B5 refuses | Killed | two session tests |
| R7 | stand-ins filled in reverse coded order (the swap) | Killed | only `a_short_header_takes_the_value_its_group_leaves_open`, which asserts the unproven order (S2). No session test changes, as expected, since stand-ins are always refused. |
| R8 | placement off for a group with no group header | **Survived** | none (D1) |
| R9 | `picture_bytes` slice exclusion off | Survived, equivalent | A range never ends before a slice code. |
| R10 | UnknownB when B is merely feasible | Killed | `an_unreadable_picture_is_its_own_refused_sample` |
| R11 | unheaded flag start is `lowest` | Killed | headers marks test |
| R12 | cut group flags give no leading cut | Survived, benign | The leading B-frames are refused through the faulted I-frame either way. |

Scratch probes, which print and assert nothing:
- P1: an unheaded I2 X B1 P5 B3 truncated at the end of the stream, in ES, PS and PES, and the same stream with B4 present.
- P2: I0 X X P3, the stand-in swap.
- P3: a cut repeat sequence header on a B-frame, in ES, MP4 and TS.
- P4: MP4 samples ending in a dangling prefix and in their own B7.
- P5: two concatenated sequences with real sequence_end_codes.
- P6: a stream with no group headers and repeat sequence headers, X as I0, truncated.
- P7: MP4 container order deciding UnknownB.

## Counts

Defects 1, Smells 2, Nits 3.
