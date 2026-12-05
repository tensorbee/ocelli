# F-277 review, product pass 1

**Reviewed**: commit 7cbe5cda9d9b5ee14ec8bec320dca84c26109c9e on work/f-277-glm-s49, range 69f318b7..7cbe5cda (`git diff HEAD~1`), worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f277, `git write-tree` 201c0ba13451b6933ddecf0fad62517e8e31fc65. Untracked `node_modules` present before the pass and not reviewed. The S48 benchmark instrument merged at 69f318b7 was not re-reviewed.
**Author / reviewer**: implementer another model (GLM per the checkpoint commit), reviewer Claude Opus 5.5 as an independent subagent. No authorship of the reviewed material.
**Result**: 3 defects, 1 smell, 5 nitpicks

## Acceptance challenged

- AC3 equivalence. The old per-image path unpacked the whole frame and called `auto_window`, whose `add_frame` already strides by `len.div_ceil(2^20 / 1)`. The new route strides by `count.div_ceil(2^20)`. These are the same stride at every count, so the plan promises bit equality above the cap as well as at and below it. Discriminating case built and run (scratch test, removed): 2^20 + 1 samples, even indices 100 and odd indices 4000. A route reading every sample would give a Percentile pair spanning 100 and 4000. Both routes give Constant, centre 100, counted 524,289, equal by `to_bits`, which is what the plan promises. Second case: only the last sample, index 2^20, nonzero (1337): counted 1, centre 1337, proving the final even index is read. Third case: 16-bit big endian, Bits Stored 12, signed, raw 0xF800 on even indices: masked 0x800, sign bit 11 set, -2048, counted 524,289. All three green.
- AC3b recomputed by hand: 1,048,577.div_ceil(1,048,576) = 2, reads 0, 2, ..., 1,048,576, which is 524,289 values. Stride 3 gives ceil(1,048,577 / 3) = 349,526, offset 1 gives 524,288. All values constant 100, so Constant, centre 100, width 1, low = high = 100. Matches the test, which writes the values from the rule and not from output.
- AC5 recomputed by hand, PS3.5 7.3 and 8.1.1, PS3.3 C.7.6.3.1: LE `02 01` is 0x0102 = 258, `04 03` = 772, `06 05` = 1286, `08 07` = 1800, at byte offsets 0, 6, 12, 18 for stride 3 and two-byte containers. 8-bit stride 3 reads 10, 13, 16, 19. 32-bit BE `00 00 01 00` = 256, then 512, 768 at offsets 0, 8, 16. Signed 12-bit `FF 0F` LE = 0x0FFF, bit 11 set, 4095 - 4096 = -1. Unsigned 12-bit `34 F1` LE = 0xF134, mask 0x0FFF gives 0x134 = 308. Every expected value agrees and none depends on implementation output.
- AC4 stride bound: `count.div_ceil(count.div_ceil(2^20)) <= 2^20` for every count, and 67,108,864 / 2^20 = 64 exactly, kept 1,048,576.
- AC6 refusal tokens through `file_window_of` directly and through `preview_frame`, mutated (see D2).
- AC7 series route: `series_window.rs` and `crates/ocelli-pixel/tests/auto_window.rs` absent from the diff, `add_frame`'s stride rule unchanged, the refactored `add_counted` core identical apart from `Result` items, F-227 tests green.
- AC9 header path: `auto` result in `file_window_of` is Err(Window) for an unreadable padding and the same window otherwise, as before. `the_route_labels_the_automatic_window_per_image` green unmodified.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-pixel` | tree 201c0ba1 | now | 0, all suites ok |
| `bin/ocelli.sh test ocelli-folder-viewer` | tree 201c0ba1 | now | 0, 590 tests ok incl. file_window_of_refusals_keep_the_page_tokens, no_window_refusals_keep_the_page_tokens, the_series_window_is_not_recomputed_per_preview, the_route_labels_the_automatic_window_per_image |
| `cargo clippy -p ocelli-pixel -p ocelli-folder-viewer --all-targets -- -D warnings` | tree 201c0ba1 | now | 0 |
| `cargo fmt --all -- --check` | tree 201c0ba1 | now | 0 |
| `cargo check -p ocelli-pixel --target wasm32-unknown-unknown` | tree 201c0ba1 | now | 0 |
| `(cd tools/bench && node --test tests/viewer_work_test.mjs tests/viewer_auto_window_peak_test.mjs)` | tree 201c0ba1 | now | 0, 32 pass |
| reviewer discriminating test, 3 cases (above) | scratch file copied in, run, removed | now | 0, 3 pass |
| mutation table below | copy aside, edit, narrowest test, copy back, cmp | now | see table |
| `git diff --quiet HEAD` at end | worktree | now | 0 |

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f277, darwin arm64.

## Mutation table

| ID | Site | Mutation | Narrowest test | Result |
|---|---|---|---|---|
| M1 | auto_window.rs:764 | stride `count / CAP + 1` | ocelli-pixel lib + auto_window_frame | red: frame_route_keeps_at_most_the_cap_at_the_boundary_sizes, frame_route_matches_the_whole_slice_route_bit_for_bit. frame_route_stride_at_the_largest_admitted_frame_is_arithmetic_only stayed green (N1) |
| M2 | stored_pixel.rs:385 | start at `stride - 1` | ocelli-pixel lib | red: both strided reader fixtures, frame_route_keeps_at_most_the_cap |
| M3 | stored_pixel.rs:390 | byte order forced little endian | lib + auto_window_frame | red: strided_reader_covers_every_container_width_and_byte_order, frame_route_matches_the_whole_slice_route_bit_for_bit |
| M4 | stored_pixel.rs:391 | raw container as value, no mask or sign | lib + auto_window_frame | red: strided_reader_masks_and_extends_the_sign_from_the_high_bit. AC3 suite green, expected since its fixtures are unsigned with Bits Stored = Bits Allocated and the plan leaves masking to AC5 |
| M9 | stored_pixel.rs:380 | `!=` to `<`, long source accepted | lib + auto_window_frame | red: strided_reader_refuses_a_wrong_length_before_any_read, frame_route_refuses_a_source_that_is_not_one_described_frame |
| M5 | preview.rs:1672 | FrameRead early return disabled | folder-viewer lib `refusals_keep_the_page_tokens` | red: file_window_of_refusals_keep_the_page_tokens. GREEN: serve::tests::no_window_refusals_keep_the_page_tokens (D2) |
| M5b | preview.rs:1673 | FrameRead mapped to Window | same | red: file_window_of test. GREEN: serve no_window test (D2) |
| M6 | preview.rs:1670 | padding passed as None | folder-viewer `--test preview a_padded_file_leaves_out_its_padding` | red |

All copies restored and compared with cmp.

## Defects

### D1, the pixel pipeline LLD was not updated and is now stale
**Where**: docs/lld/pixel-pipeline.md:250 and :277 to :279
**What**: The approved plan's write set item 15 (plan line 1278) and LLD impact (plan line 1498) require "The automatic window" section to gain the frame route, its stride read from the decoded bytes, and the sentence that the per-image window materialises nothing proportional to the frame. The diff does not touch the file, and the implementer's extract never names it. Line 250 still says "`auto_window` is a pool of one, the per-image window, the same code path", while the viewer's per-image window is now `auto_window_frame` (preview.rs:1665). Line 277 still names the pool term `P * 4 MiB`, which cache.md, README and `serverRssBound` now state as `2 * P * 4 MiB`.
**Why it is wrong**: a stale LLD sentence is a false claim in prose (microscope section 3), and the approved write set is unmet.
**Evidence**: `git diff HEAD~1 --stat` has no pixel-pipeline.md, `grep -n pixel-pipeline .claude/scratch/F-277-extract.md` is empty.
**Scope and regression**: the LLD only. Smallest fix: the plan's item 15 sentences, and the term at 277 restated as the series rounds' share of the widened term.

### D2, the serve.rs AC6 test does not reach the branch it describes
**Where**: examples/folder-viewer/src/serve.rs:7864, `no_window_refusals_keep_the_page_tokens`
**What**: Its doc and comments say the short source refuses with `Decode` "because the source length check precedes the padding branch". Through `preview_frame` the short Pixel Data is refused upstream of `file_window_of`, which receives a sample buffer sized from the description, so the FrameRead mapping is never reached on this route. With the FrameRead early return disabled (M5) or remapped to `Window` (M5b) the test stays green. Only the direct `file_window_of` test in preview.rs goes red.
**Why it is wrong**: microscope section 2, a test that passes both ways is a defect, and the stated reason is false prose.
**Evidence**: M5 and M5b rows above.
**Scope and regression**: AC6 coverage is still carried by preview.rs's direct test. Smallest fix: state in the serve test that its short-source cases pin the upstream decode refusal at the page and not the F-277 mapping, or drop those two cases. Keep the padding-only case, which does reach the changed branch.

### D3, unpack_strided's doc names a call site that does not exist
**Where**: crates/ocelli-pixel/src/stored_pixel.rs:365 to 367
**What**: "the asserted invariant of both call sites, `AutoWindowPool::add_frame`'s `len.div_ceil(budget)` and `auto_window_frame`'s ...". `add_frame` iterates a `&[Stored]` slice and never calls `unpack_strided`. The only product call site is auto_window.rs:766. The invariant is not asserted at either site either: it follows from `count >= 1`, and the only assertion is the `debug_assert` inside the reader (`step_by(0)` would panic in release regardless).
**Why it is wrong**: a false factual sentence in a doc comment, microscope section 3.
**Evidence**: `grep -rn unpack_strided crates examples --include='*.rs'` shows one non-test caller.
**Scope and regression**: doc only. Smallest fix: name the one call site and say the stride is at least one because the count is checked nonzero before it.

## Smells

### S1, the LLD records the operator's answer without its condition
**Where**: docs/lld/cache.md:228 to 233
**What**: The operator decision of 2026-11-14 chose option (a) "conditional on proving the smaller allowance covers the binary, stacks and measured allocator slack", and that proof is AC10, deferred to the end-of-sprint batch. cache.md says the operator "answered F-277's open question on 2026-11-14 by keeping the total and widening the pool term, so the fixed constant ... is 16 MiB", with no condition.
**Failure mechanism**: if the deferred AC10 run fails, the operator ruling says preserve the failed evidence and leave completion unmet, while the LLD already states 16 MiB as settled and nothing in it points to the open proof, so the stale sentence would survive the failure.
**Smallest fix**: add the condition and that AC10 carries it, with no number.

## Nitpicks

- N1, auto_window.rs:834 `frame_route_stride_at_the_largest_admitted_frame_is_arithmetic_only` recomputes the formula locally and calls no product code, so M1 leaves it green. The plan sanctions arithmetic only. The name already says so.
- N2, auto_window.rs:847 `frame_route_pool_of_one_reservation_never_grows` drives `add_frame`, not `auto_window_frame`. The pool constructor is shared, and the core's `debug_assert` would catch growth on the frame route in a debug test, but the name overstates what it exercises.
- N3, README.md:367 and use.html:278 "an image that stores no window computes its own automatic window" holds for monochrome only. cache.md says monochrome. As an upper bound on pools the sentence stays true.
- N4, more.html:477 "`auto_window` is a pool of one image read whole": `auto_window` takes the whole slice but strides it above 2^20, so "read whole" suggests every sample is read.
- N5, preview.rs:1665 computes the frame window even when the padding is `Err` and then discards it, where the old code skipped the window. No result changes, only wasted work on that refusal path.

## Verified clean

- Masking from High Bit and sign extension from Bits Stored - 1: the reader reuses `StoredBits::stored_sample`, the same function `unpack` uses, so arithmetic exists once. Byte order through the shared `read_container`. No `as` cast and no `#[allow]` in added lines. `index * bytes_per_sample` and `at + bytes_per_sample` cannot overflow because `index < count` and `count * bytes_per_sample` is checked first. No rounding decision added, 32-bit unsigned conversion is the pre-existing `unsigned_to_f32`.
- Stride `count.div_ceil(2^20)` equals `add_frame`'s stride for a pool of one, so equivalence holds at every size, confirmed by the reviewer's three discriminating cases.
- Refusal order in `auto_window_frame`: padding, count, empty, length, then reads. Count zero is unreachable since `ImageDimensions::new` refuses zero. Padding from the viewer is always finite (`exact_bound`), so the padding-before-length order cannot change a viewer token.
- Unchanged consumers: `series_window.rs` `fold` and `add_frame`, F-227 suite green. Video luma (`held_from_video_luma`) reaches the new route under a decode permit (video_upload.rs:507), within the `P` per-image pools. `crates/ocelli-wasm/src/remote.rs:1106` calls `auto_window` over its own full `stored_scratch`, unchanged and outside this diff. `AutoWindowError` gains a variant and no exhaustive match exists outside ocelli-pixel.
- Docs numbers: 259,758,560 recomputed (69,602,064 + 156,602,064 + 16,777,216 + 16,777,216), 2 x 2 x 4 MiB = 16 MiB equals the dropped 8 MiB of constant plus the old 8 MiB term. No measured figure is written for AC1, AC2 or AC10, and benchmarks.md says the subject records no figure until an authorized run.

## Limitations and handoff

- AC1, AC2 and AC10 are deferred by operator ruling and were not run. AC9's before and after byte comparison of a fresh decode was not run by this pass and no receipt for it was found. The library equivalence stands in for it but is not the page.
- The plan's scope paragraph says no auto window exists in `crates/ocelli-wasm`. That is stale since S48 (remote.rs:1106), and the remote route still materialises a full stored scratch. Not in this diff. Raised for the coordinator only.
- No GPU, browser or corpus path exercised. Clippy was satisfied from a warm target cache.
- Next: implementer remediates D1 to D3 and S1, then a fresh independent pass.
