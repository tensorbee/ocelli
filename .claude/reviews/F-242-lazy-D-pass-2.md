# F-242 lazy MPEG-2 module, slice D (MONOCHROME2 in the browser), review pass 2

Reviewer: independent, microscope, adversarial. Nothing was fixed.

- Worktree: `/private/tmp/ocelli-s48-f242-s7w`
- Tree: `57b4bfe65f2f158b386a2f090afbe7639e3f2253` (`git write-tree`, the same before and after the mutations, and `git diff` against the index is empty)
- Diff: `git diff 40ff2b6e 57b4bfe6`, 9 files, +417 / -48

## Commands

Host runs used `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7w/target`. wasm32 runs used `target-wasm` with `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`. All ran serially. No browser suite and no wasm-pack.

| Command | Exit |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 (232 passed, no warnings) |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 (251 passed) |
| `cargo clippy -p ocelli-wasm --no-default-features --features video-worker --all-targets -- -D warnings` | 0 |
| `cargo clippy -p ocelli-wasm --no-default-features --features mpeg2-worker --all-targets -- -D warnings` | 0 |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker` | 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker --no-deps -- -D warnings` | 0 |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features mpeg2-worker` | 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features mpeg2-worker --no-deps -- -D warnings` | 0 |
| `npx vitest run packages/core/src/video.test.ts` | 0 (220 passed) |
| `npx tsc --build` | 0 |
| `python3 scripts/prose_check.py` | 0 |

## The coordinator's checks

**Location path lengths.** 42 is `crates/ocelli-wasm/src/video/video_glue.rs`, 33 is `session.rs`, 31 is `video.rs`, 44 is `crates/ocelli-wasm/src/video/query_engine.rs` and 38 is `crates/ocelli-viewport/src/commands.rs`. The commands.rs change is three doc lines inside the `try_video` comment, so every later panic site shifts by three lines and nothing else moves. The query_engine.rs plain-build changes are module and item docs, the cfg-gated `Monochrome` variants and arms, the cfg-gated test import, and two or-pattern match arms split into separate arms with the same right-hand side. That split is plain-build code, but it is equivalent.

**The plain build compiles no new code.** In session.rs the one-sample branch (`:213-216`) is `#[cfg(feature = "mpeg2-worker")]`. The `pixels`/`samples` chain above it was rewritten into two bindings. That is plain-build code too, but it computes the same `columns * rows * 3` with the same checked arithmetic. In query_engine.rs every `Monochrome` variant (`:173`, `:202`, `:495`), the `validate_frame` check (`:241`), the four match arms (`:276`, `:815`, `:898`, `:910`) and the test import (`:1169`) are cfg-gated. In ocelli-viewport only docs changed. The plain pkg-video is the same size as the reference, with only Location bytes differing, which fits equivalent codegen.

**Where the named refusal fires.** The plain build has no `Monochrome` variant. In the mpeg2 build it fires when `samples.len() == width * height`, after the generic length check has already failed. Only `land_luma` writes a one-sample frame into a video session, and only for `source.monochrome2()` (MPEG-2 with an instance declaring one sample per pixel). H.264, HEVC and colour MPEG-2 commit through `commit_converted`, which writes three samples. A 1 by 1 colour frame has three samples, and a zero-pixel frame never reaches the branch. The video worker never calls the JS-exported `commit_selected_frame` (`video.worker.ts` scrolls and lets the Rust glue commit). So nothing but a MONOCHROME2 video reaches the refusal today. It is keyed on shape and not on the source, so this holds only while that stays true. The comment at `query_engine.rs:197-201` says as much.

**Does the held-frame test count decodes?** No. See S1 below. It goes red when the predicate is wrong (M10), but its two counters are bumped by the test itself inside `if !held_frame_committed(..)`, so it is a check of the predicate written out as a count.

## Pass 1 findings

| Pass 1 | Status | Evidence |
|---|---|---|
| D1 | **Closed**, with S1 and S2 below as residue | `has_committed_video_frame` admits the one-sample commit in the mpeg2 build. The end-to-end query test now gets to the engine with `committed_frame: Some`. M10, M5b and M6 all go red. |
| D2 | **Closed** | `open_mpeg2` exempts a one-sample instance from the odd-size refusal, and `decode_rust` crops through `visible_luma` for `monochrome2()`. The 63 by 64 test commits the reference luma crop bit for bit. The colour control still refuses (R4). |
| D3 | **Closed** | The import is cfg-gated, and video-worker host clippy and test are clean. |
| S1 | **Closed** | README, use.html and more.html now say an instance or DICOMweb input opens with the MPEG-2 build as `moduleUrl`, and a stream uses `mpeg2ModuleUrl`. That matches `loadVideo` (`video.ts:3045-3062`). |
| S2 | **Closed**, with S3 below as residue | `a_monochrome2_draw_through_the_video_viewport_displays_the_stored_values` runs on `Session::open_video`, sets LINEAR c 128 w 256 by command, and asserts (78,78,78,255) and (16,16,16,255). The test is correct under PS3.3 C.11.2.1.2.1. M7 goes red. |
| N1 | **Closed** | `readMetadata` refuses any other photometric with a named TypeError, and there is a test. The throw sits where the existing disagreement-shape throws already sit. |
| N2 | **Closed** | The commands.rs `try_video` doc, the `session.rs` predicate doc, the `draw_settled_committed` doc and the query_engine module doc are all updated. |
| N3 | **Closed** | All three user docs state the raw-open limit. See N1 below for one wording issue. |

## New findings

