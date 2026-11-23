# F-242 step 7, slices 7a to 7c, independent review pass 2

Reviewer: independent microscope pass, adversarial, over the pass 1 fix round. Nothing was fixed.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`, HEAD 5f74e39a (throwaway base).
- `git write-tree` gives 73e285a3a268c9d71329a55c373e973e7285ca79, the staged tree under review. I checked it again after the probe and after every mutation, and `git diff --stat` (worktree against index) was empty each time.
- Diff `git diff d8c245e3 73e285a3`: 11 files, +774 and -43.
- Base comparison: pass 1's `vt-base.json` from its `git archive 5f74e39a` copy, which has the same base tree.

## Commands

Commands ran one at a time, with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`. No browser suite was run.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 547 passed, 0 failed. This includes the new `the_luma_alone_takes_an_odd_visible_size` |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | 524 passed, 2 failed. The lib has 252 passed and 2 failed, 8 more tests than pass 1's 244. The two failures are exactly the base-tree names `a_body_is_inflight_while_read_and_not_twice_once_cached` and `native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers` |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | clean |
| `cargo fmt --all -- --check` | 0 | clean |
| `npm run test -- --reporter=json` | 1 | 182 failed, against 182 on the base. By file and full name, 0 tests fail on the change and not on the base, and 0 the other way. The same 13 suites (102 tests) do not load in the worktree because of its `node_modules` build state, as pass 1 recorded. 6 tests are new since the base, all from pass 1's diff |
| `python3 scripts/prose_check.py` | 0 | clean over 1644 files |

## Pass 1 findings

| Pass 1 | Ruling | Status |
|---|---|---|
| Defect 1, a `colr` box sets MPEG-2's range and matrix | D1 | **Closed for the pixels.** See check 1. New Smell 1 is the facts text, which still names the box as the source |
| Defect 2, More page :560 | D2 | **Closed.** `more.html:560` now says a local MPEG-2 file plays in the folder viewer and that `@ocelli/core` does not decode MPEG-2 yet. Both are true: `ocelli-wasm/src/video.rs:938` still refuses MPEG-2. Row 184 agrees |
| Smell 1, `/video-frame` admits posted planes | S1 | **Closed.** `serve.rs:3780` refuses with `NativeProducer` before any body byte is read. The test covers both photometrics and checks that inflight is 0 afterwards. R6 is killed |
| Smell 2, no anchor outside the code | S2 | **Closed.** R1 (matrix forced to 1) and R2 (Cb and Cr swapped) are now killed in the folder viewer. I recomputed the hand values, see check 7 |
| Smell 3, readout compared with itself | S3 | **Closed.** The expected value now comes from the colour file. R7 (a studio shift in the monochrome branch) is killed by 4 tests, the route test among them |
| Smell 4, odd sizes | S4 | **Closed in behaviour.** The colour refusal happens at prepare and MONOCHROME2 plays through `visible_luma`. The test has a gap, new Smell 2 |
| Smell 5, the bound | S5 | **Not closed.** New Defect 1 |
| Nit 1, test location | N1 | Closed by the ruling. The LLD records it |
| Nit 2, poison | N2 | **Closed.** See check 4 |
| Nit 3, third copy at prepare | N3 | Accepted by the ruling |

## The checks the lead asked for

### 1. D1: container colour, every path

- `mpeg2_stream_colour` (`video_source.rs:483`) takes the matrix only from `config.colour` whose `code_point_source` is `SequenceDisplayExtension`, and it always sets `full_range: false`.
- Every non-MP4 demuxer sets `container_colour: None`. Their `colour` can only come from `headers.rs:85` to `:99`, which is always `SequenceDisplayExtension` with `full_range` false.
- For MP4, `merge_colour` gives `ColrBox` code points whenever the stream signals none, and the filter discards them. `container_colour` is `entry.colour` as read.
- A contradicting box is refused before the photometric split, so MONOCHROME2 is refused too:
  - The case table covers the full-range bit and matrix 1, over a stream with a description and over one without.
  - It covers an agreeing 6, the 5 and 6 equivalence, and matrix 2, each in both photometrics.
  - It also covers a stream-1 file with an agreeing box.
- I checked the fixture offsets against 6.2.2.4 and against `colr_box`'s reads: matrix at `at+12` and the flag at `at+14` after `colrnclx`, and the display matrix at `at+7`. The "full range over stream 6" case could only be refused if the committed MP4 really has an nclx box.
- An `nclc` box always has `full_range` false. An ICC `colr` gives `None` and is not checked, which the ruling does not ask for.
- **Pixels.** I found no path where a container box changes the drawn pixels. O1, O4, O6 and O7 are each killed by `mpeg2_colour_comes_from_the_stream_alone`.
- **Facts text.** The source JSON still reports the merged `config.colour` (new Smell 1).

