# F-242 step 7 native, independent review pass 6

Scope: GLM's test-fix round answering pass 5's Smell 1, Nit 1 and Nit 2.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`. The staged tree is `4a4e6f62cf14f5c54aee7732e5db6457946f01cb`.
- `git diff 30352bb5 4a4e6f62` touches only `examples/folder-viewer/src/video_source.rs` (+77 -36), as the brief says.
- The tree hash was unchanged after every mutation and probe.

## Commands

All were run serially with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-folder-viewer` | 101 | stops at the lib binary, 254 passed, 2 failed |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | the same 2 lib failures, both the base-tree tests the brief names. Every integration binary passes: 1, 38, 9, 36, 162, 1, 1, 24 |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | clean. I touched both `lib.rs` files first |
| `cargo fmt --all -- --check` | 0 | clean |
| `python3 scripts/prose_check.py` | 0 | 1644 files clean |

## Pass 5 findings

| Finding | Status |
|---|---|
| Smell 1, the fixture packs the wrong bytes and the test cannot see the cap | **closed in this tree**. The offset is right, sample 0 decodes, sample 1 is refused, and M4 goes red. But the new assertion depends on a constant the next merge deletes (Defect 1) |
| Nit 1, nothing pins the frame term to the coded size | **closed**. The crop case makes M5 red |
| Nit 2, `as usize` in the test helper | **closed**. No `as` cast is left anywhere in `video_source.rs` |

### The fixture's offsets, checked by hand

I parsed `mpeg2_gop4.mp4` with a separate Python script.

- The helper's `find` returns the offset just after the four-byte type tag. So `stsz + 8` is the sample count, after version and flags (+0) and the default size (+4). `stsz + 12 + 4i` is size i. `stco + 8` is the first chunk offset, after version and flags and the entry count. All three are right.
- The first `stsz` and `stco` matches are at 11,986 and 12,054. Both sit past the mdat box, which spans 36 to 11,194, so `windows(4).position` cannot match payload bytes.
- The sample count is 12 and the default size is 0. The sizes are 1465, 932, 568, 601, 1517, 429, 438, 1541, 738, 749, 1484 and 688. They sum to 11,150, the mdat payload (11,158 - 8).
- `stco` has one entry, chunk offset 44, which is the mdat payload start. `stsc` has one entry: chunk 1 holds 12 samples. So the samples run back to back from 44.
- Sample 1 is file bytes 1,509 to 2,441. It starts `00 00 01 00`, and sample 2 starts `00 00 01 00` at 2,441, so the rewrite covers exactly sample 1.
- 932 / 8 = 116.5, so the packed sample holds 117 picture start codes, the last cut to its first four bytes. That is well past the cap of 2.
- The crop clip's sequence header reads 56 by 56, progressive_sequence 1, with 4 picture start codes. mb_width and mb_height are 4, so the coded size is 64 by 64. 5 * 6,144 + 56 * 56 * 1.5 = 30,720 + 4,704, which matches the test.

## New findings

### Defect 1. The packed-sample assertion names `PICTURE_RECORD_BYTES`, which the s6 session round has deleted, so the next merge breaks the folder viewer's test build

`video_source.rs:1208` to `:1213`.

- This tree still exports the constant. It is at `crates/ocelli-codec/src/video/mpeg2/session.rs:255`, the same blob as in `30352bb5`. The merge commit `d03d4c81` carries it too.
- The live s6 worktree, `/private/tmp/ocelli-s48-f242-s6`, has neither `PICTURE_RECORD_BYTES` nor `FRAME_RECORD_BYTES` anywhere in `crates/`. `CodedPicture` is a private struct there (`session.rs:207`), and its exact-heap tests moved into an in-crate `mod tests` that uses `size_of::<CodedPicture>()` directly.
- The next merge has `d03d4c81` as its base. s6 deletes the lines and step 7 leaves them alone, so the three-way merge drops the constant with no conflict. The folder viewer's `ocelli_codec::video::mpeg2::session::PICTURE_RECORD_BYTES` then fails to resolve (E0425). The lib test target stops compiling, which takes down `cargo test -p ocelli-folder-viewer` and `clippy --all-targets`.
- No public replacement exists. The record is private, so the folder viewer cannot take `size_of` of it.
- **What the test should use instead: a third `retained_bytes()` reading from a sample at the cap, not over it.**
  - Copy the committed MP4. Overwrite 8 bytes inside sample 1's slice data with the same `unit`. That gives the sample exactly 2 picture start codes, so nothing is truncated and no fault is set.
  - The test then asserts `native.retained_bytes() == at_cap.retained_bytes()` and `at_cap.retained_bytes() > clean.retained_bytes()`.
  - Or it computes `record = at_cap.retained_bytes() - clean.retained_bytes()` and uses `record` where the constant is now.
  - I measured this with a temporary probe, since restored: clean 17,786, packed 17,842, at cap (unit written at file offset 1,509 + 400) 17,842, so record = 56.
  - The equality form is the stronger choice. It kills M4, and it also kills M7 (the cap raised from 2 to 3), which a bound of "clean plus one record" catches only by luck of the arithmetic.