### S1. Smell: the held-frame test's decode and commit counters cannot observe a decode

`video.rs:4865-4910`. `decode_to_calls` and `commit_calls` go up only inside `if !super::held_frame_committed(..)`, and the test bumps them itself. Nothing counts a real `decode_to` on the source or a real commit on the session, so the test is `assert!(held_frame_committed(&session, Some(0), 0, epoch))` with extra steps. The doc says "the test counts them", which claims more than the test checks. It is still useful, because it is the only test that goes red under M10. But if the glue at `video_glue.rs:951-960` stopped using `held_frame_committed`, or `held_frame_answers` changed, this test would not notice. A real count would need a decode counter on `VideoSource` or `Mpeg2Session`, or a straight predicate assertion with an honest name.

### S2. Smell: no test pins the named Monochrome refusal

Mutation R1 deletes the `validate_frame` one-sample check (`query_engine.rs:242`, `if false && ..`). The frame then falls through to `FrameRefusal::SampleShape`, which maps to the same code 21, and all 251 mpeg2-worker tests stay green. D1 asked for an explicit named refusal. The code has one, but no test can tell it apart from the generic shape refusal that pass 1 flagged as accidental. Both the unit test and the end-to-end test check only the wire code. A unit test that asserts `evaluate_point` returns `Err(PointRefusal::Monochrome)` on a one-sample context, and `SampleShape` on a two-sample context, would pin it.

### S3. Smell: the S2 draw test finds its pixels by the values it is meant to check

`video.rs:5083-5092` finds "a stored 78" and "a studio-black 16" by searching `session.stored_samples()` after the commit, not the decoded Y plane. Mutation M7r range-expands with rounding, `((y - 16) * 255 / 219).round().clamp(0, 255)`, so some committed values are still exactly 78 and 16, and the draw test stays green. Only the two commit tests go red. Its message "studio black 16 stays 16: the commit is not range-expanded" therefore claims more than the test checks. The test pins that the window is the identity on whatever was committed. Under the plain M7 it goes red only because `unreachable!` fires when no 78.0 exists, not through its own assertion. The commit tests cover the behaviour, so this is a smell. The fix is to find the pixel positions from the codec's own `visible_luma` crop of frame 0.

### N1. Nit: "A raw stream open carries no photometric"

README:335, use.html:535, more.html:184. In the mpeg2 build the raw open's metadata does carry `"photometric":"YBR_PARTIAL_420"` (`video.rs:1699-1709`). The sentence means the stream has no photometric declaration, and "carries no photometric declaration" would say that without the ambiguity.

### Observation, not counted

R5 shows the viewport-id check in the new one-sample branch of `has_committed_video_frame` is not pinned. R5c shows the colour branch's identical check is not pinned either, so this gap was there before this round and was not created by it. `land_luma` always writes the session's own viewport id, so the arm cannot be reached through slice D.

## Mutations

Each one was applied with sed to a file saved in the scratch directory, run with `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker --lib`, then copied back from the saved file and checked with `cmp`. All three files cmp equal at the end, and the tree hash is unchanged.

| # | File | Mutation | Result |
|---|---|---|---|
| M10 | session.rs:214 | one-sample admission disabled (`if false && ..`), so the pass 1 state is back | **red**: `a_monochrome2_re_show_of_the_shown_index_answers_the_held_frame`. The end-to-end query test stays green, because it falls back to FrameUnavailable 21. |
| M5b | query_engine.rs:899 | Point `Monochrome` maps to InvalidQuery | **red**: the unit test and the end-to-end mono query test |
| M5b-region | query_engine.rs:911 | Region `Monochrome` maps to InvalidQuery | **red**: the same two tests |
| M5b-orig | query_engine.rs:900 | pass 1's form: Point `SampleShape` maps to InvalidQuery | red: `a_short_sample_buffer_refuses_21_without_reading_pixels`. Mono is no longer on this arm. |
| M6 | query_engine.rs:235 | engine admits a one-sample buffer (`!= expected && != pixels`) | **red**: the unit test and the end-to-end mono query test |
| M7 | video.rs:2345 | land_luma range-expands, `(y - 16) * 255 / 219` | **red**: the draw test (through `unreachable!`), the colour-file Y-plane test, the odd-size test |
| M7r (own) | video.rs:2345 | rounded range expansion | red: the colour-file Y-plane test and the odd-size test. **The draw test stays green** (S3). |
| R1 (own) | query_engine.rs:242 | named Monochrome check disabled | **all green** (S2) |
| R2 (own) | video.rs:1144 | the mono exemption never matches (`samples_per_pixel == 0`) | red: odd-size test |
| R3 (own) | video.rs:1230 | decode_rust's mono branch disabled, so the source falls back to `visible_i420` | red: odd-size test |
| R4 (own) | video.rs:1144 | `let mono = true`, which exempts colour too | red: `an_odd_visible_size_refuses_at_open_by_name` |
| R5 (own) | session.rs:215 | mono branch ignores the viewport id | all green (observation, not new in this round, see R5c) |
| R5c (own) | session.rs:218 | colour branch ignores the viewport id | all green (pre-existing) |

## Counts

Defects 0, Smells 3, Nits 1.

## Verdict

**Not clean.** All eight pass 1 findings are closed and no defect remains. The three smells are all test-strength gaps: the held-frame counters count nothing real (S1), the named Monochrome refusal can be deleted with every test green (S2), and the draw test finds its pixels by the values it is checking (S3). Each needs a test change only, and no production change. The nit is one wording fix in three docs.
