# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 11

## Tree

- **`git write-tree` in `/private/tmp/ocelli-s48-f242-s6` gives d03d4c81a0e431a8b85e825d5a11f5f2a30bcdec, the same tree pass 10 reviewed.** GLM's fix round is not staged. It is unstaged in the working tree, in exactly four files, and `git diff --stat` shows nothing else unstaged anywhere.
- So `git diff d03d4c81 <tree>` is empty. I reviewed `git diff` of the working tree against the index, which is d03d4c81 plus the fix round. That is 4 files, +545 and -198.
- I did not stage anything, because this report is my only write. The reviewed content is identified by its blob hashes from `git hash-object`:

  | File | Blob |
  |---|---|
  | crates/ocelli-codec/src/video/mpeg2/headers.rs | 6528486e29402b5ae7b6d89145ae4a7f3699d1f0 |
  | crates/ocelli-codec/src/video/mpeg2/session.rs | b0d7896d3a5ff059482519c1d0a6030a17d48296 |
  | crates/ocelli-codec/tests/mpeg2_session.rs | 47d3ce7c8c05b7c64c416a64b7186cf510302457 |
  | docs/lld/codecs.md | b9ccf5496c0a2daad8568ac8aaf9e206efe5f8fc |

- **The lead has to stage these four files before the commit, and should check that the staged blobs match these hashes.**
- How I ran everything:
  - Every command ran on a private copy: `git archive d03d4c81` with the four working-tree files copied over it, under `scratchpad/review-f242-s6-p11/src`, with its own CARGO_TARGET_DIR.
  - At the end the four files in the copy matched the worktree byte for byte (`cmp`), and `git write-tree` still gave d03d4c81.
  - Then I deleted the copy and its target, and nothing else.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 566 passed, 0 failed, summed over every binary, including the 2 new unit tests in session.rs |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean, with no probe file in the copy, so it covers the new `session::tests` module |
| `cargo fmt --all -- --check` | 0 | clean |
| probe file `tests/review_probe_p11.rs`, every shape in ES, PS and bare PES, at end of stream and with a next group, each decoded forward and then in reverse order, `--nocapture` | 0 | prints only. Deleted before the final test and clippy runs. |
| my mutation runner, 15 mutations, `--lib --test mpeg2_session --test mpeg2_refuse --no-fail-fast` | 0 | all 15 killed, see Mutations |

## Pass 10 findings

| Finding | Ruling | Status | Evidence |
|---|---|---|---|
| D1, a headed group's first I shown one index early | 1 | **Closed** | headers.rs:633 is now `start = lowest.unwrap_or(0).saturating_sub(stand_ins)` with no headed branch. The `headed` vector and its parameter are gone. Since `stand_ins >= 1`, `start < lowest`, so `start` is never a known count and `lowest_open == Some(start)`, which marks every known frame of the group. W1, W2, W8 and W9 now refuse every known frame by the position name in all three containers. The new session test `a_stand_in_before_a_known_reference_refuses_every_known_frame` covers them with the W1c control. M1, the restored headed branch, is killed by that test and 4 others. |
| D1 note, W10 `I0 P3 X B1 B2` | 1 | **Closed** | The committed case now asserts four position refusals and X's cut. A control without X decodes 60, 90, 95 and 80 at their own indices. |
| S1, public record-size constants | 2 | **Closed** | `FRAME_RECORD_BYTES` and `PICTURE_RECORD_BYTES` are deleted. The two exact-heap tests are in `session.rs`'s `#[cfg(test)] mod tests` and use `size_of::<CodedFrame>()` and `size_of::<CodedPicture>()` directly. codecs.md says where they are. M13 and M14 kill both unit tests. |
| N1, the parse_sample comment | 3 | **Closed** | session.rs:964-966 now says the stream is refused at open. |
| N2, the cap boundary | 4 | **Closed** | `the_picture_cap_s_boundary_is_two_pictures_a_sample`: an MP4 sample of two I fields opens and decodes 90 and 100 by field, and a sample of three frame pictures is refused by "a sample with more pictures than one frame". Pass 10's M14 (`> 3`) is my M11 and is now killed by this test. `> 1` is killed by 8 tests. |

