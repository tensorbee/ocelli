# F-325 review, pass 1, decode area

**Reviewed**: the staged tree `8d08a50ccb9ce725db11b8e081e0b336eef537fd` (`git write-tree` at HEAD `2326a56a`), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel/src/{auto_window,percentile_window,stored_pixel,lut,lib}.rs`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/bulk.ts`, `packages/core/src/stack-decode.worker.ts`, the u16 wire (`compact_word` in `crates/ocelli-cache/src/image.rs`, `samples_all_exact`, `sampleFormat`), and `docs/lld/pixel-pipeline.md`. The design plan `.claude/plans/F-325-design.md` was read as the normative claim set. No unstaged tracked path was reviewed.

**Author / reviewer**: the author is the implementer of the WIP commit `2326a56a` and the staged edits. This pass is an independent reviewer. No subagents were spawned. All probes ran in a throwaway copy at `/tmp/opencode/f325-decode` with `CARGO_TARGET_DIR=/tmp/opencode/target-f325-decode`, and the worktree's tracked and staged files were not modified.

**Result**: 2 defects, 4 smells, 3 nitpicks.

## Acceptance challenged

- **AC5**, the 16-bit unpack fast path against the generic loop. Challenged with a sign-extension mutation (M1) over the exhaustive `every_sixteen_bit_container_unpacks_identically` grid, 4,194,304 cases. The observation rejects a sign extension from `BitsStored - 1` that is off by one and rejects a mask that keeps one container bit too many.
- **AC6**, the histogram auto window against the pool. Challenged with four independent mutations (M2 rank, M3 stride, M4 left-out tie, M5 negative zero). The observation rejects a rank change, a stride off by one, a last-seen tie, and a positive-zero-only stored-zero rule.
- **AC7**, the percentile window over stage 1's samples against the frame route. Challenged with M6 (drop the `bits != 0` term), M7 (stride derived from bytes instead of slots), and M8 (admit negative zero). M6 and M7 are rejected. M8 is not rejected, which is the S1 finding.
- **AC10/AC13/AC14/AC15**, the u16 wire's admission and routing. Challenged with M10 (wire endianness), M11 (admit negative zero in the decode admission), M14 (decode worker always names `f32`), M16 (bulk falls through to the f32 route when the sink has no u16 method), and M17 (whole-word check `% 2` changed to `% 4`). M10 and M14 are rejected. M11 is rejected only by a probe this pass added, M16 and M17 are not rejected, which are the S2 and S4 findings.
- **AC11/AC12**, the identity wire and the decoded-samples digest. Challenged with M12 (swap study and series) and M13 (sign extension for the digest). Both are rejected.
- **Cross-story interaction**, F-303's percentile rule reaching the promoted stage 1. The stage 1 write is proven bit-identical to `ModalityTransform::apply` by `the_tightened_modality_write_matches_the_one_value_at_a_time_body` and the length-rule test, and the samples route is proven against the frame route by `tests/percentile_window_samples.rs`. The chain therefore holds for every value the transform produces. It does not hold for a negative zero that the transform can produce, because no test feeds one into the samples buffer (S1).
- **Unchanged consumer**, the folder viewer's `auto_window_frame`. It reads `unpack_strided`, which keeps the generic per-container path, and the exhaustive unpack test proves the word loop agrees with that path. The frame route is unchanged by this diff.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-pixel --lib` | copy of `crates/ocelli-pixel` at the staged tree | Executed now | exit 0, 57 passed, 1 ignored. Includes `every_sixteen_bit_container_unpacks_identically` and `every_sixteen_bit_shape_unpacks_a_whole_frame_identically` |
| `cargo test --release -p ocelli-pixel --lib histogram_index_matches_exact_f32_integer_on_every_bits -- --ignored` | `auto_window.rs` `histogram_index` against `exact_f32_integer` | Executed now | exit 0, 1 passed in 22.64s. All 2^32 bit patterns agree |
| `cargo test --release -p ocelli-pixel --test auto_window_histogram histogram_route_matches_the_pool_on_two_thousand_random_frames -- --ignored` | 2,000 random 512 by 512 frames | Executed now | exit 0, 1 passed in 8.28s |
| `cargo test -p ocelli-pixel` (all targets) | full pixel crate | Executed now | exit 0. `tests/auto_window.rs` 32 passed in 995s, `tests/auto_window_frame.rs` 5 passed, `tests/auto_window_histogram.rs` 5 passed and 1 ignored, `tests/percentile_window_samples.rs` 12 passed |
| `cargo test -p ocelli-wasm --lib --no-default-features --features decode-worker` | `remote.rs` in-module tests | Executed now | exit 0, 37 passed, 1 ignored |
| `cargo test -p ocelli-wasm --test decode_equiv --no-default-features --features decode-worker` | 512 by 512 signed CT fixture | Executed now | exit 0, 1 passed |
| `cargo test -p ocelli-wasm --test remote_independent --no-default-features --features decode-worker` | decode route fixtures, including the PT stride case | Executed now | exit 0, 58 passed |
| `cargo clippy -p ocelli-pixel --all-targets -- -D warnings` | staged tree | Executed now | exit 0 |
| `cargo clippy -p ocelli-wasm --all-targets --no-default-features --features decode-worker -- -D warnings` | staged tree | Executed now | exit 0 |
| `cargo fmt --all --check` | staged tree | Executed now | exit 0 |
| `./node_modules/.bin/vitest run packages/core/src/bulk.test.ts` | staged tree | Executed now | exit 0, 53 passed |
| `./node_modules/.bin/vitest run packages/core/src/stack-decode.worker.test.ts` | staged tree | Executed now | exit 0, 30 passed |
| `tsc --build tsconfig.json` | staged tree | Executed now | exit 0 |
| `eslint packages/core/src/{bulk,stack-decode.worker}.ts` and their tests | staged tree | Executed now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | Executed now | exit 0, `OK: voice rules clean over 2503 file(s)` |
| `git diff --cached 5b0ca350 -- <decode area> \| grep -E '^\+.*\bunsafe\b'` and the same for `as` casts | staged tree | Executed now | no new `unsafe`, no new `as` cast |
| M1 sign extension `1 << BitsStored` to `1 << (BitsStored - 1)` | copy | Executed now | exit 101, `every_sixteen_bit_container_unpacks_identically` red at Bits Stored 1, Signed, container `0x0001` |
| M2 `rank_high` to `counted.div_ceil(100)` | copy | Executed now | exit 101, `histogram_route_matches_the_pool_on_the_fast_subset` red |
| M3 stride `div_ceil(2^20) + 1` | copy | Executed now | exit 101, four histogram tests red including `..._strided_frames` |
| M4 left-out fold `>=` to `>` | copy | Executed now | exit 101, `histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie` red |
| M5 zero rule `bits & 0x7fff_ffff == 0` to `bits == 0` | copy | Executed now | exit 101, `negative_zero_is_left_out_by_the_histogram_route` and `..._fast_subset` red |
| M6 drop `bits != 0` from the samples filter | copy | Executed now | exit 101, 7 percentile tests red |
| M7 stride argument `slots.len()` to `samples.len()` | copy | Executed now | exit 101, 3 percentile tests red including `exact_prefix_at_the_stride_boundary_is_the_same` |
| M8 admit `-0.0` in the samples filter | copy | Executed now | exit 0, all 12 percentile tests green. This is S1 |
| M9 swap slope and intercept in the hoisted rescale | copy | Executed now | exit 101, `the_tightened_modality_write_matches_the_one_value_at_a_time_body` red |
| M10 u16 wire `to_le_bytes` to `to_be_bytes` | copy | Executed now | exit 101, `decode_reports_the_u16_wire_only_for_exact_samples` red |
| M11 admit `-0.0` in `samples_all_exact` and map it to word 0 in `write_u16_wire` | copy | Executed now | exit 101, 37 passed, only the review probe `review_probe_negative_zero_arises_and_reports_no_u16_wire` red. This is D1 |
| M12 swap study and series in `identity_wire` | copy | Executed now | exit 101, `the_staged_identity_wire_is_the_triple_joined_by_backslash` red |
| M13 sign extension for the digest | copy | Executed now | exit 101, `the_decoded_samples_match_the_recorded_digest` red |
| M14 decode worker `sampleFormat` always `"f32"` | copy | Executed now | exit 1, `posts half the f32 wire, named u16, ...` red |
| M15 `useU16 = u16Len !== 0` (drop the cross-check) | copy | Executed now | exit 0, 30 decode worker tests green. This is S3 |
| M16 bulk `commitOwned` falls through to the f32 route | copy | Executed now | exit 0, 53 bulk tests green. This is S2 |
| M17 whole-word check `% 2` to `% 4` | copy | Executed now | exit 0, 53 bulk tests green. This is S4 |
| P1 review probe: Part 10, slope `-1`, intercept `-0`, pixels `[0,0,0,0]` | copy of `remote.rs` tests | Executed now | exit 0 on the clean tree: first sample bits `0x8000_0000`, `sample_bytes_u16()` 0 |
| P2 review probe: frame message with `sampleFormat` deleted | copy of `stack-render.worker.test.ts` | Executed now | exit 0: the reply is `ok: false`, code `attribute` |