### 1a. Lead decision (a): `container_colour` is complete

- `git grep "CodecConfig {"` finds the four constructors: annexb, mp4, pes and ts. Each sets the field.
- The only reader is `video_source.rs:496`, inside the MPEG-2 branch.
- H.264 and HEVC:
  - The `else` arm of `video_source.rs:181` maps `config.colour` exactly as the old code did.
  - `ocelli-wasm/src/video.rs:964` and `:1480` still read `config.colour` alone.
  - No code compares `CodecConfig` values, so the derived `PartialEq` gaining a field changes no behaviour.
  - The field is an inline `Option` and adds no heap.

### 2. S4: `visible_luma`

- The arithmetic:
  - It refuses a zero size, a size above the frame, and `frame.width * frame.height != y.len()`.
  - It reserves `total.saturating_sub(out.len())` before the clear, so a refusal leaves `out` whole and the capacity reaches `total`.
  - It then copies `height` rows of `width` at stride `frame.width`.
  - `chunks_exact(0)` is unreachable, because `width >= 1` and `width <= frame.width`.
- The fixture: 5 by 3 from the numbered macroblock is rows `0..=4`, `16..=20` and `32..=36`. That is right, and the odd width 5 differs from the stride 16, so a stride error would show.
- O2 (a luma offset of one) is killed by 6 tests. O9 (the length check removed) is killed.
- The prepare check is at `video_source.rs:166` to `:172`. The route gives 400 `video-mpeg2`.
- MONOCHROME2 63 by 63 plays, and its readout is compared with the colour file's Y.

### 3. S5: the bound by hand

- For the clip:
  - frame_bytes is 64 * 64 * 1.5 = 6,144, and five of them are 30,720.
  - The visible part is 4,096 + 2,048 = 6,144.
  - Each of the 12 samples adds 104 + 2 * (16 + R) + 8, and the 4 headers add 1,024 each.
- That matches the test, and `QuantMatrices` is 4 * 64 * `i32` = 1,024 bytes. **The figure "1,024 bytes per counted sequence header" is right per element, but not per allocation.** `headers` grows by `push` from `Vec::new()` (`session.rs:992`, `:1025`). Its capacity is 4 for the clip, but past 4 it doubles, so up to almost half of the allocation is uncounted.
- **The bound does not cover the session's state.** See Defect 1.

### 4. N2: the poison test

- It uses `std::panic::resume_unwind` inside `catch_unwind(AssertUnwindSafe(..))`. `resume_unwind` does not invoke the panic hook. The test log shows no "panicked at" line for it, and there is no `set_hook`, `take_hook` or `unsafe` in the file.
- `video_source.rs:414` is the only `state.lock()` in the folder viewer, so every later request goes through the `POISONED` refusal.
- The test checks samples 0 and 5 and gets `Err(SourceError::Mpeg2(POISONED))`. That message is printable ASCII under 160 characters, so it passes the reason-header filter.

### 5. S1

Closed, see the table. The refusal comes after `video_frame_source`, and its lease drops on return.

### 6. Docs

- `more.html:560` is true.
- In `codecs.md`'s step 7 section, everything is true except the following:
  - `codecs.md:2723`, "a bound on everything the session holds", is false (Defect 1).
  - `codecs.md:2777`, "at most 0.18 of 255", understates the measured gap (Nit 1).
  - `codecs.md:2737` is 85 columns in a section wrapped at about 75 (Nit 2).

### 7. Lead decision (b): the S2 tolerance, recomputed

- The quantisation:
  - From 6.3.6, Y = 156, Cb = 58 and Cr = 24 give E'Y = 140/219, E'PB = -70/224 and E'PR = -104/224.
- Table 6-9's printed rows, solved exactly with rationals:
  - BT.709 gives (-23.531, 233.309, 15.327).
  - BT.601 gives (-2.862, 274.954, 21.677).
  - Both match the test's values.
- With H.273's exact coefficients:
  - BT.709 (Kr 0.2126, Kb 0.0722) gives (-23.431, 233.364, 15.146). The gaps are 0.100, 0.055 and **0.181**.
  - BT.601 gives (-2.973, 274.986, 21.807). The gaps are 0.111, 0.032 and 0.130.