## The scope of the blunt rule

How marking is scoped:
- Marking runs over one contiguous run of equal `order.0` (headers.rs:585-590).
- It writes only `unknown[from..to]`.
- A stand-in keeps its own group's `order.0`.

Why no leak forward:
- A stand-in only adds one unit to its own group's count, wherever it truly sits inside that group.
- So the display index of every frame in a later group stays exact.

Why no leak backward:
- Nothing writes outside `from..to`.

The probes confirm both directions, and so do mutations M7 (the whole stream treated as one group) and M8 (the next group's first unit marked), both killed:
- E1: a clean group, then a stand-in group at the end. The clean group shows `Ok`.
- E2c: a clean group follows two stand-in groups. It decodes.
- L3: a clean group, then an open group whose I is X. The clean group stays `Ok`.

A frame of the next group can be refused, but only through the reference chain and never through the mark:
- This happens to an open group's leading B-frames whose forward reference is the stand-in group's last reference, or is decoded through X. See L1, L2 and L4.
- They are refused by X's own name. Correctly decodable frames are over-refused here, which is safe.
- The next group's I and P frames decode.

## The pixel and index hunt

How to read the table:
- Probes print and assert nothing. Luma values are distinct per picture.
- POS means "a frame whose display position an unreadable picture header leaves unknown". XCUT means "a picture header that a start code cuts short". XTRUNC means `Truncated`.
- Each shape ran in ES, PS and bare PES. **All three containers gave identical results in every row, and so did reverse-order decoding.**
- No refusal changed `out`.
- With a next group appended, its I decoded `Ok(70)` in every row.

| Probe | Shape, coded order | Result by display index | Verdict |
|---|---|---|---|
| P8 | headed I0 P3 B1 X, B2 lost | POS POS POS, X XTRUNC at end or XCUT | correct, stricter than pass 10 by ruling 1 |
| P1 | unheaded I2 X B1 P5 B3, and with B4 | every known frame POS, X XCUT | correct |
| P6 | no group header, X P3 B1 B2 I6 B4 B5 P9 B7 | 8 POS, X XCUT | correct |
| P7 | MP4 I0 X B1, presentations [0,2,1], [1,2,0], [0,1,2] | I0 Ok(60), X and B1 XCUT | correct, B1 never decodes past X |
| Q3 | headed I0 X B1023 P3 B1 B2 | 5 POS, X XCUT | correct |
| Q4 | headed I1 X P3 B2 | 3 POS, X XCUT | correct |
| W1c | headed I0 B1023 P3 B1 B2 | Ok(9) Ok(10) Ok(20) Ok(25) Ok(30) | correct, no stand-in, so every index is kept |
| W1 | headed I0 X P3 B1 B2 | 4 POS, X XCUT | **correct, pass 10 D1 closed** |
| W2 | headed I0 X X P3 B1 B2 | 4 POS, 2 XCUT | **correct** |
| W8c | headed I0 B1023 I1 I2 | Ok(9) Ok(10) Ok(20) Ok(30) | correct |
| W8 | headed I0 X I1 I2 | 3 POS, X XCUT | **correct** |
| W9 | headed I0 X X I1 I2 | 3 POS, 2 XCUT | **correct** |
| W3, W11 | unheaded I0 X P3 B1 B2, I0 X I1 I2 | every known frame POS | correct |
| W4, W5 | headed and unheaded I1022 X P1 B1023 B0 | 4 POS, X XCUT | correct |
| W6 | headed I1023 P2 B0 B1 X | 4 POS, X XTRUNC or XCUT | correct |
| W7 | headed I0 P3 B1023 B1 X | refused at open, "a presentation order other than the frame re-ordering of 6.1.1.11" | correct, by name |
| W10 | headed I0 P3 X B1 B2 | 4 POS, X XCUT | correct, as the committed test now pins |
| **E1** new | clean [I0 P3 B1 B2], then headed [I0 P3 X B1] ending the stream | Ok(10) Ok(20) Ok(30) Ok(40), then 3 POS, X XCUT | correct |
| E1b | clean, then headed [I0 X], X the last bytes | 4 Ok, POS, XTRUNC | correct |
| E1c | clean, then a group holding only X | 4 Ok, XTRUNC | correct |
| E1d | clean, then [I0 P3 B1 X], X cut to `00 00 01 00` | 4 Ok, 3 POS, XTRUNC | correct |
| **E2** new | [I0 X P3 B1 B2] [I0 P3 B1 X], two stand-in groups in a row | 4 POS, XCUT, 3 POS, XCUT or XTRUNC | correct, each group marked alone |
| E2b | [I0 P3 B1 B2 X] [X I1 I2] [I0 I1] | 4 POS, XCUT, 2 POS, XCUT, Ok(90) Ok(95) | correct, the clean third group keeps its indices |
| E2c | unheaded [I0 X P3], then headed [I0 X P3 B1 B2] | 2 POS, XCUT, 4 POS, XCUT | correct |
| L1 | [I0 P3 B1 B2 X], then open [I2 B0 forward-copy, B1 backward-copy, P3] | group A 4 POS and XCUT, B0 and B1 XCUT, Ok(100) Ok(110) | correct. The leading B-frames are refused through X and never copy P3's 40. |
| L2 | [I0 X P3 B1 B2], then the same open group | the same | correct |
| L2c | the control, with no X | 4 Ok, B0 Ok(40), B1 Ok(100), Ok(100) Ok(110) | correct |
| L3 | clean, then open [X B0 B1 P5 B3 B4], the I lost | 4 Ok, 5 POS, XCUT | correct, no backward leak |
| L4 | unheaded [I0 P3 X], then open [I1 B0 forward-copy] | 2 POS, XCUT, B0 XCUT, Ok(100) | correct |

**The pixel question.** No plan in any probe decoded a frame from an unreadable reference.

In MP4 and the transport stream, an unknown frame is planned as `Unknown`, a reference. Every frame planned through it reaches X's decode and is refused.

In the splitter containers, a stand-in is placed past its group's highest known count, so the 6.1.1.11 order check never reads it as B-only:
- If X is coded after the group's last reference R, R is still held when X decodes.
- So a B reading would output X before R, against X's place past R.
- Every passing reading therefore takes X as a reference, and `UnknownB` cannot arise for a stand-in.
- L1, L2 and L4 show the result: the open next group's leading B-frames are refused, never copied from the reference before X.

`UnknownB` stays possible only for a frame whose temporal_reference the splitter read but the picture layer refused. That is outside this diff, and its order is the stream's own.

**Casts and arithmetic.** The diff adds no `as` cast. The new code:
- `saturating_sub(stand_ins)` on i64. The counts are bounded by `close`'s unwrap, and `stand_ins` is at least 1.
- `highest.saturating_add(1)`, unchanged.
- The unit test's `4 * (samples.len() - 1)`, on a 3-element array.

## New findings

### Defect

None.

### Smell

None.

### Nit

**N1. The `access_units` doc still describes the placement that pass 7 removed, and an anchor that this round removes.** See headers.rs:235-239.
- It says: "A header too short for its temporal_reference takes the display count its group leaves open when that place is unique, which only a group of pictures header anchors, 6.3.9, and otherwise a count past every real count of its group".
- `place_stand_ins` (headers.rs:558-579) says the reverse: a stand-in never takes an open value, and the zero anchor is never trusted while a group holds a stand-in.
- This text was in d03d4c81 too, and pass 10 missed it.
- Failure scenario: a later slice author reads the public entry point's doc, restores gap filling for the "unique" case, and brings back pass 7's one-index-late shift.

**N2. The doc of `a_headed_group_whose_counts_wrap_below_zero_refuses_every_known_frame` describes the deleted headed branch.** See tests/mpeg2_session.rs:1758-1760.
- It says: "6.3.9 anchors a headed group at zero only while no count of the group sits below it, so the marking reaches below the stand-in".
- That condition no longer exists.
- Two other phrases name a branch that is gone: "always takes the unplaced branch" at :2838, and "The unplaced fill" at :2873 and :2936. They are less wrong, because X is still placed past the group's highest count.

**N3. The open-value machinery in `place_stand_ins` is now vestigial.** See headers.rs:634-645.
- With `start = lowest - stand_ins` and `stand_ins >= 1`, `start` is never a known count, so `lowest_open` is always `Some(start)`.
- The flag therefore reduces to "this unit is a known frame".
- The `open` closure, its `binary_search` and the `> open` comparison still read as though they choose a subset.
- Nothing is wrong today, and M2, M5 and M6 show the tests pin the full marking.
- `*flag = unit.order.1 <= highest`, or a flag saved from `count != STAND_IN` before placement, would say what the rule is. The lead may prefer to keep the current form.

## Mutations

How I ran them:
- Each mutation is one exact replacement with the pattern count asserted to be 1. M1 is a splice instead: d03d4c81's headers.rs code up to `mod tests`, then the new unit tests.
- Each run is `cargo test -p ocelli-codec --lib --test mpeg2_session --test mpeg2_refuse --no-fail-fast`.
- After each run the file is restored from the saved original, its mtime touched, and its content asserted equal.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| M1 | **the deleted headed branch restored**, d03d4c81's `headed` code | Killed | 5 tests, including `a_stand_in_before_a_known_reference_refuses_every_known_frame` and both headers unit tests |
| M2 | `saturating_sub(stand_ins)` to `saturating_sub(stand_ins - 1)` | Killed | 9 tests |
| M3 | `start = lowest` | Killed | 9 tests |
| M4 | `start = 0`, the anchor always trusted | Killed | 7 tests |
| M5 | flag `> open` to `> open + 1` | Killed | 9 tests |
| M6 | flag `<= highest` to `< highest` | Killed | 9 tests |
| M7 | the group run never ends, so the whole stream is one group, a forward and backward leak | Killed | 6 tests |
| M8 | a stand-in group also marks the next group's first unit | Killed | 5 tests, those that append a next group |
| M9 | `decode_to` ignores `position_unknown` | Killed | 8 tests |
| M10 | `BarePes` dropped from the marked containers | Killed | 7 tests |
| M11 | cap `> 2` to `> 3`, pass 10's M14 | Killed | `the_picture_cap_s_boundary_is_two_pictures_a_sample` |
| M12 | cap `> 2` to `> 1` | Killed | 8 tests |
| M13 | `retained_bytes` pictures term measured as `CodedFrame` | Killed | both session unit tests and the 167-picture test |
| M14 | `retained_bytes` headers term dropped | Killed | both session unit tests |
| M15 | stand-ins start at `highest - 1`, colliding with a known count | Killed | 11 tests |

## Counts

Defects 0, Smells 0, Nits 3.

## Verdict

**Clean.** Zero defects and zero smells.
- Ruling 1's blunt rule refuses every known frame of a group that holds a stand-in, and only that group's.
- Every earlier probe and both new shapes, a stand-in in the last group and two stand-in groups in a row, are correct or refused by name in ES, PS and bare PES.
- No plan decodes a frame from an unreadable reference.

The three nits are prose and an optional simplification, and none blocks closing slice 6.

**One process point before the close.** The fix round is unstaged, and the staged tree is still pass 10's d03d4c81. The commit must carry the four blobs listed under Tree.
