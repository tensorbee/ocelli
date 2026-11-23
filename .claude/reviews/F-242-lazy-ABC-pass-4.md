# F-242 lazy MPEG-2 module, slices A to C, pass 4, independent review

Reviewer: Claude, independent of the implementer (GLM). Date 2026-11-22.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7w`. `git write-tree` printed **`e27841fe30298d6fbf81972945f74d302566146d`** at the start and again after the last mutation. `git diff --quiet` was clean both times.
- GLM's round is `git diff 01b96b88 e27841fe`: 7 files. Code and tests are `video.rs` (+165), `video.mjs` (+60), `bin/ocelli.sh` (1 line), the identity generator and gold, and the new `identity_mpeg2.mp4`. The runbook diff is 1145 lines, and all but one of them are renumbering (see D2).
- I ran no browser suite and no wasm-pack. I did not re-measure the coordinator's figures: pkg-mpeg2 at 3,176,221 bytes and 93 of 93 browser checks.

## Commands and exit codes

All ran serially. Host used `CARGO_TARGET_DIR=.../target`. wasm32 used `.../target-wasm` with `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`. Python was `/Users/atulsharma/Documents/projects/tensorbee/ocelli/.venv/bin/python`.

| Command | Exit | Note |
|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 | lib 232, committed_shape_independent 5 |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 | lib 242 (pass 3 had 239, plus the three new tests), committed_shape_independent 5 |
| host clippy, video-worker, `--all-targets -- -D warnings` | 0 | |
| host clippy, mpeg2-worker, `--all-targets -- -D warnings` | 0 | |
| wasm32 `cargo check`, video-worker | 0 | |
| wasm32 `cargo clippy --no-deps -- -D warnings`, video-worker | 0 | |
| wasm32 `cargo check`, mpeg2-worker | 0 | |
| wasm32 `cargo clippy --no-deps -- -D warnings`, mpeg2-worker | 0 | |
| `npx vitest run packages/core/src/video.test.ts packages/core/src/video.worker.test.ts` | 0 | 270 tests |
| `npx tsc --noEmit -p packages/core` | 0 | |
| `node --check packages/core/browser/video.mjs` | 0 | syntax only |
| `generate_identity.py` (verify, every clip) | 0 | "identity gold verified" |
| `generate_identity.py --clip identity_mpeg2.mp4` (verify) | 0 | |
| `scripts/prose_check.py` | 0 | 1644 files |
| `scripts/guard_census.py --check-runbook`, on the tree and on base `46cf1cf5` (a `git archive` in a scratch repo whose `write-tree` printed `46cf1cf5`) | 1 and 1 | **The two outputs are byte-identical**, 157 lines each |

## Pass 3 findings

| Pass 3 | Status | Evidence |
|---|---|---|
| D1 accepted colour unpinned | **Closed** for a stream that describes its colour. See S1 for the bare stream | `an_accepted_mpeg2_open_converts_one_pixel_in_its_own_studio_range` (`video.rs:4678`). X3 and a BT.709 matrix mutation are both killed |
| D2 runbook not regenerated | **Closed** | With row numbers stripped, the runbook differs from both `01b96b88` and the base `46cf1cf5` by exactly one added line, the `decode-graph.mpeg2-feature-absent` row. `--check-runbook` output is identical to the base's |
| S1 browser identity self-referential | **Closed** | See check 3 |
| S2 X5 and X7 unpinned | **Closed** | `an_open_refused_by_the_session_names_the_session` (`:4743`) and `the_mpeg2_refusal_display_carries_the_structure_name` (`:4771`). Both mutations are killed |
| N1 false comment about the clip's box | Closed | `video.rs:4590-4593` now names the agreeing `colr` at 11763 |
| N2 `gate --list` test row | Closed | `bin/ocelli.sh:60` names the two video suites |
| N3 design note offers `moduleUrl` for MPEG-2 | Closed | The note's point 4 now carries "Withdrawn by the lead after review pass 2 (S4)" |
| N4 Rust show skips `plan` | Open, as before | Unchanged and unreachable from the shell |

## Briefed checks

### 1. The hand-computed pixel

I inverted PS3.3 C.7.6.3.1.2's YBR_PARTIAL forward matrix (`.2568 .5041 .0979 / -.1482 -.2910 .4392 / .4392 -.3678 -.0714`) with numpy. The inverse is the test's matrix to nine places: `1.164415463, -0.000095036, 1.596001878 / 1.164415463, -0.391724564, -0.813013368 / 1.164415463, 2.017290682, -0.000135273`.

For Y 78, Cb 226 and Cr 157, I got **(118.468499657, 10.227363813, 269.884322675)**. That matches the test's (118.468, 10.227, 269.884). The X3 failure message confirms that the decoder hands the test exactly Y 78, Cb 226, Cr 157 for pixel 0 of sample 0.

For reference:
- The exact BT.601 rational inverse gives (118.4766, 10.2230, 269.8805), within 0.008.
- Full range gives (118.654, 23.568, 251.650), which is what X3 produced.
- BT.709 studio moves R to about 124.

**Stage.** `ybr_to_rgb` (`ocelli-pixel/src/color.rs:1559-1569`) applies no clamp, and `color.rs:1555-1558` makes that the conversion's contract. `VideoSource::convert` returns the unclamped `f32` commit form. So the test compares pre-clamp against pre-clamp, and B at 269.884 is the correct expectation. The test evaluates the same products in the same order as `ybr_to_rgb`, so `TOLERANCE` (1e-4, `video.rs:3048`) is safe in `f32` at 270, where one ULP is about 3e-5.

The literals were copied from `PARTIAL_RANGE` rather than derived independently, but my own inversion confirms each one. Cb 226 is far from neutral, so the green channel separates full range from studio by 13 levels.

### 2. The fixture

- **Synthetic.** `raw_frame` writes flat luma blocks and neutral chroma, and ffmpeg encodes them. The file starts `ftyp isom`, carries no `DICM` anywhere and no `colr` box, and nothing in its directory is DICOM.
- **Reproducible.** Verify mode passes for every clip and for `--clip identity_mpeg2.mp4`. The file's SHA-256 is `9d919045...c29c5`, which equals the gold's `sha256`. The generator's SHA-256 is `c2e69164...c650`, which equals `generator_sha256`.
- **B-frames.** ffprobe packets, decode order against pts in 512 units:

  `0(K) 1536 512 1024 3072(K) 2048 2560 4608(K) 3584 4096 5632(K) 5120`

  So the decode order is presentation 0, 3, 1, 2, 6, 4, 5, 9, 7, 8, 11, 10. ffprobe frames read `I B B P B B I B B I B I` in presentation order, with `has_b_frames=1` and `nb_frames=12`. The presentation order differs from the decode order.
- **Gold.** `identity_mpeg2.mp4` has 12 frames with `n` 0 to 11. `build` encodes `raw_frame(code)` for codes 0 to 11, and `verify_identity` reads every ffmpeg-decoded frame back as its own code. Frame n carries code n by construction.

### 3. The browser identity reader

- **Same reader as H.264.** The MPEG-2 case uses `readCodeSource("mpeg2canvas")` (`video.mjs:3047`), the same function the H.264 `waitforCode` uses (`:2733-2744`). It reads the R channel, takes the GOLD pattern's block means and picks the nearest level. The 30-frame wait in `shownCode` (`:3089-3096`) has the same shape as `waitforCode`.
- **Absolute check.** The expected code is the loop's own `index` (`:3127-3128`), and it is compared with the code embedded in the fixture's own pixels. It is no longer this build's sequential digest. A consistent wrong mapping f(index) now reads f(index)'s code and fails at stage `embedded`.
- **Distinctness.** The pairwise-distinct check (`:3117-3119`) closes the unchanged-exit hole I described in pass 3.
- **Robustness.** Chroma is neutral, so R equals 1.164 times (Y - 16) under either matrix. The levels read back as about 0, 85, 170 and 255, and each is nearest its own level.

### 4. The runbook

See D2 in the table above. Apart from renumbering, the only line the round adds is the `mpeg2-feature-absent` probe row, and `--check-runbook` reports nothing the base does not.

## Findings

### Defects

None.

### Smells

**S1. The colour a bare MPEG-2 stream (no sequence display extension) hands the transform is unpinned. That is exactly the browser fixture's path.**
`crates/ocelli-wasm/src/video.rs:1004-1010` (the MPEG-2 arm's `.map`) and `:1044` (`with_video_colour(colour)`). The unpinned claim is at `:4628-4631`.

MA2 appends `.or(Some(VideoColour { matrix_coefficients: 1, full_range: true }))` to the MPEG-2 arm. That only touches a stream whose `stream_colour` is `None`, and all 242 mpeg2-worker tests pass. The comment at `:4628-4631` says "a stream with no sequence display extension converts with the inferred BT.601, matrix 6, whose range is still studio". The test beside it only checks that such a stream opens or is refused.

The browser case would not see it either, by my reasoning, since I did not run it:
- `identity_mpeg2.mp4` has no sequence display extension (extension ids 1 and 8 only) and no `colr`, so it takes this path.
- With neutral chroma, full range gives R = Y. The four levels then read back exactly, so the codes still match and the digests stay distinct.

Failure scenario: an ffmpeg-made MPEG-2 file usually has no colour description. A refactor of the open's colour mapping gives the absent-description arm a default, for example a reading of H.262's Table 6-9 default, or a full-range fallback. Every such file in the browser is then converted with the wrong range or matrix, and every suite stays green. This is pass 3 D1's own class, and pass 3's remedy named "the bare-stream variant" alongside the fixture.

Remedy: run the same one-pixel comparison over `without_display_extension(mpeg2_stream())`, which the colour test already builds at `:4633`. Pixel 0 keeps Cb 226 and Cr 157, so full range or BT.709 would both go red. With `with_colr(&bare, 2, false)`, or with the agreeing box as it is, the open is accepted.

### Nits

- **N1.** `crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py:36-42`. The docstring says "the consumer tests compare the browser's decoded planes against these digests byte for byte, AC12". It then introduces the MPEG-2 clip without saying that its digests are only ffmpeg's decode. H.262 does not define IDCT output exactly, so these digests are not a conformance reference, and no consumer reads them today: `video.mjs:473` reads only the frame count. One sentence would stop a later AC12-style loop from comparing Ocelli's MPEG-2 planes byte for byte against them.
- **N2.** Carried from pass 3 N4 (pass 2 N2): a Rust producer can skip `plan`. It is unchanged and unreachable from the shell.

## Mutations

Each file was copied to `scratchpad/f242-lazy-review-4/saved/` and mutated once by an exact single-occurrence replace. After the run it was restored with `cp` and confirmed with `cmp`. I used no git checkout, restore or stash. Rust mutations ran the mpeg2-worker lib suite. Fixture mutations ran the generator's verify mode.

| # | Mutation | Result |
|---|---|---|
| X3 | MPEG-2 arm `full_range: true` | **killed**, `an_accepted_mpeg2_open_converts_one_pixel...`, (118.654, 23.568, 251.650) against (118.468, 10.227, 269.884) |
| X5 | `Mpeg2Session::open` refusal maps to the literal `"something"` | **killed**, `an_open_refused_by_the_session_names_the_session` |
| X7 | `Display` for `Mpeg2` drops `{name}` | **killed**, `the_mpeg2_refusal_display_carries_the_structure_name` |
| MB (mine) | MPEG-2 arm `matrix_coefficients: 1` (BT.709) | **killed**, the pixel test |
| MA2 (mine) | MPEG-2 arm `.or(Some(VideoColour { matrix_coefficients: 1, full_range: true }))` for an absent description | **survived** (S1) |
| MC (mine) | gold: the MPEG-2 clip's last frame `"n": 11` becomes `10` (an expected code) | **killed**, verify: "the rebuilt identity_mpeg2.mp4 does not match the recorded gold" |
| MD (mine) | generator: the MPEG-2 clip codes 11 frames, not 12 | **killed**, verify, same message |
| ME (mine) | generator: frame n carries code n + 1 (an off-by-one in the embedded identity) | **killed**, verify: "frame 0 reads back as 1" |

An aside on MC's first attempt: the gold's frame-11 luma digest occurs five times, because flat blocks decode identically across codecs. So I anchored the replace on the MPEG-2 entry's trailing `sha256` to keep it to one occurrence.

8 mutations: 7 killed, 1 survived.

**Browser-only mutations for the coordinator (not run):**
- **B1, the decisive one.** In `video_glue.rs` `show_rust`, decode the sample's decode-order position (`decode_index`) while the landing keeps `index`. That is a consistent wrong mapping. Expect the S2 case red at stage `embedded`: the sequential digests are self-consistent, so the old case would have passed, and only the new absolute check catches it. If it goes red at `identity` or `shuffled` instead, the embedded check has not been shown to be load-bearing.
- **B2.** In `video.mjs:3127`, replace `shownCode(index)` with `shownCode(readCode())`, which compares the code with itself. Expect it to stay green. That shows the absolute anchor is the expected `index` and nothing else.
- **B3.** MA2 in the browser. I expect it to survive (S1). If the coordinator measures it red, S1 downgrades to a host-only gap.

## Counts

**Defects 0, Smells 1, Nits 2.**

## Verdict

**Not clean, on one smell.**

The round closes every pass 3 finding it was asked to close:
- **D1:** the hand-computed BT.601 studio pixel is right to nine places against PS3.3 C.7.6.3.1.2. It compares pre-clamp, consistent with the conversion's unclamped contract, and kills X3 and a BT.709 swap.
- **D2:** the runbook adds exactly the one probe row, and the census output equals the base's.
- **S1:** the browser case is now absolute, anchored on codes 0 to 11 embedded in a synthetic, reproducible fixture that really has B-frames, and read by the H.264 cases' own reader.
- **S2:** X5 and X7 are killed.

What remains is S1 of this pass: the absent-description arm's colour, which is the browser fixture's own path, can change with every suite green. One more pixel assertion over the bare variant the test file already builds would close it. If the lead rules the bare arm out of this story's scope, nothing else blocks closing the lazy module.