- The build's measured BT.709 B is 15.145569 (O8), a gap of **0.1814**.
- Separation: the other matrix is (20.6, 41.6, 6.3) away, and swapped chroma (37.5, 222.5, -56.7) is more than 50 away in R and B. The 0.25 tolerance separates both, and range expansion is further away still.
- So the tolerance is sound. The stated maximum is slightly low (Nit 1).

## New findings

### Defect 1. The session's memory bound is not a bound: each sample holds its picture records' Vec capacity, not two records, and an MP4 sample may hold any number of pictures

- Ruling S5 says the bound "covers every per-sample table". `mpeg2_bound` (`video_source.rs:445` to `:470`) charges `2 * picture_record` per sample, and `codecs.md:2723` claims "a bound on everything the session holds".
- **The capacity cause.** `CodedFrame::pictures` is built at `session.rs:1088` to `:1092` by collecting `sample.pictures` (`Vec::new()` then `push`, `session.rs:721` and `:843`). The first push allocates 4 `SamplePicture` of 96 bytes. The collect into `CodedPicture` (56 bytes) reuses that allocation, so each sample keeps a capacity of 6 records.
- **The count cause.** `parse_sample` (`session.rs:730` to `:805`) has no limit on picture headers per sample. It pushes one record per `00 00 01 00`, even an unreadable one, and only the first picture is used to plan.
- I measured both with a temporary probe test appended to `session.rs` (saved copy, restored, `cmp` identical, tree hash unchanged):
  - **The committed clip.** `CodedFrame` is 104 bytes, `CodedPicture` 56 and `SamplePicture` 96. 12 samples hold 12 pictures in a **capacity of 72**, which is 4,032 bytes against the bound's 1,344. The S5 test passes on this very clip because it checks the formula, not the heap.
  - **A crafted MP4.** I overwrote the tail of sample 9 of `mpeg2_gop4.mp4` (1,541 bytes) with 167 copies of the 8-byte picture header `00 00 01 00 00 0F FF F8`, keeping every length. `Mpeg2Session::open` accepts it, and the session holds **179 picture records in a capacity of 504, 28,224 bytes, against the bound's 1,344**.
- That is about 157 uncharged bytes for every 8 stream bytes.
- Failure scenario:
  - A 64 MiB MP4 (`SOURCE_BYTE_CAP`) whose samples are packed with picture start codes opens and is charged roughly its own size.
  - The session then holds about 1.3 GB that the cache budget never sees. The LRU does not evict, and the process can be pushed out of memory by one file.
  - A well-formed stream of small samples is still under-charged by about 224 bytes a sample.
- The `headers` doubling in check 3 is a smaller instance of the same cause.
- The bound also mirrors private layouts by hand. A field added to `CodedFrame` or `CodedPicture` changes nothing in the bound or its test, because the test pins the literal 104. The session crate owns these types and is the place that can report its own heap.

### Smell 1. For an MPEG-2 MP4 the source facts still name the `colr` box as the matrix and range source, which D1 says it never is

- `video_upload.rs:583` to `:586` serialises the merged `config.colour`, not the colour `mpeg2_stream_colour` chose. `page.html:11302` to `:11307` prints it.
- Failure scenario, the case "colr 6 over no description" that D1 lets play:
  - The facts read "matrix_coefficients 6 from ColrBox. applied BT.601 matrix from ColrBox. limited range from ColrBox".
  - What actually happens is PS3.3's default with no stream description. The page's own sentence for that case is "applied BT.601 matrix from PS3.3 default (no stream colour description)".
- With "colr 5", the matrix is reported as 5 from the box.
- The pixels are right in every case, but the provenance a reader relies on is false. This is the kind of quietly wrong statement the ruling exists to prevent.

### Smell 2. The S4 tests use only an odd width and an odd height together, so the prepare check's `||` can become `&&` unseen

- `video_source.rs:166` to `:169`. In mutation O5 I changed `||` to `&&` and **every folder-viewer test stayed green**, because both `video_source.rs:1127` and `serve.rs:11091` use 63 by 63.
- Failure scenario: a 64 by 63 colour file again opens with `producer: native` and refuses every `/video-want` as `video-mpeg2`. That is exactly the late refusal pass 1's Smell 4 described.
- One case with a single odd dimension, such as 64 by 63, would pin it.

### Nit 1. "At most 0.18 of 255" is below the measured 0.1814

- At `codecs.md:2777` and `serve.rs:11290`, the build's BT.709 B is 15.145569 against the hand value 15.327 (O8). D14 asks for the measured divergence, so 0.19, or 0.182, is the honest bound.

### Nit 2. `codecs.md:2737` is 85 columns