- Failure scenario: step 7 native closes on this tree. The s6 round merges in, and the folder viewer stops compiling its tests on the sprint branch. Whoever fixes it under time pressure is likely to delete the assertion, and M4 then survives in the folder viewer again.

### Nit 1. "Refused by the picture cap" pins only the structure name, which 27 refusals share

`video_source.rs:1221` to `:1225`.

- `SourceError::Mpeg2("MPEG-2 video")` is the structure alone. 27 `structure: "MPEG-2 video"` sites exist under `crates/ocelli-codec/src/video/mpeg2/`.
- M8 removes the cap's fault assignment, and sample 1 is still refused under the same structure for another reason. Only the two base-tree failures stay red.
- The comment at `:1214` to `:1217` says the codec test pins the reason, and that is true: M8 kills `a_sample_packed_with_picture_headers_is_refused_and_retains_little`. So this is disclosed delegation. But the assertion message "sample 1 was not refused by the picture cap" claims more than the assertion checks.
- Two fixes would work. One is to reword the message to "refused by the MPEG-2 video structure". The other is for the test to open `Mpeg2Session` on the packed bytes and compare the full `VideoError`.
- Failure scenario: someone weakens the codec test, trusting this one. The cap's fault is then lost while the folder viewer stays green.

### Nit 2. Two comment slips in the new prose

- `video_source.rs:1273`: "stco's chunk offset is a file offset, 6.2's coordinate". No "6.2" in any standard this repo reads defines the chunk offset. `mp4.rs:3` says ISO/IEC 14496-12 was not available, and `mp4.rs:1142` cites QuickTime's "Chunk offset atom". The cite should name that, or be dropped.
- `video_source.rs:1146`: "The 64 by 64, twelve sample one frames five coded frames of ..." does not parse. It probably means "the twelve-sample 64 by 64 clip charges five coded frames".
- Failure scenario: none at runtime. A reader trying to check the cite finds nothing.

## Mutations

Each mutation was applied by a script that saved a copy in the scratch directory, ran `cargo test -p ocelli-folder-viewer --lib`, restored the copy and confirmed it with `cmp`. I never used `git checkout`, `restore` or `stash`. Every row below except M8 (codec) also shows the two expected base-tree failures.

| # | File | Mutation | Result |
|---|---|---|---|
| M4 | `session.rs:1093` | `starts.truncate(2)` to `truncate(usize::MAX)`, the cap removed | **killed** by `an_mpeg2_sample_packed_..._real_heap` |
| M5 | `video_source.rs:360` | `coded_size` to `visible_size` | **killed** by `the_mpeg2_memory_charge_is_the_session_plus_the_frame_term` |
| M7 (mine) | `session.rs:1093` | the cap raised, `truncate(2)` to `truncate(3)` | **killed** by the packed-sample test |
| M8 (mine) | `session.rs:1088` | the cap's `found.fault = Some(...)` deleted | **survives** in the folder viewer (Nit 1). Killed by codec `a_sample_packed_with_picture_headers_is_refused_and_retains_little`, which reports the "MPEG-2 session" reason instead |
| M9 (mine, test-side) | `video_source.rs:1276` | the fixture offset regressed to `chunk - 44`, pass 5's bug | **killed** by the packed-sample test, because sample 0 no longer decodes |
| M10 (mine) | `video_source.rs:366` | chroma term `coded / 2` to `coded / 4` | **killed** by both charge tests |
| P1 | test probe | a third reading from a sample at the cap | confirms Defect 1's replacement: 17,842 = packed, record 56. This was a probe, not a mutation |

## Counts

**D 1, S 0, N 2.**

## Verdict

**Not clean.**

- In this tree the round does what was asked. The fixture is right by hand, M4 and M5 go red, and no `as` cast is left.
- But the assertion that makes M4 red depends on `PICTURE_RECORD_BYTES`, and the s6 session round has deleted that constant. The merge that follows will break the folder viewer's test build.
- To close: replace the constant with the at-cap `retained_bytes()` reading described under Defect 1. The equality form is preferred.
- The two nits can ride along.
