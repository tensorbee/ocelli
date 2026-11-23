# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 9

## Tree

- Reviewed: staged tree 5e7ac9c3dcff5fa6b62093e252035d042886c92d (`git write-tree` in `/private/tmp/ocelli-s48-f242-s6`), against pass 8's tree ab706587.
- Scope: `git diff ab706587 5e7ac9c3 -- crates/ocelli-codec docs/lld/codecs.md`. That is 4 files, +358 and -164. scripts/, corpus/ and docs/lld/corpus.md are out of scope.
- Every command ran on a private `git archive 5e7ac9c3` copy under `scratchpad/review-f242-s6-p9/src`, with its own CARGO_TARGET_DIR `scratchpad/review-f242-s6-p9/target`. The worktree was not touched, and `git write-tree` gave the same hash at the end.
- After the probes and mutations, the five touched files were compared byte for byte with `git show 5e7ac9c3:<path>`, and all were identical. Then the copy, the target and my runner were deleted, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 562 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |
| `cargo fmt --all -- --check` | 0 | clean |
| a probe `eprintln!` loop in the copy's unit test `a_short_header_takes_no_value_its_group_leaves_open`, `--lib --nocapture` | 0 | prints only. Reverted. |
| a probe file `tests/review_probe_p9.rs` in the copy, P1, P6, P8 and my Q1 to Q4, ES, PS and bare PES, `--nocapture` | 0 | prints only. Deleted with the copy. |
| the same probe file with a counting `#[global_allocator]` | 101 | refused by the workspace's `forbid(unsafe_code)`, as it should be. Dropped, and the peak in S2 is computed from the code instead. |
| my mutation runner, 14 mutations over `--lib`, `--test mpeg2_session` and `--test mpeg2_refuse`, `--no-fail-fast` | 0 | see Mutations |

## Pass 8 findings and the lead's rulings

| Finding | Ruling | Status | Evidence |
|---|---|---|---|
| D1, headed gap-fill | D1 | **Closed for conforming streams.** A residual hole remains when the stream's own counts break the anchor (new D1). | The fill is gone. headers.rs:615-620 gives every stand-in a count past the group's highest. headers.rs:626-630 starts the marking at 0 after a header, and at `lowest - stand_ins` without one. My P8 run, ES, PS and bare PES, at the end and mid-stream, gives `[0] Ok(10) [1] Ok(20) [2]` position refusal, then X refused (`Truncated` at the end, "a picture header that a start code cuts short" mid-stream), and `[4] Ok(70)`. That is pass 8's fix rule exactly. A13 (the headed fill restored) is killed by both session tests and the unit test. |
| D2, clippy | D2 | **Closed** | exit 0 |
| S1, the tables' fallibility | S1 | **Closed for the tables named. The doc's list of the infallible allocations is incomplete (new S1), and one new reservation raises the peak (new S2).** | `coded`, `display` and `syntax` (session.rs:401-444), and the plan's `headers` and `frames` (session.rs:1305-1313) use `try_reserve_exact` and map a failure to a named refusal of structure "MPEG-2 session". Each runs before anything outside `open` or `plan` is touched, so a failure leaves no partial state. `resize` after `try_reserve_exact(n)` to length n does not reallocate. |
| S2, retained_bytes terms | S2 | **Closed** | A9 and A10 are killed by both exact-heap tests, and so is B6, the display term dropped. |
| N1, header fault precedence | N1 | **Closed** | A11 is killed by `a_header_fault_outranks_a_sample_s_picture_count`. B9, the group fault dropped from the plan, is killed by it and by `a_header_cut_mid_stream_refuses_its_own_sample`. |
| N2, the stand-in name | N2 | **Not closed. The asserted name is I0's, not the stand-in's (new S3).** | See S3. |
| N3, shrink_to_fit | N3 | **Closed in the LLD.** The code comment at session.rs:497-498 still makes the old claim (N1 below). | codecs.md:2553-2557 |

## The pixel and index hunt

Probes, which print and assert nothing, each in ES, PS and bare PES. All three containers agreed in every case.