- The surrounding section is wrapped at about 75 columns, so this reads as an unwrapped edit.

### Nit 3. The user docs do not name the two new open refusals

- An MP4 whose `colr` contradicts its MPEG-2 stream, and a colour MPEG-2 file of odd size, are now refused at `/video-source`.
- `README.md:323` to `:328` and `more.html:184` describe MPEG-2 playback without either refusal. The always-current docs rule suggests one clause each.

### Nit 4. The D1 colour rule lives only in the folder viewer

- `mpeg2_stream_colour` is folder-viewer code. Slice 7d's `ocelli-wasm/src/video.rs:964` reads `config.colour`, so 7d must either write a second copy of the rule or move it into `ocelli-codec` beside `container_colour`.
- Not a defect today, because wasm still refuses MPEG-2. It belongs to the same "exactly once" concern that put the crop in the shared crate.

## Mutations

Method:

- `mut.py` in the scratch directory saves each file, applies one exact replacement (the pattern count must be 1) and runs the named suites. It then restores the file from the saved copy, sets its mtime to now so cargo rebuilds, and checks the content.
- At the end every saved copy was checked against its worktree file with `cmp`, and all were identical. No git checkout, restore or stash was used.
- My first R2 to R5 run was invalid. The restore preserved the old mtime, so cargo kept R2's build and R3 to R5 reported a false kill of the S2 test. I fixed the script, touched every file, confirmed the clean baseline (252 passed, the 2 base failures), and re-ran R1 to R5. Only the second run is recorded below.
- I could not find the fix round's own mutation list in the worktree, the handoffs or the plan. R1 to R7 are therefore the design note's mutations (7a's Cb and Cr swap, 7c's range expansion) and pass 1's survivors, which the fix round set out to kill.

| # | Mutation | File | Result |
|---|---|---|---|
| R1 | MPEG-2 matrix forced to 1 (pass 1 M2) | `video_source.rs` | killed: `mpeg2_rgb_follows_the_stream_matrix_by_hand` |
| R2 | Cb and Cr swapped in `visible_i420` (design note 7a, pass 1 M6) | `output.rs` | killed: 3 `mpeg2_output` tests and the S2 test |
| R3 | MONOCHROME2 admits `ConvertedRgb` (pass 1 M4b) | `held.rs` | killed: `an_mpeg2_held_frame_must_be_the_kind_its_photometric_draws` |
| R4 | YBR admits `Packed` (pass 1 M4) | `held.rs` | killed: the same test |
| R5 | `checked_mul(5)` to `checked_mul(0)` (pass 1 M7) | `video_source.rs` | killed: `the_mpeg2_memory_bound_covers_the_session_state` |
| R6 | `/video-frame` native refusal removed (S1) | `serve.rs` | killed: `a_natively_decoded_mpeg2_source_refuses_posted_planes` |
| R7 | Monochrome Y shifted by -16 after the crop (design note 7c, pass 1 M3b) | `video_source.rs` | killed: 4 tests, including the route readout test |
| O1 | `container_colour: entry.colour` set to `None` in the setter | `mp4.rs` | killed: `mpeg2_colour_comes_from_the_stream_alone` |
| O2 | `visible_luma` reads luma from offset 1 | `output.rs` | killed: 6 tests (the codec fixture and 5 folder-viewer tests). The route test `an_odd_mpeg2_size_plays_only_as_monochrome2` survived, because its one pixel sits where the neighbours are equal |
| O3 | The bound's `QuantMatrices` term multiplied by 0 | `video_source.rs` | killed: the bound test |
| O4 | `5 \| 6 => Some(6)` narrowed to `6` | `video_source.rs` | killed: the D1 test |
| O5 | Odd-size `\|\|` changed to `&&` | `video_source.rs` | **survived** every folder-viewer test (Smell 2) |
| O6 | The `colr.full_range` term removed | `video_source.rs` | killed: the D1 test |
| O7 | The `SequenceDisplayExtension` filter removed | `video_source.rs` | killed: the D1 test |
| O8 | The S2 tolerance 0.25 lowered to 0.17 (a measurement) | `serve.rs` | killed, `BT.709 channel 2: 15.145569 for 15.327` (Nit 1) |
| O9 | The `visible_luma` plane-length check removed | `output.rs` | killed: `the_luma_alone_takes_an_odd_visible_size` |
| Probe | Picture records' capacity and the crafted MP4 | `session.rs` (temporary test) | measurements for Defect 1, restored and `cmp` identical |

## Counts

Defects 1, Smells 2, Nits 4.
