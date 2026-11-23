# F-242 step 7 native, independent review pass 5

Scope: (a) the coordinator's merge of the slice 6 session work into the step 7 worktree, and (b) GLM's change that charges the folder viewer's MPEG-2 source at the session's own `retained_bytes()`, which is meant to close pass 2's Defect 1.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`. The staged tree is `30352bb551ab4b8b5451acf5f9c431f6aaa97f81`.
- It was unchanged after every mutation. `git status` shows no unstaged change.
- GLM's diff, `git diff 2567287a 30352bb5`, touches `docs/lld/codecs.md` (+10 -4) and `examples/folder-viewer/src/video_source.rs` (+126 -93).

## Commands

All were run serially with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`. No browser was used.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 20 binaries, 574 passed |
| `cargo test -p ocelli-folder-viewer` | 101 | lib 254 passed, 2 failed. Both failures are the base-tree tests named in the brief |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | the same 2 lib failures. Every integration binary passes: 1, 38, 9, 36, 162, 1, 1 |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | clean. I touched both `lib.rs` files first, so both crates really were re-checked |
| `cargo fmt --all -- --check` | 0 | clean |
| `python3 scripts/prose_check.py` | 0 | 1644 files clean |
| `python3 scripts/prose_check.py --staged` | 0 | clean |

## 1. The merge: no loss

- The base is `e9fb85c8`.
  - Step 7 (`6478d826`) changed 22 files.
  - The s6 session (`d03d4c81`) changed 15 files.
  - Only `docs/lld/codecs.md` is in both, so the merge (`2567287a`) changes 36 files, as expected.
- Each of the other 35 files has the same blob in `2567287a` as on the side that changed it, checked with `git rev-parse <side>:<file>` against `2567287a:<file>`. Nothing from either side was lost or altered.
- **`docs/lld/codecs.md`.** I ran `git merge-file` over the base, step 7 and s6 copies. It merged with 0 conflicts, and the result is byte-identical to `2567287a:docs/lld/codecs.md`.
- The merged tree builds, and the step 7 folder viewer compiles and passes against the s6 session API. The clippy and test runs above show this.
- **Merge verdict: clean, with nothing lost.**

## 2. The charge

`video_source.rs:349` to `:372` and `mpeg2_bound` at `:457`.

- `retained` is read from `session.retained_bytes()` once `Mpeg2Session::open` succeeds.
  - The session's tables (`stream`, `display`, `headers`, `frames` and each frame's `pictures`) are not changed after `open`, so a single read is enough.
  - `retained_bytes` counts capacity times `size_of` for each of them.
  - `CodedFrame::fault` and `CodedPicture::structure` hold `VideoError`, which is `Copy` (`frame.fault.or_else` on a borrow at `session.rs:663`). So no record carries heap that the report misses.
- **The frame term, recomputed.** For the committed clip the coded size is 64 by 64, which is already a whole number of macroblocks.
  - One frame is 64 * 64 + 64 * 64 / 2 = 6,144 bytes.
  - Five frames are 30,720 bytes.
  - The visible planes are 4,096 + 2,048 = 6,144 bytes.
  - The term is 36,864, which matches the test's `5 * 6_144 + 6_144`.
  - `coded_size` comes from `headers.rs:88` to `:91` and uses the same rounding as `picture.rs:1188` to `:1214`, which `Frame::new` allocates from: mb_width * 16, then 16 or 32 rows for progressive or interlaced. MP4 reads it from the first sample's own sequence header (`mp4.rs:704`). 6.1.1.6 holds the size fixed, and the session refuses a change.
- **How many frames can be live: 5, so the multiplier is right.**
  - `DecodeState` holds `older` and `newer`, two `Frame`s (`session.rs:322`).
  - `Mpeg2Session::first` holds one `FirstField`, which owns a `Frame` (`picture.rs:164`).
  - The output frame is the folder viewer's `Mpeg2State::frame`.
  - During a second field picture, `decode` clones the first field's frame (`picture.rs:742`) while `first` still holds it. That gives older, newer, first, the clone being decoded, and out: **five**.
  - In the frame picture path `first` is None, so four are live. When the target is a reference, `out.clone_from` runs after the decode. `Frame`'s derived `clone_from` makes a full temporary, so out, the temporary, older and newer are four.
  - `current.older = current.newer.take()` drops the old `older` before the new frame is inserted.
  - No path exceeds 5.
- The planes `Vec` is reused at the visible size: 1.5 bytes per visible sample for I420, and 1 for MONOCHROME2, which the bound over-covers.
- **Casts and arithmetic.** The production path has no `as`. `usize::try_from` reads the coded size. Every sum and product is `checked_*`, and `retained_bytes` saturates, so `usize::MAX` reaches `checked_add` and is refused as `TooLarge`. `coded / 2` and `visible / 2` are exact, because coded is a multiple of 256 and the colour visible size is even.
- **Defect 1 (pass 2) is closed.**
  - The charge no longer copies private record layouts.
  - The capacity cause is now inside the session's report.
  - The count cause is closed by the s6 session's per-sample cap at `session.rs:1088` to `:1094`.
  - I measured it: the committed clip retains 17,786 bytes, and with the review's sample 1 really packed it retains 17,842 (+56, one capped extra picture record).
  - The codec test `a_sample_packed_with_picture_headers_is_refused_and_retains_little` catches removal of the cap (M4).

## 3. The packed-sample test

`video_source.rs:1167` to `:1250`. It does pack samples, but not the sample it describes, and it cannot detect what its name claims. See Smell 1.

## New findings

### Smell 1. The packed-sample fixture writes 44 bytes early and packs sample 0 as well as sample 1, and the test cannot tell whether the cap holds

`video_source.rs:1235` to `:1238`, the test at `:1167` to `:1192`.

- `stco`'s chunk offset is an absolute file offset, 44.
  - `first = chunk - mdat` subtracts the mdat payload start, also 44, so it gives 0.
  - `second = first + sizes[0]` = 1,465 is then used to index the whole file.
- Sample 1 really starts at file offset 44 + 1,465 = 1,509. The rewrite covers file bytes 1,465 to 2,396.
  - It overwrites the last 42 bytes of sample 0, the I-frame and the group's random access point. Sample 0 goes from 1 picture start code to 7.
  - It leaves the last 44 bytes of sample 1 as the original slice data. Sample 1 goes from 1 picture start code to 111.
  - The doc comment at `:1204` says "sample 1 rewritten, in place and to its own length". Neither half of that is true.
- I probed it with a temporary eprintln, restored afterwards.
  - As committed, presentation samples 0 to 5 are all refused, sample 0 included. The comment at `:1183`, "the clean samples before it still decode", is false.
  - With the offset corrected to `chunk + sizes[0]`, sample 0 decodes, samples 1 to 5 are refused, and retained is 17,842 instead of 17,898.
- The assertion `native.bound == native.retained_bytes() + frame_term` holds by construction for any file. With the cap removed from the session (M4), this test still passes. So "is charged at its real heap" is proved only by the codec's test, never by this one.
- Failure scenario:
  1. A later change drops or raises the session's cap. The codec test is the only guard.
  2. Someone then edits the codec test, believing the folder viewer test pins the cap.
  3. The packed-sample undercharge returns with every folder viewer test green.
  4. Separately, a reader trusts the comment and believes sample 0 of this fixture decodes. Any assertion later added on that basis ("the clean samples still decode") fails for a reason the fixture comment hides.
- What a fix would assert: that the packed file's `retained_bytes()` exceeds the clean file's by at most the capped record count, here exactly one `PICTURE_RECORD_BYTES`. That assertion goes red under M4.

### Nit 1. Nothing pins the frame term to the coded size rather than the visible size

`video_source.rs:360`.

- Both charge tests use the 64 by 64 clip, where coded and visible are equal.
- Mutation M5, which reads `visible_size` instead of `coded_size`, survives. Only the two base-tree failures remain red.
- The code is correct today.
- Failure scenario: a refactor that switches to the visible size undercharges a 1920 by 1080 stream by 5 * 1.5 * 1920 * 8 = 115,200 bytes, and stays green. An 8-row interlaced pad doubles that.

### Nit 2. `as usize` in the test helper where the file otherwise uses `try_from`

`video_source.rs:1227`, `:1229` and `:1234`.

- `u32 as usize` is lossless on every target this builds for, and clippy accepts it.
- CLAUDE.md asks a human to check every `as`, and the same test uses `u32::try_from` eight lines earlier.
- Failure scenario: none on 32- or 64-bit targets. This is a consistency nit only.

## Mutations

Each mutation was restored from a saved copy in the scratch directory and confirmed with `cmp`. I never used `git checkout`, `restore` or `stash`. The tree hash was unchanged afterwards.

| # | File | Mutation | Result |
|---|---|---|---|
| M1 | `video_source.rs:459` | frame multiplier 5 to 4 | **killed** by both charge tests |
| M1b | `video_source.rs:459` | frame multiplier 5 to 6 | **killed** by both charge tests |
| M2 | `video_source.rs:462` | `checked_add(retained)` to `checked_add(0)` | **killed** by both charge tests |
| M3 | `video_source.rs:461` | drop `visible / 2` | **killed** by both charge tests |
| M4 | `session.rs:1093` | remove the per-sample cap (`truncate(usize::MAX)`) | **survives** every folder viewer test (Smell 1). Killed by the codec's `a_sample_packed_with_picture_headers_is_refused_and_retains_little` |
| M5 | `video_source.rs:360` | `coded_size` to `visible_size` | **survives** (Nit 1) |
| M6 | `session.rs` `retained_bytes` | drop the pictures term | survives in the folder viewer, as its design intends. Killed by 2 codec tests |
| P1 | test probe | print the refusals, then correct the offset | confirms Smell 1's figures. This was a probe, not a mutation |

## Counts

**D 0, S 1, N 2.**

- The merge is clean, with nothing lost.
- Defect 1 is closed.
- The multiplier of 5 is right.
- Smell 1 is a test that describes and proves less than its name says.