| Probe | Shape, coded order | Result | Verdict |
|---|---|---|---|
| P8 | headed I0 P3 B1 X, B2 lost, at the end and mid-stream | I0 and B1 `Ok`, P3 position refusal, X by its cut name | correct |
| P1 | unheaded I2 X B1 P5 B3, B4 lost, and with B4 | every known frame position refusal, X "a picture header that a start code cuts short" | correct |
| P6 | no group headers, X P3 B1 B2 I6 B4 B5 P9 B7 | every known frame position refusal, X by its cut name | correct |
| P7 | MP4 I0 X B1 under both orders | session.rs's `unknown_as_b` path is untouched by this diff. `the_container_order_never_reads_an_unknown_frame_as_a_b_frame` and `an_mp4_short_header_shifts_no_index` pass. | as pass 8 |
| Q1a, two short headers in one headed group | I0 P3 X X (true B1 B2), next group | I0 `Ok(10)`, P3 position refusal, both X by the cut name, next I `Ok(70)` | correct |
| Q1b | I0 P4 X B2 X, B3 lost | I0 `Ok`, B2 and P4 position refusal, both X by the cut name | correct |
| Q1c | I0 P3 B1 B2 P6 X X (true B4 B5) | I0 B1 B2 P3 `Ok` at 0 to 3, P6 position refusal, both X by the cut name | correct, 0 to 3 are below every open value |
| Q2, a short header as a headed group's first picture | X (true I2) B0 B1 P5 B3 B4, closed group | B0 and B1 "a sample with no random access point..." (they decode through X), P5 B3 B4 position refusal, X by the cut name | correct |
| Q2b | I0 P1, then an open group X (I2) B0 B1 P3 | I0 P1 `Ok`, B0 and B1 refused with X's own cut name (decoded through it), P3 position refusal | correct |
| **Q3** | headed I0 X B1023 P3 B1 B2, X true 1022 | **every known frame `Ok`: 9, 10, 20, 25, 30 at 0 to 4, X refused at 5** | **quietly wrong index, new D1** |
| Q4, a stand-in as a headed group's leading B | I1 X (true B0) P3 B2 | every known frame position refusal | correct, but the mutant B1 turns sample 0 into `Ok(11)` and survives (new S4) |

## New findings

### Defect

**D1. A headed group whose own counts fall below zero still trusts 6.3.9's zero anchor, so a stand-in below the anchor shifts every known frame one index early without a flag.** See headers.rs:626-634.
- **Why it happens.**
  - The marking flags a known count above `lowest_open`, the lowest open value from `start`. For a headed group `start` is 0.
  - That is sound only when no count of the group lies below 0. 6.3.9 makes the first displayed frame after a group header 0, so a conforming group never has one.
  - The counts are unwrapped relative to the group's first coded picture (headers.rs, `close`), so a group whose leading B-frames carry 1022 and 1023 after an I with 0 gets counts -2 and -1. The stream has then told us its group header does not anchor it.
  - That is the shape of an encoder or a remux that inserts group headers without resetting temporal_reference. It wraps through 0 once every 1024 frames.
- **Probe Q3, ES, PS and bare PES alike.**
  - The stream is a sequence header, a closed group header, then coded I0 X B1023 P3 B1 B2, then the next group's I. X is a header cut short, truly temporal_reference 1022, count -2. Luma 10, 9, 30, 20 and 25.
  - Known counts {0, -1, 3, 1, 2}. `start = 0`, and 0 to 3 are all known, so `lowest_open` is 4 and nothing is marked. X takes 4.

    | Index | Shows | True picture at that index |
    |---|---|---|
    | 0 | **B1023, luma 9, `Ok`** | X |
    | 1 | **I0, luma 10, `Ok`** | B1023 |
    | 2 | **B1, luma 20, `Ok`** | I0 |
    | 3 | **B2, luma 25, `Ok`** | B1 |
    | 4 | **P3, luma 30, `Ok`** | B2 |
    | 5 | X refused | P3 |

  - The control without X decodes all five `Ok` at 0 to 4, which is right, because nothing is missing.