## Defects

### D1, the decode route's negative-zero admission is justified by a false claim and is untested

**Where**: `crates/ocelli-wasm/src/remote.rs:4187-4190` (test doc comment on `decode_reports_the_u16_wire_only_for_exact_samples`), with the untested branch at `crates/ocelli-wasm/src/remote.rs:2591-2597` (`samples_all_exact`) and `:2604-2618` (`write_u16_wire`).

**What**: the comment says "Negative zero cannot arise from integer Pixel Data through `stored * slope + intercept`, where `-0.0 + 0.0` is `+0.0`, so its refusal is proved at the rule itself". The claim is false. A frame with Rescale Slope `-1` and Rescale Intercept `-0` writes `0.0 * -1.0 + (-0.0)`, which is `-0.0 + -0.0`, which is `-0.0`, for every stored zero. The `-0.0` branch is therefore reachable from integer Pixel Data. The test's own body has no `-0.0` fixture, so the decode route's refusal of it is unproven.

**Why it is wrong**: PS3.3 C.11.1.1 makes the stage 1 output `stored * slope + intercept`, and IEEE 754 gives `0 * negative = -0.0` and `-0.0 + -0.0 = -0.0`. The plan's invariant at `.claude/plans/F-325-design.md:527-529` says "The u16 wire is the same samples as the f32 wire or it is not sent", and `compact_word` (`crates/ocelli-cache/src/image.rs:519-528`) refuses `-0.0` precisely so that a word cannot stand for a different bit pattern. The code satisfies the invariant. The prose claim that the case cannot arise is false, and a false claim in a doc comment is a defect under the microscope's severity table.

