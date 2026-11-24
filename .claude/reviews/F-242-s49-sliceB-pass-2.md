# F-242 review, S49 slice B, pass 2

**Reviewed**: HEAD `648701e1` (fix round 1) on `work/f-242-glm-s49`, worktree `ocelli-wt/f242`, `git diff HEAD~1`. `git write-tree` before and after the pass: `6366d8499d305bef07bd716d9bdb4121b3662847`. `git diff --quiet HEAD` exit 0 at the end. Untracked `node_modules` and `tools/bench/node_modules` only, both present before the pass.
**Author / reviewer**: implementer another model (GLM per the operator's arrangement, not established from the tree). Reviewer Claude, independent of the slice and of pass 1.
**Result**: 1 defect, 0 smells, 4 nitpicks

Coordinator ruling taken as given: D2 is closed by deleting the native MONOCHROME2 test and citing `video.mjs`'s mono row and `preview.rs` near line 8720 as AC7's mono evidence.

## Commands and exits

`CARGO_TARGET_DIR=ocelli-wt/target-f242`, ffmpeg 9.0.2 at `/opt/homebrew/bin/ffmpeg`, `corpus/data` the pre-existing symlink to the canonical corpus.

| Command | Exit | Observation |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 591 passed, 0 failed, 1 ignored, the ignored one prints `ignored, requires the verified local corpus through bin/ocelli.sh gate corpus` |
| `cargo test -p ocelli-codec --test mpeg2_corpus_identity -- --ignored` | 0 | 1 passed in 233.58 s (debug) |
| same, `corpus/data` moved aside then restored | 101 | `video_mpeg2_es: the corpus stream is unreadable`, so an absent corpus fails under `--ignored` |
| `cargo run --release -p ocelli-codec --example mpeg2_divergence -- corpus` | 0 | six clips, every plane largest 0 mean 0.0000, worst frame 0 on every plane, `codes: ... 60 of 60` on all six, mono row `pix_fmt yuv420p` |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |
| `rustfmt --edition 2024 --check` on `examples/mpeg2_divergence.rs` and `tests/mpeg2_corpus_identity.rs` | 0 | clean |
| `bash -n bin/ocelli.sh` | 0 | |
| `bin/ocelli.sh gate corpus` | 1 | `FAIL: no interpreter can import the corpus decoders`, the worktree has no `.venv`. Environmental, not the slice |
| `OCELLI_PYTHON=<canonical>/.venv/bin/python bin/ocelli.sh gate corpus` | 0 | ALL GREEN. `ocelli-dicom` corpus 9 passed, then `mpeg2_corpus_identity` 1 passed in 241.23 s |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN |
| `python3 scripts/prose_check.py` | 0 | clean over 2011 files |

## Disposition of pass 1

| Pass 1 | Status | Evidence |
|---|---|---|
| D1 corpus skip swallowed | closed | Both early returns and `corpus_absent` deleted. The one remaining test carries `#[ignore = "requires the verified local corpus through bin/ocelli.sh gate corpus"]` (`mpeg2_corpus_identity.rs:285`), matching `ocelli-dicom/tests/corpus.rs`. `bin/ocelli.sh:596-597` chains it on `&&` after the `ocelli-dicom` test, and the gate run shows it executing. Absent corpus under `--ignored` exits 101 |
| D2 tautological mono test | closed per ruling | Test, `MONO_CLIP` and `PROGRESSIVE_CLIP` deleted. Module doc, plan AC7 bullet and LLD now cite `video.mjs` `monochrome2Case` (`video.mjs:275-329`, which hashes the identity-window reply against the gold's stored Y for frames 0, 7 and 31) and `preview.rs:8673` `colour_server_channels_and_held_window_survive_a_refusal`, whose `:8718-8720` asserts `X-Ocelli-Channels: 1`. Both exist under the cited names. See N2 |
| S1 mono measured against gray | closed | `pix_fmt` is `yuv420p` for every clip (`mpeg2_divergence.rs:272`), matching the mono gold's `decoder_argv`, read from the gold. The mono row compares Y and both chroma planes. Measured largest 0 on all three |
| S2 harness exit 0 on code disagreement | closed | Decoder mutation M1 now exits 1 naming frame 0 and this decoder. ffmpeg-side mutation M3 exits 1 naming frame 17 and ffmpeg. `clip_sha256` checked by `checked_gold` (`:245-259`), mutation M2 exits 1 |
| S3 D14 not named | closed | `docs/lld/codecs.md:3236` "recorded under D14" |
| N1 `part10_sha256` unread | closed | `assert_part10_digest` (`mpeg2_corpus_identity.rs:116-142`), mutations M5 and M6 red. See N1 below for its doc |
| N2 prose semicolon | closed | `:303-304` |
| N3 "Ignored by default", "beside" | closed | both rewritten |
| N4 tie names frame 59 | closed | `>=` at `mpeg2_divergence.rs:182` and `:186`, run prints frame 0. See N4 below |

Every number in the new LLD section (`codecs.md:3196-3290`) is one this run printed: the ffmpeg version line, the command, eighteen plane rows of 0, 0.0000, 0, frame 0, 0.0000, frame 0, and 60 of 60.

## Defects

### D1, the LLD still says the native frame-code check runs over six clips

**Where**: `docs/lld/codecs.md:3193-3194`, "AC7's native frame-code check over the six MPEG-2 corpus clips landed in S49 slice B and is recorded below." Written by slice B (`2b998cfd`), left by the fix round.
**What**: after the D2 deletion the suite covers the five colour clips (`COLOUR_CLIPS`, `mpeg2_corpus_identity.rs:51-59`), and the section it points to says so at `:3198-3199`. The pointer sentence two lines above is now false.
**Fix**: "the five colour MPEG-2 corpus clips", or drop the count.

## Smells

None.

## Nitpicks

- N1. `mpeg2_corpus_identity.rs:112-115` says the Part 10 check "pins the link ... the `.bin` is the encapsulated Pixel Data of the manifest row's `.dcm`, so a republished stream or a rewritten wrapper fails here". No code reads the `.dcm`'s Pixel Data, so the link holds only through the gold's two digests, and a republished stream fails at the earlier `clip_sha256` check, not here. "binds the wrapper to the same gold as the stream" says what it does. The basename lookup at `:128` takes the first match, and the manifest has duplicate basenames (`00000001.dcm`, `slice_000.dcm` and others), none of them MPEG-2 today.
- N2. `preview.rs:8718`'s `mono_frame(true)` is a still CT Image Storage MONOCHROME2 frame (`image_module`, `preview.rs:1764-1776`), not the MPEG-2 row. Under the ruling it is cited as AC7's native mono evidence. The prose describes it accurately ("a MONOCHROME2 frame"), but "pinned ... natively" at `codecs.md:3221`, plan `:457` and the module doc `:14` reads as the MPEG-2 file. "a still MONOCHROME2 frame" would prevent the misreading. The byte-for-byte Y evidence is `video.mjs`'s.
- N3. `gate corpus` now spends about 240 s in a debug build of this one suite, against 0.35 s for the `ocelli-dicom` corpus test it sits beside. Not wrong, worth knowing at sprint verify.
- N4. Surviving mutation M4, below. Reverting the tie-break leaves the harness at exit 0 and moves every "worst frame" to 59, contradicting the LLD's "at frame 0" columns. Nothing checks the harness's print against the LLD. Print-only, the run reproduced the recorded figures, so not blocking.

## Mutations

Files copied to `rev-f242d/orig/`, changed by a single-occurrence Python replace (`rev-f242d/mut.py`), run, copied back, `cmp` clean after each.

| # | File:line | Mutation | Suite | Result |
|---|---|---|---|---|
| M1 | `session.rs:621` | `display.get(sample)` to `get((sample + 1) % len)` | harness | exit 1, `frame 0's code reads 1 from this decoder` (S2 closed) |
| M2 | `mpeg2_divergence.rs:254` | digest `&bytes[1..]` | harness | exit 1, `the corpus stream does not match its gold digest` |
| M3 | `mpeg2_divergence.rs:337` | ffmpeg code plus 1 at frame 17 | harness | exit 1, `frame 17's code reads 18 from ffmpeg` |
| M4 | `mpeg2_divergence.rs:182` | `>=` back to `>` | harness | exit 0, worst frame 59 printed. Survives (N4) |
| M5 | `mpeg2_corpus_identity.rs:135` | Part 10 digest `&bytes[1..]` | identity `--ignored` | red, `the Part 10 file synthetic/video_mpeg2_es.dcm does not match its gold digest` |
| M6 | `mpeg2_corpus_identity.rs:128` | `base == name` to `base != name` | identity `--ignored` | red, picks `synthetic/cr_monochrome1.dcm` |
| A | `corpus/data` moved aside | absent corpus | identity `--ignored` | exit 101, unreadable stream |

## Counts

F-242 slice B pass 2: 1 defect, 0 smells, 4 nitpicks.

## Verdict

Not clean. Every pass 1 defect and smell is closed with observed evidence. One stale count in the LLD blocks. A pass 3 after the one-line fix.

## Limitations

- `gate corpus` needed `OCELLI_PYTHON` pointed at the canonical `.venv`, because the worktree has none. The gate's own logic was unchanged.
- No browser, GPU or wasm build was run. `video.mjs` and `preview.rs` were read, not executed, as the cited mono evidence.