- **Fix rule.** Trust the header's anchor only when the group's lowest known count is not below it: `start = 0` when headed and `lowest >= 0`, else `lowest - stand_ins`. Q3 then refuses every known frame. A conforming headed group never has a negative count, so no index that decodes today is refused. Add Q3 as a session test in the three splitter containers.

### Smell

**S1. The open doc lists the splitter's records and the plan's working tables as the infallible allocations. The largest one is neither: parse_sample collects a record for every start code of a sample before the per-sample cap applies.** See session.rs:384-390, :957 and :1038.
- `found_units: Vec<_> = units(bytes).collect()` holds a 24-byte `Unit` for every start code, and `starts` holds a 16-byte `Range` for every picture start code. Both are infallible, and both grow before `starts.truncate(2)`.
- Failure scenario:
  - One 64 MiB MP4 or TS sample of `00 00 01 00` repeated has about 16.7 million picture start codes.
  - That gives about 400 MB of units and 268 MB of starts on a 64-bit host, about 10 bytes for each byte of the sample, plus each `Vec`'s doubling copy.
  - MP4 never ran a splitter over these bytes before `open`, so the doc's "the demuxer already ran the same split" does not cover them.
- I could not show an abort under `SOURCE_BYTE_CAP` on a 64-bit host, and on wasm32 it is about half that. So this is the doc's claim and not a proven crash.
- The plan's O(n) tables (`kinds`, `faults`, `is_start`, `latest` and `order_readings`) are each a few tens of bytes a sample. They are allocated while the fallible 1200-byte-a-sample `syntax` is live, so they fail only within a few percent of the limit that `syntax` already passed. I accept them as stated.
- Fix: either iterate `units` with a one-unit lookahead and stop recording past the third picture start, or name parse_sample's lists in the doc with their 10-to-1 ratio.

**S2. The new `headers.try_reserve_exact(syntax.len())` reserves one 1024-byte `QuantMatrices` for every sample, where a stream has one per sequence header.** See session.rs:1305-1307.
- Before this round, `headers` grew by `push` to the number of readable sequence headers. Now `plan` holds `syntax` (1200 bytes a sample), `headers` (1024) and `frames` (144) at once, so open's transient table peak rises from about 1344 to about 2368 bytes a sample.
- The reservation is fallible. So a stream near the limit that opened at ab706587 is now refused, "a header table larger than this build allocates", for memory it never uses. `shrink_to_fit` then reallocates it down.
- Failure scenario: a 108,000-sample clip (an hour at 30 frames a second) with one sequence header reserves about 110 MB for one 1024-byte header.
- Fix: count the `Some(Ok(_))` sequences in `syntax` first and reserve that, or `try_reserve(1)` before each push.

**S3. Ruling N2 is not met. The unit test asserts the stand-in's refusal by a name that is I0's, and the name the test's comment gives for it is wrong.** See headers.rs:1265-1290.
- **The right name for a stand-in.** The picture layer names a picture header cut short by its cause, once:
  - "a picture header that a start code cuts short" when a start code cuts it (picture.rs, `parse_picture_header` through `cut_by_start_code`). `picture_bytes` always appends the SAMPLE_END or the next picture's start code mid-stream, so that is the name mid-stream.
  - `Truncated` when the end of the stream cuts it.
  - The session tests assert exactly these names, `a_frame_lost_mid_group_is_never_shown_one_index_late` among them. So the naming rule is right. The unit test is what is wrong.
- **Where "a slice cut short before its end" comes from.** The unit test's pictures come from `picture_type(.., &[])`, a slice start code with no macroblock data, so every known picture refuses with that name.
  - My probe printed every sample of the three cases. I0 itself, sample 0, refuses "a slice cut short before its end" in all three, and so does every sample not marked.
  - A stand-in's decode starts at I0, a reference, and I0's refusal returns first. The assertion would pass whatever X's own header yielded, even a readable one.
  - The comment "the refusal names the slice read the cut header leaves open" states a cause that does not exist. A cut header leaves no slice read open. Its own name is the header's.