**Evidence**: probe P1 in the copy builds a Part 10 with slope `-1` and intercept `-0` and all-zero pixels. It passes on the clean tree, asserting the first sample's bits are `0x8000_0000` and `sample_bytes_u16()` is 0. Mutation M11 then admits `-0.0` in `samples_all_exact` and writes word 0 for it. The full `ocelli-wasm` lib suite reports 37 passed and 1 failed, and the only failure is P1. All four existing decode admission cases (in range, above range, negative, fraction) stay green. So the existing suite would not notice a route that sends a `-0.0` frame as a u16 wire whose word 0 draws and answers `+0.0`.

**Scope and regression**: affected consumer is the decode worker's u16 handoff and the render worker's compact entry. The drawn RGBA is unchanged, because `-0.0` and `+0.0` draw identically through LINEAR_EXACT, but the stored samples a reader answers change from `-0.0` to `+0.0`, so a future reader of the compact form would be wrong. The smallest meaningful regression is a Part 10 fixture with slope `-1`, intercept `-0` and an all-zero pixel block, asserting `sample_bytes_u16()` is 0, placed beside `decode_reports_the_u16_wire_only_for_exact_samples`. Uncertainty: whether the DS parser in this tree accepts `-0` was executed, not assumed, because P1 stages through `parse_part10` and `frame_rescale`.

