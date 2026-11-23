# F-242 step 7, slices 7a to 7c, independent review pass 1

Reviewer: independent microscope pass, adversarial. Nothing was fixed.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`, HEAD 5f74e39a (throwaway).
- `git write-tree` gives d8c245e3796dc2a95c96a64601cc9644459c3109, the tree under review, checked again after every mutation and the probe.
- Diff `git diff --cached 5f74e39a`, 15 files, +1426 and -57.
- Base for comparison: `git archive 5f74e39a` into the reviewer scratch, with its own target dir.

## Commands

Commands ran one at a time, with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target` for the change.

| Command | Change | Base | Verdict |
|---|---|---|---|
| `cargo test -p ocelli-codec` | exit 0, 546 passed, 0 failed, includes the 4 `mpeg2_output` tests | not needed, change is green | clean |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | exit 101, lib 244 passed and 2 failed, every integration binary green | exit 101, lib 237 passed and 2 failed | the same 2 names fail on both (`a_body_is_inflight_while_read_and_not_twice_once_cached`, `native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers`). There are 7 new tests and all pass. Nothing fails on the change that passes on the base |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 | | clean |
| `cargo fmt --all -- --check` | exit 0 | | clean |
| `npx vitest run` (`npm run test`) | exit 1, 182 failed | exit 1, 182 failed | compared by file and full name: 0 fail on the change but not the base, and 0 the other way. 6 new tests, all pass. See the note below |
| `python3 scripts/prose_check.py` | exit 0, clean over 1644 files | | clean |

The vitest note: in the worktree, 13 suites (viewer-react, packages/react, `mark-documents.test.ts`, 102 tests) could not resolve the built `@ocelli/core` entry, and the failure reproduced on a second run. The base copy loaded them.

The cause is the worktree's own `node_modules`. Its `@ocelli/core` links to the worktree's `packages/core`, which has no `dist` build. The base copy used the canonical `node_modules`, whose `packages/core/dist` exists.

So this comes from the build state, not from the change. Those suites import the built `dist`, never the changed `src` files. Every suite that does load agrees by name with the base.

I removed the stray symlink my setup had left inside the worktree's `node_modules`.

No browser suite was run.

## Findings

### Defect 1. An MP4 `colr` box gives an MPEG-2 track a full range and a matrix, which plan item 4 and the lead ruling forbid

- `examples/folder-viewer/src/video_source.rs:168` and `:180` pass `config.colour` and its `full_range` into `with_video_colour` unchanged.
- For an MP4 whose MPEG-2 stream has no sequence_display_extension, `crates/ocelli-codec/src/video/mp4.rs:504` (`(None, colr) => colr`) makes `config.colour` the `colr` box's own description. That includes the nclx full_range flag and the box's matrix_coefficients.
- Plan item 4 says "MPEG-2 has no full-range flag, so the range is studio" and that an absent description selects PS3.3's equations. The lead ruling repeats it: no description gives BT.601 studio.
- Before this step the path was unreachable, because prepare refused MPEG-2. Step 7 makes it live.
- Probe, run in the worktree and then deleted. The tree hash is unchanged. I took `mpeg2_gop4.mp4`, turned its four sequence_display_extension start codes into user_data (`B5` to `B2`, the same length) and set the nclx full_range bit. `demux` then returns `ColourDescription { code_point_source: ColrBox, range_source: ColrBox, matrix_coefficients: 6, full_range: true }`, and `Mpeg2Session::open` and `decode_to` succeed.
- So the folder viewer selects `FullRangeBt601`. Studio black at 16 is drawn as grey 16 instead of 0, and every pixel is quietly wrong. A `colr` matrix 1 selects BT.709, and a `colr` matrix 9 refuses a stream that the ruling says draws as BT.601.
- `docs/lld/codecs.md:2737`, "H.262 has no range flag, so the range is studio", is false for this path.
- Failure scenario: an ffmpeg remux of an MPEG-2 elementary stream with no display extension into MP4, with `-color_range pc` (which writes `colr nclx` with the full-range bit), plays with lifted blacks and no refusal.

### Defect 2. The More page still says MPEG-2 waits for F-242, and contradicts its own row 184

- `examples/folder-viewer/src/more.html:560` says "MPEG-2 decoding waits for F-242" in the registry paragraph.
- Row 184 of the same page, edited in this diff, says a local MPEG-2 file plays in the folder viewer.
- This is the always-current docs rule. Scenario: a reader of the More page gets two opposite statements.
- `use.html:535` is about `@ocelli/core`'s `VideoSource` and is still true, so it is not part of this finding.

### Smell 1. `/video-frame` still admits page-posted planes for a source the local process decodes