- Fix: give the unit test's known pictures a decodable slice, or decode the stand-in where no reference precedes it. Assert "a picture header that a start code cuts short" mid-stream and `Truncated` for "I0 P3 B1 B2 X". Delete the comment's claim.

**S4. Starting a headed group's marking at its lowest known count instead of 0 survives every test, and it reintroduces a quiet shift.** Mutant B1, headers.rs:626-628.
- No test has a headed group whose stand-in sits below the lowest known count, a stand-in as a leading B-frame.
- Probe Q4: coded I1 X P3 B2, where X is truly B0.
  - The real code refuses every known frame, which is correct.
  - Under B1, sample 0 decodes `Ok(11)` as I1, whose true index is 1.
- Fix: add Q4, a short header as a group's leading B-frame, to the session tests in the three splitter containers. It also fits beside D1's Q3.

### Nit

**N1. Stale prose left from the fill.**
- session.rs:497-498 still says "each holds its own length and no spare capacity". The LLD now says that is not guaranteed.
- headers.rs:1295-1300 frames I0 P4 X B2 as the case "when the group's known counts leave more values open than it has short headers". That distinction no longer decides anything.
- codecs.md:2768-2771 still says "the unit test of the open values asserts ... never one fill order". It names only a "hand-reasoned floor" and a "capped ceiling" for `retained_bytes`, and omits the new exact-heap, precedence and lost-frame tests.

**N2. The two exact-heap tests hard-code 8, 144, 56 and 1024, which are 64-bit sizes.** See tests/mpeg2_session.rs:2743 and :2783. They also assume that `shrink_to_fit` leaves the capacity equal to the length, which codecs.md:2553-2557 now says is not guaranteed. They pin the terms, which is their job. A comment naming the 64-bit host and the system allocator as the assumption would stop a later reader taking a red run on another target for a regression.

## Mutations

Method:
- One exact replacement per mutation, with the pattern count required to be 1, on the private copy.
- Each run covers `cargo test -p ocelli-codec --lib --test mpeg2_session --test mpeg2_refuse --no-fail-fast`.
- The file is restored from the saved original, its mtime is touched, and its content is asserted equal.

| # | Ruling | Mutation | Result | Killed by |
|---|---|---|---|---|
| A9 | S2 | pictures term dropped from `retained_bytes` | Killed | both exact-heap tests |
| A10 | S2 | headers term dropped from `retained_bytes` | Killed | both exact-heap tests |
| A11 | N1 | the count fault overrides a header fault (`fault = Some(error)`) | Killed | `a_header_fault_outranks_a_sample_s_picture_count` |
| A13 | D1 | pass 8's headed fill restored, open values 0 to n-1 filled when they number the stand-ins | Killed | `a_frame_lost_mid_group_is_never_shown_one_index_late`, `a_picture_header_too_short_for_temporal_reference_fills_no_gap`, the headers unit test |
| B1 | D1 | headed `start` is `lowest` rather than 0 | **Survived** | none (S4, probe Q4 shows the shift) |
| B2 | D1 | every group treated as headed | Killed | `a_short_header_with_no_single_place_marks_the_frames_it_may_shift` |
| B3 | D1 | a stand-in takes `highest` itself, no step | Killed | 8 tests |
| B4 | D1 | unheaded `start` is `lowest` | Killed | both unheaded session tests and a unit test |
| B5 | S1 | `headers.shrink_to_fit()` removed | Killed | `a_sample_packed_with_picture_headers_is_refused_and_retains_little` |
| B6 | S2 | display term dropped from `retained_bytes` | Killed | both exact-heap tests |
| B7 | D1 | no frame ever marked | Killed | 6 tests |
| B8 | D1 | stand-ins marked too | Killed | 6 tests |
| B9 | N1 | the group header fault not carried into the plan | Killed | `a_header_cut_mid_stream_refuses_its_own_sample`, `a_header_fault_outranks_a_sample_s_picture_count` |
| B10 | N2 | the picture layer's "a picture header that a start code cuts short" renamed to "a slice cut short before its end" | Killed by 6 session tests, **not by the headers unit test**, which asserts that very name for its stand-ins (S3) | |

## Counts

Defects 1, Smells 4, Nits 2.