### D2, the plan's `sampleFormat` compatibility claim is false

**Where**: `.claude/plans/F-325-design.md:446-447` ("The frame message's `sampleFormat` is optional. An absent field is `"f32"`, so an older decode worker still works with a newer render worker"), against `packages/core/src/stack-render.worker.ts:678-681` (`sampleFormatOf` refuses anything that is not `"f32"` or `"u16"`, including `undefined`) and `:739` (`exactKeys` lists `sampleFormat` among the message's keys).

**What**: the plan claims an absent field is read as `"f32"` and that an older decode worker interoperates with a newer render worker. The stack render worker refuses the frame instead. `sampleFormatOf(undefined)` throws `FrameRefused("attribute")`, so the frame is dropped and never drawn.

**Why it is wrong**: the compatibility bullet is the plan's statement of what the wire shape permits, and it is contradicted by the consumer it names. `HandoffMeta.sampleFormat` in `packages/core/src/bulk.ts:66-71` documents "Absent is `f32`", which is true of `acceptTransferredFrame` (`packages/core/src/bulk.ts:680-686`) but not of the render worker. The microscope's severity table makes a false claim in prose a defect.

**Evidence**: probe P2 in the copy deletes `sampleFormat` from a `frameMessage` and delivers it to the render worker. The reply is `ok: false` with code `attribute`, and no commit export runs. `./node_modules/.bin/vitest run packages/core/src/stack-render.worker.test.ts -t "REVIEW PROBE"` reports 1 passed.

**Scope and regression**: affected consumer is the decode-to-render frame message. In the packaged app both workers ship together and the decode worker always names the form (`packages/core/src/stack-decode.worker.ts:444-448`), so no shipped path drops a frame today. The false claim is the plan's, so the fix is either to correct the plan sentence to say the render worker requires the field, or to make `sampleFormatOf` return `"f32"` for `undefined` as `bulk.ts` does. If the second, the smallest regression is a render worker test that delivers a frame without `sampleFormat` and expects it to be drawn. Uncertainty: no test in the tree exercises an absent field, so neither reading is pinned.

## Smells

### S1, the percentile samples route's negative-zero exclusion is untested

**Where**: `crates/ocelli-pixel/src/percentile_window.rs:243`, the `bits & 0x8000_0000 == 0` term of the filter in `positive_percentile_window_samples`.

**What**: the filter excludes `-0.0` because its sign bit is set. The frame route excludes it because `-0.0 > 0.0` is false. Both are correct. No fixture feeds a `-0.0` into the samples buffer, because every fixture's `samples_for` (`crates/ocelli-pixel/tests/percentile_window_samples.rs:29-35`) writes `transform.apply(value)` and none of the test transforms produces `-0.0`. Mutation M8 changes the filter to admit `-0.0` and all 12 tests stay green.

**Why it will cause a defect later**: the decode route can produce `-0.0` in stage 1 (D1's P1 proves the same transform arithmetic). A future edit to the bit filter, or a new fixture transform with a negative slope and a `-0` intercept, would then make the samples route count a value the frame route drops, and the two windows would differ while the differential suite stayed green.

**Evidence**: M8, `cargo test -p ocelli-pixel --test percentile_window_samples`, exit 0 with 12 passed.

**Scope and regression**: affected consumer is the PT percentile window on the decode route. Smallest meaningful regression is a fixture whose transform is `rescale!(-1.0, -0.0)` with stored `[0.0, 1.0, 2.0]`, compared by bits.

### S2, the bulk sink's u16 guard for a sink without the method is untested

**Where**: `packages/core/src/bulk.ts:655-665` (`commitOwned`'s `session.commitAllocatedU16 === undefined` guard), documented at `packages/core/src/bulk.ts:103-109`.

**What**: `BulkSink.commitAllocatedU16` is optional and its doc says "A sink without this export refuses a u16 wire rather than reading its words as f32 samples, which would be a quietly wrong pixel." The guard implements that. The test named "refuses a u16 handoff when the sink has no u16 export" (`packages/core/src/bulk.test.ts`, the F-325 group) passes a `sessionBulkSink`, which always defines `commitAllocatedU16`. It exercises the wasm module lacking `commit_cached_frame_u16`, not the sink lacking the method. Mutation M16 removes the guard so the u16 branch falls through to `commitAllocated` and then `commit_frame`, and all 53 tests stay green.

**Why it will cause a defect later**: `acceptTransferredFrame` is exported and takes any `BulkSink`, so a custom sink without the method is a supported caller. If the guard were dropped, such a sink would receive u16 words through its f32 route and commit a wrong pixel, and no test would notice.

**Evidence**: M16, `./node_modules/.bin/vitest run packages/core/src/bulk.test.ts`, exit 0 with 53 passed.

**Scope and regression**: affected consumers are callers of the exported `acceptTransferredFrame` with a hand-written sink. Smallest meaningful regression is a test that passes a plain object sink with `alloc`, `commitAllocated` and `allocationTicket` but no `commitAllocatedU16`, and asserts `ExportUnavailable` with no `commitAllocated` call.

### S3, the decode worker's u16 length cross-check is untested

**Where**: `packages/core/src/stack-decode.worker.ts:444` (`useU16 = u16Len !== 0 && sampleLen % 2 === 0 && u16Len === sampleLen / 2`), with the comment at `:437-443` claiming the cross-check.

**What**: the comment says "The two lengths are cross-checked here: a u16 length that is not exactly half the f32 one would send a wire the render worker's own rule refuses, so the f32 samples are sent instead." Mutation M15 reduces the condition to `u16Len !== 0`, and all 30 decode worker tests stay green. The fake decode in `packages/core/src/stack-decode.worker.test.ts` always reports `SAMPLE_BYTES / 2` when it reports a u16 wire, so the disagreeing case never arises.

**Why it will cause a defect later**: the Rust side currently guarantees the half length (`crates/ocelli-wasm/src/remote.rs:1676-1686` returns `write_u16_wire`'s length, which is `samples.len() / 2`), so the check is a defence against a Rust contract violation. If the check were lost, a disagreeing length would be posted as u16 and the render worker would drop the frame as `attribute` instead of the decode worker falling back to f32. No test would notice.

**Evidence**: M15, `./node_modules/.bin/vitest run packages/core/src/stack-decode.worker.test.ts`, exit 0 with 30 passed.

**Scope and regression**: affected consumer is the decode worker's frame post. Smallest meaningful regression is a fake decode whose `sample_bytes_u16` returns a value that is not `SAMPLE_BYTES / 2`, asserting `sampleFormat` is `"f32"` and `meta.bytes` is the f32 length.

### S4, the bulk whole-word check admits only a length that a `% 4` rule would also refuse

**Where**: `packages/core/src/bulk.ts:611-617` (`if (format === "u16" && meta.bytes % 2 !== 0)`), tested at `packages/core/src/bulk.test.ts` ("refuses a u16 handoff whose length is not whole words before the copy").

**What**: the test uses a 7-byte length. A check for `meta.bytes % 4 !== 0` also refuses 7, so the test cannot tell "whole words" from "whole double words". Mutation M17 changes `% 2` to `% 4` and all 53 tests stay green. A 6-byte u16 wire is a valid three-word wire, and it is reachable: a 3 by 1 mono frame has 3 samples, 12 f32 bytes and 6 u16 bytes, which the decode worker, the render worker's `expectedWireBytes` and the session's one-word-per-pixel shape all accept.

**Why it will cause a defect later**: a future change to the check would silently refuse every frame whose pixel count is odd, such as a 3 by 3 frame's 18-byte u16 wire, and no test would notice.

**Evidence**: M17, `./node_modules/.bin/vitest run packages/core/src/bulk.test.ts`, exit 0 with 53 passed.

**Scope and regression**: affected consumer is `acceptTransferredFrame` for odd-pixel-count frames. Smallest meaningful regression is a u16 handoff of 6 bytes that is committed through the u16 export, beside the existing 7-byte refusal.

## Nitpicks

### N1, the LLD says a prefix is taken where the code refuses a longer buffer

`docs/lld/pixel-pipeline.md:397-400` says the route "takes the first `4 * stored_count` bytes of stage 1's buffer". `crates/ocelli-wasm/src/remote.rs:1635-1636` refuses a buffer whose length is not exactly `4 * stored_count` before `get(..stored_bytes)`, so a longer buffer is refused rather than truncated. The function's own doc at `crates/ocelli-pixel/src/percentile_window.rs:203-209` states the refusal correctly. The operating buffer is always exactly that length, so no behaviour differs. Prefer "passes the `4 * stored_count` bytes".

### N2, two acceptance rows name tests that do not exist verbatim

`.claude/plans/F-325-design.md:568` names `..._first_seen_zero_on_the_left_out_max_tie` and `..._whole_histogram_all_left_out`. The real names are `histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie` and `histogram_route_matches_the_pool_on_a_whole_histogram_all_left_out` (`crates/ocelli-pixel/tests/auto_window_histogram.rs:313`, `:341`). `.claude/plans/F-325-design.md:569` names `exact_prefix_at_the_stride_boundary`, the real name is `exact_prefix_at_the_stride_boundary_is_the_same` (`crates/ocelli-pixel/tests/percentile_window_samples.rs:232`). A reader searching the exact string will not find them.

### N3, `docs/lld/pixel-pipeline.md:398` says "the frame route's `step`" where the samples route derives it from slots

The samples route's stride is `rule.step(slots.len())` (`crates/ocelli-pixel/src/percentile_window.rs:241`), the frame route's is `rule.step(stored.len())`. They are equal only because the caller passes exactly one slot per stored sample, which the same paragraph states. The sentence is true but reads as if the two routes share the argument rather than the value.

## Verified clean

- **`auto_window_histogram`** (`crates/ocelli-pixel/src/auto_window.rs:853-1010`). Read against `AutoWindowPool::add_frame` and `add_counted` (`:262-334`) and `finish` (`:422-...`). The stride is the pool's, the stored-zero rule covers both zeros, the padding bounds are the same `min` and `max` of the same fields, the left-out maximum uses the pool's `>=` tie rule over first-occurrence order, the modality stage runs once per distinct value and the values are the pool's bits, the ranks are the pool's nearest ranks over the same counts, and the `counted == 0` Background path is the same `window_from_selection` the pool's `finish` now calls. The exhaustive `histogram_index` test over all 2^32 patterns passed in 22.64s, and the two-thousand-frame differential passed. The `-0.0` left-out tie is covered by `histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie`, and the all-left-out whole-histogram case by `..._on_a_whole_histogram_all_left_out`.
- **`StoredPixelDescription::unpack` word loop** (`crates/ocelli-pixel/src/stored_pixel.rs:442-450`, `Word16` at `:304-356`). The mask is `(1 << Bits Stored) - 1` and `u16::MAX` at 16, the sign extension subtracts `1 << Bits Stored` from the masked value and negates the magnitude through `unsigned_to_f32`, which is the generic `stored_sample` path with `High Bit == Bits Stored - 1` enforced by `StoredBits::new` (`:205-207`). M1 rejected an off-by-one extension. The whole-frame test covers 64 frames and 16,777,216 samples.
- **Stage 1 write** (`crates/ocelli-wasm/src/remote.rs:2647-2673`). The hoisted rescale branch calls `ocelli_pixel::modality`, the exact expression `ModalityTransform::apply` calls for the Rescale selection (`crates/ocelli-pixel/src/lut.rs:298-302`, `:257-259`). M9 rejected a swapped slope and intercept. The length rule is the previous body's, and the length-rule test covers every stored count and destination length from 0 to `4n + 16`, including the bytes written before a refusal.
- **`positive_percentile_window_samples`** (`crates/ocelli-pixel/src/percentile_window.rs:231-264`). The stride is derived from whole slots, the filter is equivalent to `v > 0.0 && v.is_finite()` on the bit pattern, the rank is `floor_index` shared with the frame route, selection is on `u32` where the bit order is the value order for positive finite values, and the centre is `width / 2.0`. M6 and M7 were rejected. The `Scratch` and `TooFew` refusals are the frame route's.
- **The u16 wire** (`crates/ocelli-wasm/src/remote.rs:1659-1687`, `samples_all_exact` `:2591`, `write_u16_wire` `:2604`). The admission rule is `compact_word`'s, the rule test in `crates/ocelli-cache/src/image.rs:1431-1468` admits every `u16` and refuses `-0.0`, negatives, fractions, NaN and both infinities, and the writer refuses a partial frame and a wrong-length wire. M10 rejected a byte-order flip. The wire is reserved once and never resized, and a frame of a different length falls back to f32 because `write_u16_wire` refuses a word count that is not the slot count. The `u16_len` is zeroed before every refusal that precedes the sample write, and `a_refused_decode_leaves_no_wire_length_answering` covers a frame-index refusal and a wrong-identity refusal.
- **`bulk.ts` routing** (`packages/core/src/bulk.ts:589-700`). A u16 wire is committed only through the u16 export, a sink without the method throws `ExportUnavailable` before the f32 route, an odd length is refused before `alloc`, an unknown form is refused before `alloc`, and a refused commit releases the ticket. M14 rejected a decode worker that always names `f32`. The `f32` route is unchanged for `writeFrame`, which names `"f32"` explicitly.
- **Decode worker scratch** (`packages/core/src/stack-decode.worker.ts:215-223`, `:534-590`). One scratch per worker, sliced to the read length, reused across fetches. The fetch chain serialises `runFetch`, so no two reads hold the scratch at once. The shorter-second-body test covers the tail of a longer first body.
- **Prose, structure and boundary**. No new `unsafe`, no new `as` cast, `prose_check.py` clean, `fmt`, `clippy`, `tsc` and `eslint` clean. No `wasm-bindgen` outside `ocelli-wasm`. No pixel crosses the main-thread boundary. No second copy of the LUT chain: the histogram and the percentile samples route are fusions of `ocelli-pixel`'s own arithmetic with differential proofs, not a tier path.

## Limitations and handoff

- Not exercised in this pass: the session's u16 commits (`commit_cached_frame_u16`, `cache_frame_u16`, `remember_u16_frame`) and the render worker's u16 commit and cache path, which belong to the u16 handoff area, not this one. I ran `packages/core/src/stack-render.worker.test.ts` only for probe P2 and not as a suite. The staging direct-copy path in `crates/ocelli-wasm/src/decode_support.rs` is the other decode area and was not reviewed here beyond its call from `stage_parsed`.
- Not exercised: the wasm boundary suite, `cpu-canvas.mjs`, any `stack.mjs` mode, the oracle and the matched batch, all of which need a browser or a GPU or the operator's host. No GPU or browser evidence is claimed by this pass.
- `u16_admission_timing` (`crates/ocelli-wasm/src/remote.rs`, ignored) is a timing instrument and was not run. The CPU claims in the plan remain recorded, not re-measured.
- The README and the two folder-viewer HTML files were checked only for decode-side staleness. This diff adds no user-facing sentence about the u16 wire or the decode worker, so none of the three is stale from this area.
- The three TypeScript mutation findings (S2, S3, S4) were run against the copy's `vitest` with the shared `node_modules` symlinked into the copy. The Rust mutations were run with `CARGO_TARGET_DIR=/tmp/opencode/target-f325-decode`.
- This is a bounded clean review of the decode area, not a sprint-readiness statement. The two defects are a false doc comment and a false plan sentence. Both have concrete smallest regressions above. The remediation is implementation work and needs a fresh independent pass over the changed material.