- `examples/folder-viewer/src/serve.rs:3775` to `:3777` (`Route::Frame`) has no `source.mpeg2().is_some()` refusal. `/video-stream` does have one, at `:3704`.
- For a YBR_PARTIAL_420 MPEG-2 source, a posted I420 envelope is converted and committed under `HeldKey::Frame(file, sample)`, a frame from a second producer.
- For a MONOCHROME2 source the only guard is `held_video_pixels` (`held.rs:535`). Mutation M4b below widens that guard to admit `ConvertedRgb` for a monochrome source, and every folder-viewer test stays green.
- Scenario: a misrouted or stale page worker posts planes for an MPEG-2 cell. With the guard regressed, a MONOCHROME2 file is drawn in colour, which is AC7's named failure.
- The producer split should refuse this route as `video-producer` too, and a test should pin that.

### Smell 2. The folder viewer's MPEG-2 tests have no anchor outside the code under test

- The five-container, two-order tests (`video_source.rs:749` and `serve.rs:10931`) compare frames only with each other, all through the same session, crop and conversion.
- Mutation M2 (MPEG-2 forced to matrix 1, BT.709) and mutation M6 (Cb and Cr swapped in `visible_i420`) both leave all 8 MPEG-2 folder-viewer tests green. The codec crate's own tests catch M6, and F-241's pixel tests catch a mutation inside `VideoMatrix::select`. But nothing in step 7 pins which matrix the MPEG-2 path selects.
- The fixture's matrix_coefficients 6 gives the same matrix as an absent description, so dropping the stream's description entirely also cannot be seen.
- The matrix selection belongs to this step and is not deferred to step 8 by Q7.
- Scenario: a regression that routes MPEG-2 through the wrong description (Defect 1 is one) passes every step-7 test.
- A hand-computed RGB for one pixel of one frame, or an assertion on `source_json`'s colour facts with an expected matrix, would anchor it.

### Smell 3. The route readout test does not compare against the colour file's Y

- `serve.rs:11030` builds its expected value from a second MONOCHROME2 source decoded through the same `Mpeg2Native::decode` monochrome branch.
- Mutation M3b, a studio-to-full range expansion inside that branch, leaves this test green.
- Only the unit test `video_source.rs:817` catches it, because it compares against the YBR file's Y.
- Scenario: the route test promises "reads its stored y values" but would accept range-expanded values.

### Smell 4. A legal odd-sized MPEG-2 stream opens and then refuses every frame, and MONOCHROME2 is refused for a reason that does not apply to it

- H.262 6.3.3 allows any non-zero horizontal_size and vertical_size, so odd sizes are legal, and the displayable 4:2:0 chroma is then (w+1)/2.
- `crates/ocelli-codec/src/video/mpeg2/output.rs:57` refuses odd sizes. For YBR that is consistent with F-241, because `map_video_planes` refuses odd sizes too (`color.rs:1200` to `:1205`). The design note records this, and the lead did not rule against it.
- Two problems remain:
  - `PreparedFolderVideo::prepare` has no odd-size check. `/video-source` answers 200 with `producer: native`, and every `/video-want` then fails as `video-mpeg2` "MPEG-2 visible picture". The page sees a source that opens and never draws. It should be reported unavailable at open.
  - For MONOCHROME2 no chroma is drawn, so "4:2:0 cannot halve" does not apply. The Y crop alone could serve a legal 351 by 287 MONOCHROME2 file.
- Not a quietly-wrong pixel. It is a feature that reports unavailable late, and for the wrong reason.

### Smell 5. The session's memory bound leaves the session's own tables uncharged, and the bound is untested

- `video_source.rs:309` to `:331` counts the copied sample bytes, five coded frames at 1.5 bytes a sample and the visible planes.
- `Mpeg2Session` also holds:
  - `frames: Vec<CodedFrame>`, one per sample, each with a heap `Vec<CodedPicture>` holding a `Result<PictureStructure, VideoError>`
  - `display: Vec<usize>`
  - `headers: Vec<QuantMatrices>`, one per sequence header
- Those grow with the sample count and are not counted. A 64 MiB stream of small pictures has tens of thousands of samples.
- Mutation M7 (`checked_mul(5)` to `checked_mul(0)`) leaves every test green, because the only assertion is `charged_bytes() >= bound`.
- The five-frame count holds for what I could trace (older, newer, the first field, the second-field copy or new picture, the output frame), so the bound is close but not a bound.

### Nit 1. The step-7 tests live in `serve.rs` and `video_source.rs` rather than `examples/folder-viewer/tests/video.rs`

- The plan's AC7 and AC10 rows and the design note's 7b and 7c write sets name `examples/folder-viewer/tests/video.rs`, and it was not created.
- Step 8 will need to find these tests.

### Nit 2. The Q8 cost, recorded as ruled rather than relitigated

