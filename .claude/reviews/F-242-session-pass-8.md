# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 8

## Tree

- Reviewed: staged tree ab706587611e2f175368de071ed02816be5c8ece (`git write-tree` in `/private/tmp/ocelli-s48-f242-s6`), against pass 7's tree 6cd48312.
- Scope: `git diff 6cd48312 ab706587 -- crates/ocelli-codec docs/lld/codecs.md`. That is 4 files, +569 and -63. scripts/, corpus/ and docs/lld/corpus.md are out of scope.
- Every command ran on a private `git archive ab706587` copy under `scratchpad/review-f242-s6-p8/src`, with its own CARGO_TARGET_DIR `scratchpad/review-f242-s6-p8/target`. The worktree was not touched, and `git write-tree` gave the same hash at the end.
- After the probes and mutations, the three edited files were compared byte for byte with `git show ab706587:<path>`, and all were identical. Then the copy and the target were deleted, and nothing else was.
- The implementer's runner at `scratchpad/f242s6-impl/run_mutations.py` was not used. Its `W` points at the real worktree, and its list predates this round. I used a runner of my own over the private copy.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 558 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | **101** | **red**, 2 errors in the new unit test (new D2) |
| `cargo fmt --all -- --check` | 0 | clean |
| `python3 scripts/prose_check.py` (archive copy) | n/a | "FAIL: voice inventory is unavailable", an environment failure of the archive copy and not a verdict. I grepped the added lines myself: no em-dash, no prose semicolon, no line over 100 columns. |
| probe tests appended to the copy's `tests/mpeg2_session.rs`, `--nocapture` | 0 | they print and assert nothing. Deleted with the copy. |
| a temporary `size_of` probe in the copy's `session.rs` | 0 | SampleSyntax 1200, CodedFrame 144, CodedPicture 56, SamplePicture 96, QuantMatrices 1024 bytes |
| my mutation runner, 15 mutations over `--lib`, `--test mpeg2_session` and `--test mpeg2_refuse` | 0 | see Mutations |

## Pass 7 findings and step 7 Defect 1

