# F-242 review, S49 slice B, pass 1

**Reviewed**: HEAD `2b998cfd` on `work/f-242-glm-s49`, worktree `ocelli-wt/f242`, `git diff HEAD~1`. `git write-tree` before and after the pass: `e37088af1bfe1a8b63540f01f2643ba3ecbcc311`. No unstaged tracked paths (`git diff --quiet HEAD` exit 0 at the end).
**Author / reviewer**: implementer another model (GLM per the operator's arrangement, not established from the tree). Reviewer Claude, independent of the slice.
**Result**: 2 defects, 3 smells, 4 nitpicks

`corpus/data` was already a symlink to the canonical corpus when the pass began (created 11:00), so it was left in place.

## Acceptance challenged

- AC7, frame codes. Decoder mutations rather than reading the test: a decoder that labels sample n with frame n+1, one that swaps a field picture's row placement, one that swaps the field DCT's row mapping, and an order-dependent decoder that returns frames sequentially whatever sample is asked for. Each was expected red, and each was.
- AC7, shuffle. Under the order-dependent decoder the shuffled walk is red and an index-order walk is green, so the shuffle is load-bearing. The Rust LCG was checked against `video.mjs` `shuffled` by arithmetic: `Math.imul` plus `>>> 0` is `(a*s + c) mod 2^32`, and the masked `usize` wrap is the same.
- AC7, MONOCHROME2. A luma corruption below the marker block (plus 9 on rows 300 to 399) leaves the mono test green, see D2.
- AC7, the stream as the wrapper's payload. Parsed all six `.dcm` files' encapsulated Pixel Data by hand: each file's SHA-256 equals its gold's `part10_sha256`, and each `.bin` equals the concatenated fragments after the Basic Offset Table, byte for byte for `ts` and `ps` and with the one PS3.5 trailing zero pad byte for the four odd-length ES clips. True today, not proven by the test, N1.
- AC9. Ran the harness with the LLD's command and compared every printed number with the LLD. Recomputed the MONOCHROME2 row's claim independently with ffmpeg and Python.
- The H2b assertion against the pass 3 mutation.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `cargo test --release -p ocelli-codec --test mpeg2_corpus_identity` | HEAD tree, corpus via symlink | now | 0, 2 passed |
| same, `corpus/data` renamed away | HEAD tree, no corpus | now | 0, 2 passed reported `ok`, no reason visible (D1) |
| `cargo run --release -p ocelli-codec --example mpeg2_divergence -- corpus` | HEAD tree, ffmpeg 9.0.2 at `/opt/homebrew/bin/ffmpeg` | now | 0, every LLD number reproduced |
| ffmpeg yuv420p and gray of `video_mpeg2_es_mono2.bin`, and yuv420p of `video_mpeg2_es.bin`, compared in Python | corpus streams | now | Y largest 20, mean 2.06107, mono yuv420p output equals progressive yuv420p output |
| `cargo test -p ocelli-codec` | HEAD tree | now | 0, 593 passed, 0 failed, 0 ignored |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | HEAD tree | now | 0, lib 232 passed |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | HEAD tree | now | 0, lib 252 passed |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | HEAD tree | now | 0 |
| `rustfmt --edition 2024 --check` on the two new files and `video.rs` | HEAD tree, repo `rustfmt.toml` | now | 0 and 0 |
| `bin/ocelli.sh gate docs` | HEAD tree | now | 0, ALL GREEN |
| `bin/ocelli.sh gate licences` | HEAD tree | now | 0, 73 tests OK, ALL GREEN |
| `python3 scripts/prose_check.py` | HEAD tree | now | 0, clean over 2010 files |

## Defects

### D1, a missing corpus passes as `ok` with its reason swallowed

**Where**: `crates/ocelli-codec/tests/mpeg2_corpus_identity.rs:70-80`, `:260-262`, `:296-298`. Prose at `docs/lld/codecs.md` (new section, "The table skips with a named reason only when `corpus/data` is absent, never silently") and the test's own doc at `:70-71`.
**What**: when `corpus/data` is absent both tests `eprintln!` a reason and return `Ok(())`. libtest captures stderr of a passing test, so the run prints `test ... ok` and `2 passed; 0 ignored`, and the reason is never shown. The floor, which has no corpus, counts both as passing AC7 coverage.
**Why it is wrong**: the LLD sentence and the doc comment claim the opposite of the observed behaviour. The repository's convention for corpus tests is `#[ignore = "requires the verified local corpus through bin/ocelli.sh gate corpus"]` (`crates/ocelli-dicom/tests/corpus.rs:39`), which reports `ignored` with its reason and is run by `gate corpus` (`bin/ocelli.sh:596`).
**Evidence**: `mv corpus/data corpus/data.revoff`, run, restore. Output `test every_colour_clip_... ok`, `test the_monochrome2_clip_... ok`, `test result: ok. 2 passed; 0 failed; 0 ignored`, no `skipped:` line.
**Scope and regression**: present on HEAD. Smallest fix: mark both `#[ignore = "..."]` with the reason, drop the early return so an absent corpus fails when the test is asked for, and add the suite to `gate corpus` beside the `ocelli-dicom` one. Then correct the two sentences.

### D2, the MONOCHROME2 Y-plane test cannot fail on any decoder change and names a chain it never runs

**Where**: `crates/ocelli-codec/tests/mpeg2_corpus_identity.rs:290-348`, doc at `:290-293` ("any difference would be the monochrome chain's own doing"), module doc `:4-5`. Restated in the plan's AC7 bullet ("pins the MONOCHROME2 clip's Y plane") and in the LLD.
**What**: both gold files record the same `clip_sha256` (`becef720...`), so the test feeds byte-identical streams through the same `Mpeg2Session::open(&table, &bytes)`, which takes no photometric input. The equality is a determinism check of one decode run twice. No monochrome chain is in the path, so the doc sentence is false, and the AC7 clause it is counted against ("A MONOCHROME2 file ... through the monochrome chain") is about the file's photometric route, which this test never reaches.
**Why it is wrong**: microscope section 2, a test that passes both ways is a defect. Plan AC7, the mono clause names the file and the chain.
**Evidence**: mutation Y1 (decoder adds 9 to every luma sample of rows 300 to 399) leaves `the_monochrome2_clip_y_plane_equals_the_progressive_colour_clip_y_plane` green.
**Scope and regression**: present on HEAD. The chain itself is exercised by `examples/folder-viewer/tests/browser/video.mjs` `monochrome2Case`, so the clause may hold elsewhere, but this test adds nothing to it. Smallest fix: delete the false sentence and stop citing this test as the mono clause's pin, or move the check to a test that opens both `.dcm` files through `ocelli_dicom::frame_open::video_stream` and the MONOCHROME2 route.

## Smells

### S1, AC9's MONOCHROME2 row measures ffmpeg's swscale, not its decoder

**Where**: `crates/ocelli-codec/examples/mpeg2_divergence.rs:235-236`, LLD table row `video_mpeg2_es_mono2 | 20 | 2.0611`.
**Trigger**: the harness asks ffmpeg for `-pix_fmt gray` for the mono clip. The gold's own `decoder_argv` for that clip is `yuv420p`, as for every other clip, and AC9 reads "against ffmpeg's decoded planes". `gray` is a range-expanding conversion of the decoded Y plane.
**Expected / actual**: expected the Y plane of ffmpeg's yuv420p output, which the reviewer measured equal to the progressive clip's output byte for byte, hence largest 0. Actual largest 20, mean 2.0611, a conversion baseline that hides decoder error. Under Y1 the colour rows moved from 0 to 9 and the mono row stayed at largest 20. The LLD explains the substitution and every number in it is true (reproduced 20 and 2.06107), but the AC9 row for this clip rests on an argument rather than a measurement, and its per-frame figures (worst largest 20 at frame 59, worst mean 2.0741 at frame 51) are not recorded where the plan says per-frame figures are.
**Smallest regression**: use the gold's command unchanged for all six clips and compare the first `width*height` bytes of each yuv420p frame for the mono clip, then delete the explanatory paragraph.

### S2, the harness exits 0 when frame codes disagree

**Where**: `crates/ocelli-codec/examples/mpeg2_divergence.rs:277-315`, `:337-341`.
**Trigger**: decoder mutation M1 (sample n shows frame n+1).
**Expected / actual**: expected a refusal, since AC9 requires "the frame code read back exactly from every frame". Actual exit 0, the `codes:` summary line silently absent on all six clips (`grep -c codes:` gives 0), only per-frame rows and a largest 219 betray it. A recorded run could omit the line and nobody would notice. The harness also never checks `clip_sha256`, which the test does.
**Smallest regression**: return `Err` naming the first mismatching frame, and check the stream digest against the gold before decoding.

### S3, the plan's AC9 bullet says the record is "under D14", and the new LLD section never names D14

**Where**: `.claude/plans/F-242-design.md:441-446`, `docs/lld/codecs.md` new section `### AC7 and AC9 measured natively, S49 slice B`.
**Trigger**: `grep -n D14 docs/lld/codecs.md` near the section finds only the earlier line 3193, which is about a different measurement.
**Expected / actual**: AC9 says "Recorded under D14". The section states measured divergence in substance but not the decision it is recorded under. One clause fixes it.

## Nitpicks

- N1. `mpeg2_corpus_identity.rs:13-17` says the table decodes "the stream the row embeds", and `clip_sha256` binds the `.bin` to the gold only. `part10_sha256` is never read. The reviewer verified the link holds today (see Acceptance). A cheap pin: check the `.dcm`'s SHA-256 against `part10_sha256`. Judgement on AC7: the frame-code clause is met as a decoder property, and the Part 10 route stays covered by `video.mjs` and `video_source.rs`.
- N2. `mpeg2_corpus_identity.rs:278`, a prose semicolon in the comment `The browser's state is a u32; the mask`. Outside `prose_check.py`'s scope but inside CLAUDE.md's rule.
- N3. `mpeg2_divergence.rs:11` says the example is "Ignored by default", which is not a Cargo state for an example, and `:19-20` and `mpeg2_corpus_identity.rs:65` put `corpus` "beside" the workspace root and "beside the crate", where it is under the workspace root.
- N4. `PlaneRecords::record` replaces on ties, so an all-zero plane reports its worst frame as 59. Report the first frame or say "no frame".

## Mutations

Each file copied to `rev-f242c/orig/`, changed by a single-occurrence Python replace, the suite run, copied back, `cmp` clean.

| # | File:line | Mutation | Suite | Result |
|---|---|---|---|---|
| M1 | `session.rs:621` | `display.get(sample)` to `get((sample + 1) % len)` | identity test, harness | test red both (`sample 0 shows code 1`). Harness exit 0, no `codes:` line (S2) |
| F1 | `picture.rs:653-654` | Top and Bottom parity labels swapped | identity test | green. Equivalent on the all-intra field clip, since row placement reads `params.structure` and no reference is selected. Not a slice defect |
| F1b | `picture.rs:3157-3158` | field-picture frame line 2l and 2l+1 swapped | identity test | red, `video_mpeg2_es_fields: ... parity 0 means 156` |
| F2 | `picture.rs:3192-3193` | field DCT row mapping swapped | identity test | red, `video_mpeg2_es_interlaced: ... parity 0 means 156` |
| O1 | `session.rs:621` | sequential decoder ignoring `sample` (static counter) | identity test, `--test-threads=1` | red, `sample 30 shows code 0` |
| O1+T | O1 plus test walks `0..count` | index order | identity test | green, so the shuffle is what kills O1 |
| T | test walks `0..count` | index order, correct decoder | identity test | green (expected) |
| Y1 | `session.rs` `decode_to` wrapper | plus 9 on luma rows 300 to 399 | identity test, harness | both tests green (D2). Harness colour rows largest 9, mono row unchanged at 20 (S1) |
| H2b | `video.rs:1861` | `shown == Some(index)` to `shown.is_some()` | video-worker and mpeg2-worker lib | red in both, `a_held_video_requires_the_actual_committed_selection` at `video.rs:7460` |

## Verified clean

- The marker reader at both copies matches `generate_identity.py`'s paragraph and `scripts/video_synth.py:127`'s central 8 by 8, levels 16, 89, 162 and 235, most significant pair first.
- The field band constants and start rows match `scripts/video_synth.py:38-42` and `_assert_interlace_band` (luma 64, chroma 32, 100 and 156 within 12).
- Gold `identity` equals `n` equals the index for all 60 frames of all six clips.
- The harness compares the same frames, reading each frame's code from both decodes, per plane per frame largest and mean, and the clip mean is the mean of equal-size frame means. Overflow is checked. Every LLD figure, the ffmpeg version line and the command are the harness's own output.
- The LLD claims about the mono clip: equal gold digests, progressive largest 0, ffmpeg yuv420p luma against gray largest 20 and mean 2.0611, all reproduced.
- The plan's slice A bullet now names `video.mjs`'s MONOCHROME2 row, which exists at `video.mjs:275-329`, and closes pass 3 N2. The H2b comment's "review pass 3 N1" matches that record.
- `serde_json` is a workspace dependency already in the graph, and the licences gate is green.

## Limitations and handoff

- No GPU, browser or wasm build was exercised. The ocelli-wasm suites are the native lib tests.
- AC5, AC14 and the rest of the carried list are outside this slice.
- The field clip is all-intra (`gop 1`), so field-parity reference selection (F1) is unexercised by the corpus. Noted, not this slice's.
- Next owner: the implementer fixes D1, D2, S1 to S3, then a fresh independent pass.