- The decode permit is taken first and the source mutex second (`serve.rs:3733` to `:3760`, `video_source.rs:374`).
- The mutex is a leaf lock. `take` touches only the atomic counter and `frame_metadata`, which takes no viewer lock. So I found no deadlock.
- A second want for the same source, from another cell or slot, waits on the mutex while holding one of the two permits. Two cells on one MPEG-2 file can therefore stall every image decode for one GOP's decode.
- A panic inside `take` poisons the mutex, and the source then refuses every frame as "MPEG-2 session" until it is evicted. That is named, but permanent.

### Nit 3. Peak memory at prepare holds the encoded bytes three times, uncharged

- `video_source.rs:191` to `:195`: the posted file, `stream` and the session's copy coexist until `stream = Vec::new()`. That is up to 3 times `SOURCE_BYTE_CAP`, before the source charge exists. It is held under a decode permit and lasts only a moment.

### Checked and found sound

- **The crop.** `visible_i420` takes the top-left w by h luma and w/2 by h/2 of each chroma plane at the coded chroma stride, which is 6.3.3 and 6.1.1.8. I recomputed the hand-numbered fixture (16 by 16 frame, 6 by 4 crop: luma 0 to 5, 16 to 21, 32 to 37, 48 to 53, Cb 0 to 2 and 8 to 10, Cr 100 to 102 and 108 to 110) and it is right. The chroma stride (8) differs from the visible chroma width (3), so a stride error would show. Every refusal leaves `out` unchanged.
- **Colour exactly once.** `video_upload.rs:460` in `convert_planes` is the one production `map_video_planes` call in the folder viewer, shared by the upload and the native decode. The other two are test code in `preview.rs`. No YBR arithmetic was added. `VideoMatrix::select` (`color.rs:602`) maps None, 2, 5 and 6 to BT.601 studio, 1 to BT.709 studio, and refuses the rest with the value. That matches the ruling apart from Defect 1's input.
- **MONOCHROME2.**
  - `held_from_video_luma` builds an 8-bit unsigned MONOCHROME2 description and passes the samples through `prepare_held` unchanged.
  - Mutation M3 (range expansion there) is caught by two tests.
  - The `Packed` exception in `held.rs:527` to `:543` admits `Packed` only when the source's `mpeg2()` session is `Monochrome2`.
  - `samples_per_pixel == 1` under an MPEG-2 syntax is exactly MONOCHROME2, because `frame_open.rs:722` to `:731` allows no other single-component code on the video route.
  - The page facts drop the matrix sentences for MONOCHROME2.
- **Refusal naming.** `X-Ocelli-Video-Reason` is filled only from `SourceError::Mpeg2(&'static str)`, fed by `VideoError::structure_name()` or literals. A `&'static str` cannot carry stream bytes. The header writer also drops anything that is not printable ASCII, and the shell keeps only `^[ -~]+$` of at most 160 characters.
- **Stream held once.** `stream = Vec::new()` runs after the session opens. `/video-stream` refuses `video-producer`. Mutation M5 is caught.

## Mutations

Each file was saved to the reviewer scratch before editing, restored from that copy, and confirmed with `cmp`. No git checkout, restore or stash was used. The tree hash was confirmed at the end.

| # | Mutation | File | Result |
|---|---|---|---|
| M1 | Crop's chroma offset moved by one sample (`frame.cb.get(1..)`) | `output.rs` | killed: 3 `mpeg2_output` tests and 3 folder-viewer MPEG-2 tests |
| M2 | MPEG-2 matrix forced to 1 (BT.709) in prepare | `video_source.rs` | **survived** every folder-viewer MPEG-2 test (Smell 2) |
| M2b | `VideoMatrix::select` maps 6 to BT.709 | `ocelli-pixel/src/color.rs` | killed by F-241's 2 pixel tests, survived all step-7 tests |
| M3 | Studio-to-full range expansion in `held_from_video_luma` | `preview.rs` | killed: `the_monochrome2_held_frame_keeps_stored_values` and the route readout test |
| M3b | The same expansion in `Mpeg2Native::decode`'s monochrome branch | `video_source.rs` | killed only by `a_monochrome2_mpeg2_frame_is_the_stored_y_plane`, survived the route readout test (Smell 3) |
| M4 | YBR source admits a `Packed` held frame | `held.rs` | **survived** the whole lib |
| M4b | MONOCHROME2 source admits a `ConvertedRgb` held frame | `held.rs` | **survived** the whole lib (Smell 1) |
| M5 | Stream not dropped after the session opens | `video_source.rs` | killed: `mpeg2_decodes_here_once_held_in_any_order_and_container` |
| M6 | Cb and Cr swapped in `visible_i420` | `output.rs` | killed by 3 codec tests, survived every folder-viewer MPEG-2 test (Smell 2) |
| M7 | Memory bound `checked_mul(5)` changed to `checked_mul(0)` | `video_source.rs` | **survived** the whole lib (Smell 5) |

## Counts

Defects 2, Smells 5, Nits 3.