| Finding | Status | Evidence |
|---|---|---|
| D1, an unheaded group placed from a faked span | **Closed for unheaded groups.** Headed groups have the same hole (new D1). | headers.rs:624 sends every unheaded group to the unplaced branch. There, `start = lowest - stand_ins` (headers.rs:660) flags every known frame. My P1 and P6 runs, in ES, PS and bare PES, refuse every known frame with the position name and refuse X with its cut name. P1 with B4 present does the same. A1, which restores the old span rule, is killed by both new session tests. |
| S1, the container's order decides UnknownB | **Closed** | `plan(.., unknown_as_b)` is true only for ES, PS and bare PES (session.rs:476). My P7 run in MP4 and TS, under both orders, refuses B1 and X with "a reserved picture_coding_type" and decodes I0 as 60, so the two orders agree. The order check still runs in every container. A4 is killed by two tests. |
| S2, the fill order claimed | **Closed** | The doc at headers.rs:561-580, the LLD and the unit test no longer claim an order. The test checks the known counts, the open values as a set, and that every stand-in is refused. A5, the reversed fill (pass 7's R7), now survives as an equivalent mutant, as it should. |
| N1, ragged line | Closed | The paragraph is rewrapped, and no added line is over 100 columns. |
| N2, the sentinel bound | Closed | From 1023, falling 512 a picture, `i64::MIN` is 2^63 / 2^9 = 2^54 pictures, and at 4 bytes each that is 2^56 bytes. The text now says so. |
| N3, "nothing larger than the stream" | **Partly closed.** The new sentence is false (new S1). | |
| Step 7 Defect 1, the memory bound | **Closed in ocelli-codec. It is not closed end to end until the folder viewer calls `retained_bytes`.** | See the next section. |

### Step 7 Defect 1 in detail

- **The cap.** `parse_sample` sets the fault and truncates `starts` to 2 (session.rs:1044).
  - The fault is checked at the top of the decode loop before the B-frame skip, so no decode passes the sample.
  - The plan's `fault.get_or_insert` order keeps a sequence or group header fault first.
  - My 167-picture probes in MP4:
    - on the P sample: I decodes 60, and P and B are refused with "a sample with more pictures than one frame"
    - on the I sample: the I is refused by that name, and P and B by plan item 1
    - on the B sample: only the B is refused, and I and P decode 60 and 80
  - Even without the cap, a record past a complete frame was already refused at decode ("a picture after its sample's coded frame is complete", session.rs:824). So the cap changes only the name and the heap, and no path goes from refused to `Ok`.
- **The heap.** The clean MP4 retains 1769 bytes and the one packed on P retains 3161. The 1392-byte difference is the 1336 crafted bytes plus one 56-byte picture record. That is bounded, compared with step 7's 28,224 bytes for 179 records.
- **`retained_bytes` (session.rs:554).**
  - It is capacity times `size_of`, all `saturating_mul` and `saturating_add`, with no `as` cast, so nothing overflows or truncates.
  - It covers every field that owns heap: `stream`, `display`, `headers`, `frames` and each frame's `pictures`.
  - `CodedPicture`, `CodedFrame`, `QuantMatrices` and `VideoError` (`&'static str`) own no nested heap. `state` and `first` are excluded.
- **Judgement on excluding the decoded frames.** I accept it.
  - Between calls, `first` is always None. `state` holds at most `older` and `newer`, two coded-size `Frame`s. Inside a call there is a working frame and the caller's `out`.
  - The step 7 viewer's `mpeg2_bound` charges 5 × `frame_bytes` for exactly these (`video_source.rs:445` in `/private/tmp/ocelli-s48-f242-s7`). That covers them as long as `Frame` buffers are never larger than the coded size, which 6.1.1.6's fixed size keeps.
  - However, the step 7 viewer still computes its own table term. That term uses a 72-byte `frame_record` against the measured 144-byte `CodedFrame`, and it does not call `retained_bytes`.
  - So the defect closes only when 7's viewer replaces its tables term with `session.retained_bytes()` and keeps the 5 frames. That belongs to step 7, not this diff.

## GLM's three own changes

1. **Unheaded all-stand-in groups take the unplaced branch: accepted. It changes no behaviour.**
   - The stand-ins get 1..n instead of 0..n-1, in the same coded order. The group has no known frame to flag, and other groups' indices depend only on this group's length.
   - My P9 run (unheaded X X, then a headed I0 P2 B1) refuses both X by the cut name and decodes 40, 50 and 60 at indices 2 to 4.
   - A3, which reverts it, survives as an equivalent mutant.
2. **A header fault outranks the picture-count fault: correct, but untested.**
   - Probe "cut group + 167" names "a group of pictures header cut short".
   - A11 (the count fault overrides) survives every test (Nit 1).
   - A cut *picture* header together with too many pictures is named by the count. That is still a refusal by name.
3. **The `picture_type` helper: accepted.**
   - `picture()` still writes 001, intra, and is otherwise unchanged. Only `a_short_header_takes_the_value_its_group_leaves_open` uses the new helper, so no other test changed meaning.
   - The test now opens a session, and an all-I I0 I3 I1 I2 would rightly fail 6.1.1.11's order check. Typing P3, B1 and B2 by Table 6-12 makes the cases what their names say.
   - It still means what its name says, and it is stronger than before.
   - One weakness: the stand-in refusal is `is_err()` with no name (Nit 2).

## New findings

### Defect

**D1. A headed group still fills its stand-ins into the gaps of its known counts. A frame missing from the middle of the group fakes that gap, so a known frame decodes `Ok` one index late.** The fill is at headers.rs:625-627, and the claim is at headers.rs:566-580 and codecs.md:2639-2648.
- **Why it happens.** Pass 7's argument for headed groups assumed that the samples present are a prefix of coded order. That is false when a frame is missing mid-group.
  - Dropping B-frames is a standard way to thin MPEG-2, since no picture predicts from them, and it leaves temporal_reference gaps.
  - A lost PES packet in a PS or bare PES stream does the same, and neither container has a continuity check.
  - On its own, such a gap is harmless, because sorting by count keeps every index right. The fill is what turns the gap into a shift.
- **Probe P8, ES, PS and bare PES alike.**
  - The stream is a sequence header, a group header, then coded I0 P3 B1, with B2 missing. After it comes X, P6's header cut short, either at the end of the stream or mid-stream before the next group. Luma is 10, 30 and 20.
  - Known counts are {0, 3, 1}, the length is 4, and every count is below 4, so X is placed at 2.
  - The true display of what is present is I0 B1 P3 X. The session shows:

    | Index | Shows | True picture at that index |
    |---|---|---|
    | 0 | I0, luma 10 | I0 |
    | 1 | B1, luma 20 | B1 |
    | 2 | refused (X) | P3 |
    | 3 | **P3, luma 30, `Ok`** | X |

  - The control with B2 present decodes 10, 20, 25 and 30 and refuses X at 4, which is correct.
- **Why the tests miss it.** No test has a gap in a headed group. Worse, A13 (headed placement off) is killed by `a_picture_header_too_short_for_temporal_reference_keeps_every_index` and by the unit test. Those tests lock in the fill as correct.
- **Fix rule.**
  - Either a headed group also takes the unplaced branch. Its `start = 0` already flags exactly the known frames above the lowest open value. In P8 that refuses P3 and keeps I0 and B1. In the reviewer's I0 P3 X B2 it refuses P3 and B2.
  - Or the lead rules that a group missing a frame mid-group is outside the contract, and the LLD says so, citing B-frame thinning as the case it gives up.
  - Under the governing rule, the first is the one that holds.

**D2. `cargo clippy -p ocelli-codec --all-targets -- -D warnings` fails, exit 101, on the new unit test.**
- headers.rs:1293 `counts[unit]` hits `clippy::indexing_slicing`.
- headers.rs:1316 `unwrap_or_else(|| panic!(..))` hits `clippy::panic`.
- Pass 7's tree was clean, so this round broke the floor gate. It is mechanical: use `.get()` and return an error.

### Smell

**S1. `open`'s new doc says "the samples' tables are fallible and refuse the stream when they fail". They are not, and open's transient peak is about 1.2 KB a sample whatever the sample's size.** See session.rs:382-387.
- These allocations are all infallible:
  - `coded` (`vec![None; n]`, session.rs:399)
  - `display` (`vec![0usize; n]`, :429)
  - `syntax` (`Vec::with_capacity(n)`, :430)
  - `frames` and `headers` in `plan` (`push`)
- `SampleSyntax` measures 1200 bytes, because it holds a `QuantMatrices` inline. `syntax` therefore reserves 1200 bytes for every sample before a single one is parsed.
- Failure scenario:
  - A 64 MiB MP4 (`SOURCE_BYTE_CAP`) of 4-byte samples, each `00 00 01 00` plus its stsz entry, has about 8 million samples.
  - `with_capacity` then asks for about 10 GB. On failure that is a process abort, not a refusal by name, and the viewer charges none of it, because it is transient.
- This is pre-existing in shape. But ruling 5 is the memory bound, and the sentence now states the opposite of the code. Either make these reservations `try_reserve_exact` and box or defer the matrices, or correct the sentence and state the per-sample peak.

**S2. `retained_bytes`'s terms are not pinned. Dropping the pictures term or the headers term survives every test.**
- The floor tests (tests/mpeg2_session.rs:2539 and :2590) use 104 bytes a sample. The frames term alone (144 + 8) exceeds that, and the 1024-byte headers term is in the ceiling only.
- So A9 (pictures term dropped) and A10 (headers term dropped) survive.
- Failure scenario: an MP4 whose every sample carries a sequence header is under-reported by 1024 bytes a sample. That is the same under-charge class as step 7 Defect 1, and no test would notice.
- Fix: one test with an exact expected value from `size_of`, or a floor that includes every term. For example, the packed test with a sequence header on each sample.

### Nit

**N1.** The precedence of GLM's change 2 (a header fault over the picture-count fault, session.rs:1263-1268) has no test. A11 survives.

**N2.** headers.rs:1309-1320 asserts only `is_err()` for each stand-in. A stand-in refused for any reason at all passes. Asserting the cut name would pin it.

**N3.** codecs.md:2553-2555 says `open` shrinks each table "so the capacity is the length and the report is the heap". `shrink_to_fit` does not guarantee that the capacity equals the length. The report is still true, because it reads `capacity()`, so the sentence only needs "and the report reads the capacity".

## Mutations

Method:
- One exact replacement per mutation, with the pattern count required to be 1, on the private copy.
- Each run covers `cargo test -p ocelli-codec --lib --test mpeg2_session --test mpeg2_refuse --no-fail-fast`.
- The file is restored from a saved copy, its mtime is touched, and its content is asserted equal.
- My first run filtered by `mpeg2` and so skipped every session test. It is discarded, and only the unfiltered run is below.

| # | Ruling | Mutation | Result | Killed by |
|---|---|---|---|---|
| A1 | 1 (pass 7's R8, inverted) | old span placement restored for unheaded groups | Killed | both new unheaded session tests |
| A2 | 1 (R11) | unheaded flag start is `lowest` | Killed | both new unheaded session tests and the headers marks test |
| A3 | GLM 1 | unheaded all-stand-in group placed at 0..n-1 | Survived, equivalent | (P9 shows that no index changes) |
| A4 | 2 | UnknownB in every container | Killed | `an_mp4_short_header_shifts_no_index`, `the_container_order_never_reads_an_unknown_frame_as_a_b_frame` |
| A5 | 3 (R7) | reversed fill | Survived, equivalent | (the fill order is no longer claimed, S2 closed) |
| A6 | 5 | no truncate to 2 | Killed | `a_sample_packed_with_picture_headers_is_refused_and_retains_little` |
| A7 | 5 | cap at 3 pictures | Survived, benign | a third record is refused at decode anyway, session.rs:824 |
| A8 | 5 | picture `Vec`s not shrunk | Survived, equivalent | the in-place collect already fits, and the report reads capacity either way |
| A9 | 5 | pictures term dropped from `retained_bytes` | **Survived** | none (S2) |
| A10 | 5 | headers term dropped from `retained_bytes` | **Survived** | none (S2) |
| A11 | GLM 2 | the count fault overrides a header fault | **Survived** | none (N1) |
| A12 | 5 | cap fault not set | Killed | the packed test |
| A13 | D1 probe | headed placement off | Killed | `a_picture_header_too_short_for_temporal_reference_keeps_every_index` and the unit test, which lock in the fill that D1 shows unsafe |
| A14 | 5 | headers `Vec` not shrunk | Killed | the packed test ceiling |
| A15 | 5 | stream reported by `len` | Survived, equivalent | the stream is shrunk |

Probes, which print and assert nothing:
- P1, with and without B4
- P6
- P7 in MP4 and TS under both orders
- P8 (new D1), at the end of the stream, mid-stream, and the control
- P9, an all-stand-in unheaded group
- MP4 samples with 167 extra headers on I, on P and on B, two and three frame pictures, a cut group header with 167, and a short X with 167

## Counts

Defects 2, Smells 2, Nits 3.
