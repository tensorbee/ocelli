# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 10

## Tree

- Reviewed: staged tree d03d4c81a0e431a8b85e825d5a11f5f2a30bcdec (`git write-tree` in `/private/tmp/ocelli-s48-f242-s6`), against pass 9's tree 5e7ac9c3.
- Scope: `git diff 5e7ac9c3 d03d4c81 -- crates/ocelli-codec docs/lld/codecs.md`. That is 4 files, +413 and -59. scripts/ and corpus/ are out of scope.
- Every command ran on a private `git archive d03d4c81` copy under `scratchpad/review-f242-s6-p10/src`, with its own CARGO_TARGET_DIR `scratchpad/review-f242-s6-p10/target`. The worktree was not touched, and `git write-tree` gave the same hash at the end.
- After the probes and mutations, headers.rs, session.rs, picture.rs and tests/mpeg2_session.rs in the copy were compared byte for byte with `git show d03d4c81:<path>`, and all were identical. Then the copy and the target were deleted, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 564 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean. It ran with no probe file in the copy. |
| `cargo fmt --all -- --check` | 0 | clean |
| a probe file `tests/review_probe_p10.rs` in the copy, P1, P6, P8, Q3, Q4 and my W1 to W11, ES, PS and bare PES, at the end and mid-stream, `--nocapture` | 0 | prints only. Deleted with the copy. |
| a probe file `tests/review_probe_p10b.rs`, an MP4 sample of 2, 3 and 4 frame pictures, under the real code and under mutation M14 | 0 | prints only. Deleted with the copy. |
| my mutation runner, 14 mutations over `--lib`, `--test mpeg2_session` and `--test mpeg2_refuse`, `--no-fail-fast` | 0 | see Mutations |

## Pass 9 findings and the lead's rulings

| Finding | Ruling | Status | Evidence |
|---|---|---|---|
| D1, wrapped counts in a headed group | 1 | **Closed for the shape found. A neighbouring shape of the same remux family still shifts I0 one index early (new D1).** | headers.rs:633 trusts the anchor only when headed and `lowest >= 0`. My Q3 run, ES, PS and bare PES, at the end and mid-stream, refuses all five known frames by "a frame whose display position ..." and X by the cut name, and the next group's I decodes `Ok(70)`. M1 (`>= -1`) and M4 (the `lowest` test dropped) are killed by the new Q3 session test. |
| S1, parse_sample's lists | 2 | **Closed.** One comment overstates what is refused (new N1). | session.rs:976-982 and :1063-1066, :1077-1079 use `try_reserve(1)` before each push. The open doc at session.rs:393-404 now names both lists. `Unit` is three `usize`, 24 bytes, so the doc's ten bytes for each byte holds for `00 00 01 00` repeated (24 + 16 over 4). M13 (revert to an infallible `extend`) survives, which is expected, since no test can make an allocation fail. |
| S2, the header table reservation | 3 | **Closed. I agree the peak is unobservable.** | session.rs:1339-1347 counts `Some(Ok(_))`, which matches the only push at :1387 exactly, so the reservation is exact. I looked for a way to observe it. `try_reserve_exact` can fail without memory only by capacity overflow, and that needs about 2^53 samples on a 64-bit host. On wasm32 the 1200-byte `syntax` reservation overflows first. A counting allocator is refused by `forbid(unsafe_code)`. So M10, M11 and M12 survive, as the lead accepted. M11 (reserve 0) also survives, which shows the fallibility rests on the count matching the pushes. It does today. |
| S3, the headers unit test | 4 | **Closed.** | The known pictures now carry decodable slices (headers.rs:901-952). I checked `slice_row` against 6.2.4 and Tables B.2, B.3, B.4, B.12, B.13 and B.14, and `coding_extension`'s bit order against 6.2.3.1. The test decodes I0 first, then asserts `Truncated` for the X at the end and "a picture header that a start code cuts short" otherwise. M7 (pass 9's B10) is now killed by the headers unit test as well as 8 session tests. M8 (every non-start-code fault named as the cut) is killed by 32 tests. |
| S4, Q4 | 5 | **Closed.** | M6 (pass 9's B1, headed `start = lowest`) is killed by `a_stand_in_below_a_headed_group_s_known_counts_marks_every_frame`. My Q4 run matches the test. |
| N1, stale prose | 6 | **Closed.** | session.rs:511-513, headers.rs:1385-1390 and codecs.md:2767-2780 are all accurate now. |
| N2, the exact-heap constants | 7 | **Closed as a test, not acceptable as API (new S1).** | The tests now compute from `size_of`, and the comment names the capacity assumption. M9 (`FRAME_RECORD_BYTES` measured as `CodedPicture`) is killed by both exact-heap tests. |

## The pixel and index hunt

Probes print and assert nothing. Each ran in ES, PS and bare PES, at the end and with the next group after it. All three containers agreed in every case, and the next group's I decoded `Ok(70)` every time. POS means "a frame whose display position an unreadable picture header leaves unknown", XCUT means "a picture header that a start code cuts short", XTRUNC means `Truncated`.

| Probe | Shape, coded order | Result by display index | Verdict |
|---|---|---|---|
| P8 | headed I0 P3 B1 X, B2 lost | Ok(10) Ok(20) POS, then X | correct |
| P1 | unheaded I2 X B1 P5 B3, B4 lost, and with B4 | every known frame POS, X XCUT | correct |
| P6 | no group header, X P3 B1 B2 I6 B4 B5 P9 B7 | every known frame POS, X XCUT | correct |
| P7 | MP4 I0 X B1 under both orders | the MP4 path is untouched by this diff, and both of its tests pass | as pass 9 |
| Q3 | headed I0 X B1023 P3 B1 B2, X truly 1022 | every known frame POS, X XCUT | correct, D1 closed |
| Q4 | headed I1 X P3 B2, X truly 0 | every known frame POS, X XCUT | correct |
| W1c, control | headed I0 B1023 P3 B1 B2 | Ok(9) Ok(10) Ok(20) Ok(25) Ok(30) | correct. B1023 is at 0 and I0 is at 1. |
| **W1** | **headed I0 X P3 B1 B2, X truly B1023** | **Ok(10)**, then XCUT at 1 to 4 | **I0 is shown at 0, and its true index is 1 (new D1)** |
| **W2** | **headed I0 X X P3 B1 B2, X truly 1022 and 1023** | **Ok(10)**, then XCUT | **I0 is shown at 0, and its true index is 2** |
| W8c, control | headed I0 B1023 I1 I2 | Ok(9) Ok(10) Ok(20) Ok(30) | correct |
| **W8** | **headed I0 X I1 I2, X truly B1023** | **Ok(10)**, then XCUT | **I0 is shown at 0, and its true index is 1** |
| **W9** | **headed I0 X X I1 I2** | **Ok(10)**, then XCUT | **I0 is shown at 0, and its true index is 2** |
| W3 | unheaded I0 X P3 B1 B2 | every known frame POS | correct |
| W11 | unheaded I0 X I1 I2 | every known frame POS | correct |
| W4 | headed I1022 X P1 B1023 B0, the wrap upward | every known frame POS | correct. Lowest is 1022, so the anchor at 0 leaves 0 open. |
| W5 | unheaded, the same | every known frame POS | correct |
| W6 | headed I1023 P2 B0 B1 X | every known frame POS, X XTRUNC or XCUT | correct |
| W7 | headed I0 P3 B1023 B1 X | refused at open, "a presentation order other than the frame re-ordering of 6.1.1.11" | correct, refused by name |
| W10 | headed I0 P3 X B1 B2 | Ok(10) Ok(20) Ok(25) Ok(30), X XCUT | as the committed test `I0 P3 X B1 B2` asserts. See the note under D1. |

The frames after X in W1, W2, W8 and W9 are refused only because their decode replays through X. That is a property of the reference chain, not of the marking, and I0 is coded before X, so it is never refused.

## New findings

### Defect

**D1. When a stand-in is a headed group's lost leading B-frame and no known count wraps below 0, the group's first I is shown `Ok` one index early. This is the remux family that ruling 1 and the new Q3 test name.** See headers.rs:633-637.

- **Why it happens.**
  - Ruling 1 trusts the zero anchor whenever no known count is below 0. In Q3 a known B1023 gives -1, so that rule fires.
  - In W1 the frame below 0 is the one that was lost. The known counts are {0, 1, 2, 3}, so `lowest_open` is 4, nothing is marked, and X takes 4.
  - The test doc at tests/mpeg2_session.rs:1724-1733 names the case: "a remux that inserts group headers without resetting temporal_reference wraps through the modulus every 1024 frames". Losing B1023 instead of B1022 is equally likely under that premise, and only Q3's variant is caught.
- **The stream proves the placement wrong, by 6.1.1.11 alone.**
  - X is coded after I0 and before P3, a known reference. By 6.1.1.11's re-ordering rules, a B coded there is output before I0 is. A reference coded there is output before P3, and then B1 and B2, coded after P3, are output between X and P3.
  - So X's count must be below 0, or else between I0 and B1. Neither is past the highest count, where the code puts it.
  - The control W1c shows the truth: with B1023 present, I0 decodes at index 1.
- **Failure scenario, W1, ES, PS and bare PES alike.** A sequence header, a closed group header, then coded I0 X P3 B1 B2, X a header cut short that truly carries 1023. Luma is 10, 30, 20 and 25.

  | Index | Shows | True picture at that index |
  |---|---|---|
  | 0 | **I0, luma 10, `Ok`** | X |
  | 1 | refused, XCUT | I0 |
  | 2 to 4 | refused, XCUT | B1, B2, P3 |
  | 5 | X refused | none |

  W2, W8 and W9 give the same shape. In W2 and W9 I0's true index is 2.
- **Fix rule.** Using the coded order the splitter already has: in a headed group, a stand-in coded before a known reference of its group cannot display past that reference, so the anchor does not bound it. Then use `start = lowest - stand_ins`, as for an unheaded group.
  - For a conforming stream the cost is small. In I0 X B1 B2, with P3 cut, X follows every known reference, so nothing changes. P8, Q1c and the committed `I0 P3 B1 B2 X` keep their indices.
  - A blunter alternative is never to trust the anchor while a group holds a stand-in. P8's I0 and B1 would then be refused.
  - Add W1 and W8 as session tests in the three splitter containers, beside Q3.
- **Note, W10, which the committed test pins as Ok.** The committed case "I0 P3 X B1 B2" has no reading consistent with 6.1.1.11 either:
  - As a B coded after P3, X would display between I0 and P3, with a count of 1 or 2, and both are taken.
  - As a reference, X would put B1 and B2 after P3 in display order.
  - The test asserts B1 at 1, B2 at 2 and P3 at 3, so the shown indices rest on temporal_reference being right and X's own count being 4 or more. That is a weaker claim than "correct", and the fix rule above does not cover it. The lead should decide whether this case should also be refused.

### Smell

**S1. `FRAME_RECORD_BYTES` and `PICTURE_RECORD_BYTES` are public, documented API of a published crate, and they exist only to serve two tests.** See session.rs:247-255.
- ocelli-codec has no `publish = false`, and `video::mpeg2::session` is a `pub mod`, so both constants become a public API that a consumer can depend on.
  - Their values describe private layouts and differ between targets: wasm32 gives different sizes from a 64-bit host.
  - Their own docs say they exist for "its exact-heap tests ... because the record is private".
  - codecs.md does not list them, so the API record and the crate disagree.
- Failure scenario:
  1. A consumer sizes a budget from `FRAME_RECORD_BYTES`.
  2. A later slice adds a field to `CodedFrame`, which changes the value.
  3. Nothing about that change reads as an API change to the reviewer of that slice.
- Ruling 7's question: exporting them plainly is not acceptable. Integration tests cannot see `#[cfg(test)]` items, so a test-only constant does not work from tests/. These options work, best first:
  - Move the two exact-heap tests into a unit test module, where `size_of::<CodedFrame>()` is reachable directly, and delete the constants. headers.rs's unit tests already open sessions from hand-built streams.
  - `#[doc(hidden)]` on both, with the docs saying they are not API. This is the minimum. No crate in `crates/*/src` uses `doc(hidden)` today, so it would also set a precedent.

### Nit

**N1. The comment at session.rs:972-975 says "a sample packed with start codes is refused by name and never aborts". The refusal is the stream's, at `open`, not the sample's.** The per-sample rule a few lines below refuses a sample at decode and keeps the stream open. A reader would take this for that rule. The open doc at session.rs:399-400 says it correctly: "refuse the stream when they fail".

**N2. The three-picture boundary of the per-sample cap is unpinned (mutation M14, `> 2` changed to `> 3`, survives).** This is pre-existing code, outside this diff.
- My probe of an MP4 sample of three frame pictures gives no wrong pixel under the mutant. A later guard refuses it, "a picture after its sample's coded frame is complete ... 6.1.1.4", in place of "a sample with more pictures than one frame".
- So the name changes and the pixels stay safe. Only the 167-picture case is tested.
- A three-picture case beside it would pin the cap's boundary and its name.

## Mutations

Method:
- One exact replacement per mutation, with the pattern count required to be 1, on the private copy.
- Each run is `cargo test -p ocelli-codec --lib --test mpeg2_session --test mpeg2_refuse --no-fail-fast`.
- The file is then restored from the saved original, its mtime touched, and its content asserted equal.

| # | Ruling | Mutation | Result | Killed by |
|---|---|---|---|---|
| M1 | 1 | headers.rs:633 `count >= 0` to `count >= -1` | Killed | `a_headed_group_whose_counts_wrap_below_zero_refuses_every_known_frame` |
| M2 | 1 | `count >= 0` to `count > 0` | Killed | 4 tests, including both headers unit tests |
| M3 | 1 | `headed &&` dropped | Killed | `a_short_header_with_no_single_place_marks_the_frames_it_may_shift` |
| M4 | 1 | the `lowest >= 0` condition dropped, pass 9's code | Killed | the Q3 session test |
| M5 | 1 | `saturating_sub(stand_ins)` to `saturating_sub(stand_ins - 1)` | Killed | 4 tests |
| M6 | 5 | headed `start` is `lowest`, pass 9's B1 | Killed | `a_stand_in_below_a_headed_group_s_known_counts_marks_every_frame` |
| M7 | 4 | picture.rs's cut name renamed to "a slice cut short before its end", pass 9's B10 | Killed | 9 tests, including `a_short_header_takes_no_value_its_group_leaves_open` |
| M8 | 4 | `cut_by_start_code` names every fault as the cut, so `Truncated` is lost | Killed | 32 tests |
| M9 | 7 | `FRAME_RECORD_BYTES` measures `CodedPicture` | Killed | both exact-heap tests |
| M10 | 3 | `header_slots` back to `syntax.len()` | Survived | none, as the lead accepted |
| M11 | 3 | the header reservation is 0 | Survived | none. The pushes then grow infallibly, so this is unobservable too. |
| M12 | 3 | `header_slots` counts `Some(_)`, so it over-reserves | Survived | none, unobservable |
| M13 | 2 | `found_units` back to an infallible `extend` | Survived | none, unobservable without an allocation failure |
| M14 | outside the diff | `starts.len() > 2` to `> 3` | Survived | none. The pixels stay safe, see N2. |

## Counts

Defects 1, Smells 1, Nits 2.
