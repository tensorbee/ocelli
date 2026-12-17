# F-325 review, pass 2, decode area

**Reviewed**: the staged tree `ddf0fc78b58dcd25ed121c21b513e9ef377bab2e` (`git write-tree` at HEAD `2326a56a`), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel/src/{auto_window,percentile_window,stored_pixel,lut,lib}.rs`, `crates/ocelli-pixel/tests/{auto_window_histogram,percentile_window_samples}.rs`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{bulk,stack-decode.worker}.ts`, the u16 wire (`compact_word` in `crates/ocelli-cache/src/image.rs`, `samples_all_exact`, `sampleFormat`), `docs/lld/pixel-pipeline.md`, and the decode claims in `.claude/plans/F-325-design.md` and `docs/sprints/AS_BUILT.md`. The remediation of pass 1 was read as `git diff 8d08a50c ddf0fc78`. No unstaged tracked path was reviewed.

**Author / reviewer**: the author is the implementer of the WIP commit `2326a56a` and the staged edits. This pass is an independent reviewer. No subagents were spawned. Every probe and mutation ran in a throwaway copy at `/tmp/opencode/f325p2-decode` with `CARGO_TARGET_DIR=/tmp/opencode/target-f325p2-decode`. The worktree's tracked and staged files were not modified. The reviewed tree hash is unchanged at the end of the pass.

**Result**: 3 defects, 1 smell, 6 nitpicks.

## Acceptance challenged

- **AC5**, the 16-bit unpack word loop against the generic loop. Challenged with M1, the sign extension `1 << BitsStored` changed to `1 << (BitsStored - 1)`. The exhaustive `every_sixteen_bit_container_unpacks_identically` went red at Bits Stored 1, Signed, container `0x0001`. The observation rejects an off-by-one extension.
- **AC12**, the decoded-samples digest. M1 also turned `the_decoded_samples_match_the_recorded_digest` red, so a fast-path byte change in a signed CT frame fails by name.
- **AC6**, the histogram auto window against the pool of one. Challenged with four independent mutations: M2 `rank_high` from `99n/100` to `98n/100`, M3 the stride `+ 1`, M18 the stored-zero rule from `bits & 0x7fff_ffff == 0` to `bits == 0`, M19 the left-out fold from `>=` to `>`. M2 red in `..._fast_subset` and `negative_zero_is_left_out_by_the_histogram_route`, M3 red in four tests including `..._strided_frames`, M18 red in `negative_zero_is_left_out_by_the_histogram_route` and `..._fast_subset`, M19 red only in `histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie`. The observations reject a rank change, a stride change, a positive-zero-only rule and a last-seen tie.
- **AC7**, the percentile window over stage 1's samples against the frame route. Challenged with M4, the stride argument changed from `slots.len()` to `samples.len()`, and M17, the selected rank halved. M4 red in three tests including `exact_prefix_at_the_stride_boundary_is_the_same`, M17 red in eight including the hand-computed `the_trial_pt_slice_agrees`.
- **AC10, AC13**, the u16 wire's admission and byte order. Challenged with M5, `to_le_bytes` changed to `to_be_bytes`. `decode_reports_the_u16_wire_only_for_exact_samples` and `the_u16_wire_writer_refuses_a_partial_frame` went red. The observation rejects a byte-order flip.
- **AC11**, the staged identity wire. Challenged with M6, study and series swapped. `the_staged_identity_wire_is_the_triple_joined_by_backslash` went red.
- **The stage 1 write**, the tightened modality loop against `ModalityTransform::apply`. Challenged with M7, slope and intercept swapped in the hoisted rescale branch. Both modality tests went red.
- **The fast-path entry tests**, which claim the fast path is entered and not only equivalent. Challenged with M8, the 16-bit dispatch forced onto the generic loop, and M9, the rescale branch forced false. Each turned only its own entry test red while the equivalence tests stayed green, which is what the entry tests exist for.
- **`histogram_index`**, the fast decomposition against `exact_f32_integer`. Challenged with M10, the exponent range widened from `127..=150` to `127..=151`. The dense subset test went red.
- **The pass-1 remediations**, each against the mutation pass 1 named. M11 admits `-0.0` in `samples_all_exact` and writes word 0, and `decode_reports_no_u16_wire_for_a_negative_zero_sample` went red. M8-narrow admits only `-0.0` in the percentile filter, and `negative_zero_from_a_negative_slope_is_filtered_by_both` went red with the other 12 tests green. M13 removes the bulk sink's u16 guard so the u16 branch falls through to `commitAllocated`, and the new sink test went red. M14 reduces the decode worker's condition to `u16Len !== 0`, and the new cross-check test went red. M15 changes the bulk whole-word check from `% 2` to `% 4`, and the new six-byte test went red.
- **The D2 remediation's replacement sentence**, "both workers ship in the same `@ocelli/core` build, so a decode worker and a render worker are never mismatched". Challenged with the exported custom decode factory. See D2.
- **Unchanged consumers**. The folder viewer's `auto_window_frame` keeps the generic per-container read and its own pool, and `cargo test -p ocelli-pixel --test auto_window_frame` passed 5 tests. `writeFrame`'s f32 route is unchanged, and the `writeFrame` group in `bulk.test.ts` passed.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | worktree at HEAD `2326a56a` | Executed now | `ddf0fc78b58dcd25ed121c21b513e9ef377bab2e`, unchanged at the end of the pass |
| `cargo test -p ocelli-pixel --lib` | copy of the staged tree | Executed now | exit 0, 57 passed, 1 ignored. Includes both exhaustive unpack tests and `the_sixteen_bit_container_enters_the_word_loop` |
| `cargo test -p ocelli-pixel --test percentile_window_samples` | copy | Executed now | exit 0, 13 passed |
| `cargo test -p ocelli-pixel --test auto_window_histogram` | copy | Executed now | exit 0, 5 passed, 1 ignored |
| `cargo test -p ocelli-pixel --test auto_window_frame` | copy | Executed now | exit 0, 5 passed in 69.39s |
| `cargo test -p ocelli-wasm --lib --no-default-features --features decode-worker` | copy | Executed now | exit 0, 38 passed, 1 ignored |
| `cargo test -p ocelli-wasm --test decode_equiv --no-default-features --features decode-worker` | 512 by 512 signed CT fixture | Executed now | exit 0, 1 passed |
| `cargo test -p ocelli-wasm --test remote_independent --no-default-features --features decode-worker` | copy | Executed now | exit 0, 58 passed |
| `cargo clippy -p ocelli-pixel --all-targets -- -D warnings` | copy | Executed now | exit 0 |
| `cargo clippy -p ocelli-wasm --all-targets --no-default-features --features decode-worker -- -D warnings` | copy | Executed now | exit 0 |
| `cargo fmt --all --check` | copy | Executed now | exit 0 |
| `./node_modules/.bin/vitest run packages/core/src/bulk.test.ts` | copy, shared `node_modules` symlinked | Executed now | exit 0, 56 passed |
| `./node_modules/.bin/vitest run packages/core/src/stack-decode.worker.test.ts` | copy | Executed now | exit 0, 31 passed |
| `./node_modules/.bin/vitest run packages/core/src/stack-render.worker.test.ts -t "refuses a frame with no sampleFormat"` | copy | Executed now | exit 0, 1 passed, 42 skipped |
| `./node_modules/.bin/tsc --build tsconfig.json` | copy | Executed now | exit 0 |
| `./node_modules/.bin/eslint packages/core/src/{bulk,stack-decode.worker}.ts` and their tests | copy | Executed now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | Executed now | exit 0, `OK: voice rules clean over 2506 file(s)` |
| `git diff --cached 5b0ca350 -- crates/ocelli-pixel/src crates/ocelli-wasm/src/remote.rs` filtered for `unsafe` and `as` | staged tree | Executed now | no new `unsafe`, no new `as` cast |
| M1 sign extension off by one | copy | Executed now | exit 101, `every_sixteen_bit_container_unpacks_identically` red at Bits Stored 1, Signed, `0x0001` |
| M1 and `decode_equiv` | copy | Executed now | exit 101, `the_decoded_samples_match_the_recorded_digest` red |
| M2 `rank_high` to `98n/100` | copy | Executed now | exit 101, 2 histogram tests red |
| M3 histogram stride `+ 1` | copy | Executed now | exit 101, 4 histogram tests red |
| M4 samples-route stride argument `slots.len()` to `samples.len()` | copy | Executed now | exit 101, 3 percentile tests red including `exact_prefix_at_the_stride_boundary_is_the_same` |
| M5 u16 wire `to_le_bytes` to `to_be_bytes` | copy | Executed now | exit 101, 2 wasm lib tests red |
| M6 study and series swapped in `identity_wire` | copy | Executed now | exit 101, the identity wire test red |
| M7 slope and intercept swapped in the hoisted rescale | copy | Executed now | exit 101, both modality tests red |
| M8 the 16-bit dispatch forced onto the generic loop | copy | Executed now | exit 101, only `the_sixteen_bit_container_enters_the_word_loop` red, equivalence tests green |
| M9 the rescale branch forced false | copy | Executed now | exit 101, only `the_rescale_selection_takes_the_hoisted_branch` red |
| M10 `histogram_index` exponent range `127..=150` to `127..=151` | copy | Executed now | exit 101, `histogram_index_matches_exact_f32_integer_on_a_dense_subset` red |
| M11 admit `-0.0` in `samples_all_exact` and write word 0 | copy | Executed now | exit 101, 37 passed, only `decode_reports_no_u16_wire_for_a_negative_zero_sample` red |
| M8-narrow admit only `-0.0` in the percentile filter | copy | Executed now | exit 101, only `negative_zero_from_a_negative_slope_is_filtered_by_both` red, 12 green |
| M13 the bulk u16 branch falls through to `commitAllocated` | copy | Executed now | exit 1, only the new sink test red, 55 green |
| M14 decode worker `useU16 = u16Len !== 0` | copy | Executed now | exit 1, only the new cross-check test red, 30 green |
| M15 bulk whole-word check `% 2` to `% 4` | copy | Executed now | exit 1, only the new six-byte test red, 55 green |
| M17 samples-route rank halved | copy | Executed now | exit 101, 8 percentile tests red including `the_trial_pt_slice_agrees` |
| M18 stored-zero rule `bits & 0x7fff_ffff == 0` to `bits == 0` | copy | Executed now | exit 101, 2 histogram tests red |
| M19 left-out fold `>=` to `>` | copy | Executed now | exit 101, only the tie test red |
| M16 `write_u16_wire` alone admits `-0.0` | copy | Executed now | exit 0, 38 wasm lib tests and 58 `remote_independent` tests green. This is S1 |
| `histogram_index_matches_exact_f32_integer_on_every_bits` and `histogram_route_matches_the_pool_on_two_thousand_random_frames` | copy, release | Prior receipt, pass 1, unchanged source | exit 0, 22.64s and 8.28s |

## Defects

### D1, `decode_staged`'s doc still says the VOI LUT wire is the only buffer it reserves

**Where**: `crates/ocelli-wasm/src/remote.rs:1424-1426`, against the u16 wire's reservation at `:1663` and the mask wire's at `:1808-1825`.

**What**: the doc says "No route-owned buffer is allocated here, except the VOI LUT wire's one reservation at the first decode of a frame that carries an item." `decode_staged` also reserves `staged.u16_wire` at the first decode whose samples are all exact, one word per sample, and it already reserved `staged.mask_wire` at the first masked decode before this story.

**Why it is wrong**: the sentence is an enumeration of the function's allocations, and it omits two of the three. The microscope's severity table makes a false claim in prose a defect. The plan's own area E states the u16 buffer is "reserved once per decode instance and never resized" (`.claude/plans/F-325-design.md:836-838`), so the buffer is real and the sentence is stale in a way this diff created.

**Evidence**: `grep -n "No route-owned buffer" crates/ocelli-wasm/src/remote.rs` returns `:1425`, and `grep -n "u16_wire = vec!"` returns `:1663`. `git show 5b0ca350:crates/ocelli-wasm/src/remote.rs` prints the same sentence, so the mask omission is pre-existing and the u16 omission is this diff's.

**Scope and regression**: affected consumer is a reader of the decode route's allocation contract, including the render worker's `stack.mjs --memory` row. No behaviour changes. The smallest meaningful fix is to name the u16 wire's reservation beside the VOI LUT wire's, and the mask wire's in the same sentence.

### D2, the D2 remediation introduced a new absolute compatibility claim that the custom decode factory falsifies

**Where**: `.claude/plans/F-325-design.md:446-450`, against `packages/core/src/stack-workers.ts:410-414` and `:428-431`.

**What**: the replacement sentence says "both workers ship in the same `@ocelli/core` build, so a decode worker and a render worker are never mismatched." `openStackDecodePool` is exported (`packages/core/src/index.ts:315`) and takes `options.decodeWorker`, a caller-supplied factory. A caller that supplies a decode worker from another build has a decode worker and a render worker from different builds, and a frame from an older decode worker carries no `sampleFormat`, which the render worker refuses at `packages/core/src/stack-render.worker.ts:678-681`.

**Why it is wrong**: the conclusion is a universal that the supported custom factory falsifies. This is the same claim pass 1 found false (D2 of pass 1) restated, and the fix narrowed it without removing the absolute. The microscope's severity table makes a false claim in prose a defect.

**Evidence**: `grep -n "openStackDecodePool\|decodeWorker" packages/core/src/index.ts packages/core/src/stack-workers.ts` shows the exported factory. `./node_modules/.bin/vitest run packages/core/src/stack-render.worker.test.ts -t "refuses a frame with no sampleFormat"` passed, so the refusal is real. No probe supplies an old decode worker, so the mismatch is derived from the exported option and not executed end to end.

**Scope and regression**: affected caller is a custom decode factory. The stock pool is safe. The smallest meaningful fix is to qualify the sentence with "in the stock pool", or to name the factory as the one exception.

### D3, the AS_BUILT entry says no new hand-computed fixture, and there are several

**Where**: `docs/sprints/AS_BUILT.md:9643-9645`, against `crates/ocelli-pixel/tests/percentile_window_samples.rs:344-367`, `crates/ocelli-pixel/tests/auto_window_histogram.rs:341-361` and `:369-382`.

**What**: the entry says "No new hand-computed fixture, because no new pixel arithmetic is introduced." `the_trial_pt_slice_agrees` hand-computes 16,368 kept, rank 16,286, width 994 and centre 497, with the derivation in its comment. `histogram_route_matches_the_pool_on_a_whole_histogram_all_left_out` asserts `want.low` is 65,535. `negative_zero_is_left_out_by_the_histogram_route` asserts 50 counted and `low` 1.0.

**Why it is wrong**: the claim is a completion statement in the delivery record, and the tree contradicts it. The plan's Tests table calls these rows "fixture and random" (`.claude/plans/F-325-design.md:1341`), so the plan and the ledger disagree.

**Evidence**: the three tests named above passed clean, and I re-derived `the_trial_pt_slice_agrees` by hand: 16,384 samples over a period of 1000 give 16 zeros, so 16,368 kept, `floor(16,368 * 0.995)` is 16,286, and the ascending value there is 994, whose half is 497. The fixture is hand-computed, not copied from the implementation.

**Scope and regression**: affected consumer is the delivery record and any later fixture-provenance audit. No behaviour changes. The smallest meaningful fix is to name the hand-computed fixtures, or to say that the new fixtures hand-compute existing arithmetic rather than new arithmetic.

## Smells

### S1, the one-pass u16 writer's refusal on a reserved buffer is unproven at route level

**Where**: `crates/ocelli-wasm/src/remote.rs:1682-1687` (the reserved-buffer branch) and `:2604-2618` (`write_u16_wire`), against the new test at `:4257-4276`.

**What**: the decode route has two admission sites. On the first eligible decode it calls `samples_all_exact` (`:1660`). On every later decode it calls `write_u16_wire` directly (`:1683`), which refuses a non-exact sample through `compact_word(...)?`. The new `decode_reports_no_u16_wire_for_a_negative_zero_sample` stages a fresh instance, so it exercises only the first site. The `above`, `negative` and `fraction` fixtures in `decode_reports_the_u16_wire_only_for_exact_samples` are also fresh instances. `the_u16_wire_writer_refuses_a_partial_frame` calls the function directly with 65,536.0 but never with `-0.0`.

**Why it will cause a defect later**: mutation M16 changes only `write_u16_wire` to admit `-0.0`, and all 38 `ocelli-wasm` lib tests and all 58 `remote_independent` tests stay green. A multiframe instance whose frame 0 is exact and whose frame 1 is not, reachable because the rescale is per frame, takes the reserved-buffer branch. A future edit there that trusts the reservation and skips `compact_word`, or that special-cases `-0.0`, would send a `-0.0` frame as a u16 wire whose word 0 draws and answers `+0.0`. That is pass 1's D1 failure mode on the second site.

**Evidence**: M16, `cargo test -p ocelli-wasm --lib --no-default-features --features decode-worker` exit 0 with 38 passed, and `cargo test -p ocelli-wasm --test remote_independent --no-default-features --features decode-worker` exit 0 with 58 passed.

**Scope and regression**: affected consumer is the decode worker's u16 handoff on a multiframe instance. The drawn RGBA is unchanged for `-0.0`, but the stored samples a reader answers change. The smallest meaningful regression is a `-0.0` slot asserted `None` in `the_u16_wire_writer_refuses_a_partial_frame`, or a two-frame multiframe fixture whose frame 0 is exact and whose frame 1 is not, asserting frame 1's `sample_bytes_u16()` is 0 after frame 0's is 8.

## Nitpicks

### N1, AC14's line references are stale after the remediation

`.claude/plans/F-325-design.md:579` cites `packages/core/src/stack-decode.worker.test.ts:776` and `:798`. The named tests are at `:781` and `:803` on the staged tree, because the remediation inserted a five-line `u16Len` doc and field. The references match the WIP tree at `2326a56a` and not the tree that will land.

### N2, the plan says every refused decode zeroes the u16 length before returning

`.claude/plans/F-325-design.md:544` says "A refused decode zeroes the length before returning". The zeroing is at `crates/ocelli-wasm/src/remote.rs:1461`, before the samples are written. A refusal after `staged.u16_len = u16_len` at `:1688` does not zero it, and `mask_wire_max` (`:1809`), `write_voi_wire` (`:1855`) and the `u32` conversion at `:1863` are refusals after that point. They are unreachable for a staged frame today, because the mask and VOI wires are reserved to their computed maxima. The claim is over-broad rather than wrong on a reachable path.

### N3, `use.html` still says `auto_window` is a pool of one image

`examples/folder-viewer/src/use.html:797` says "`auto_window(&stored, modality, padding)` is a pool of one image." `auto_window` now tries `auto_window_histogram` first (`crates/ocelli-pixel/src/auto_window.rs:1014-1016`) and falls back to the pool. The returned window is unchanged, so the behaviour sentence is not false, but the description is the fallback only. The plan's user-facing audit did not list this line.

### N4, `writeFrame` ignores a named `u16` form

`packages/core/src/bulk.ts:359` passes `"f32"` to `commitOwned` unconditionally. `writeFrame`'s `meta` is `unknown` (`:336`), and the exported `HandoffMeta` now carries an optional `sampleFormat` (`:66-71`). A caller that passes a u16 wire and a meta naming `"u16"` commits the words as f32 samples, which is a wrong pixel. No shipped caller does this, and `writeFrame`'s doc does not say it is f32-only. The smallest fix is a refusal of any other named form, or one sentence in the doc.

### N5, the decode worker's parity term can never be false

`packages/core/src/stack-decode.worker.ts:444` requires `sampleLen % 2 === 0`. `decode_staged` returns `pixels * 4` or `pixels * 12`, so the term is always true and defends nothing. The live term is `u16Len === sampleLen / 2`.

### N6, the samples route's doc derives its stride from `samples.len()` and the code from the slot count

`crates/ocelli-pixel/src/percentile_window.rs:205` says "The stride is derived from `samples.len()`". The code is `rule.step(slots.len())` at `:241`, where `slots.len()` is `samples.len() / 4` rounded down. The LLD was corrected to say "slot count" by pass 1's N3 (`docs/lld/pixel-pipeline.md:400-401`) and the function doc was not.

## Verified clean

- **`auto_window_histogram`** (`crates/ocelli-pixel/src/auto_window.rs:853-1010`). Read against `AutoWindowPool::add_frame` (`:262-283`), `add_counted` (`:296-334`) and `finish` (`:422-461`). The stride is the pool's `len.div_ceil(2^20)`, the walk visits the same indices, the stored-zero rule covers both zeros, the padding predicate is the pool's `min` and `max` over the same finite bounds, the left-out dedup is by exact stored value because `histogram_index` and `histogram_stored` round-trip, the left-out fold is the pool's first-seen `>=`, the modality stage runs once per distinct stored value that actually appears among the sampled samples, the finiteness check covers every sampled value's modality output, the ranks are the pool's `div_ceil(100)` and `(99n).div_ceil(100)` over the same cumulative counts, and the `counted == 0` Background branch and the window check are the shared `window_from_selection`. `histogram_index` was checked against the reference on a dense subset under M10, and pass 1's exhaustive 2^32 run is a prior receipt on unchanged source. The four mutations M2, M3, M18 and M19 are rejected.
- **`StoredPixelDescription::unpack`'s word loop** (`crates/ocelli-pixel/src/stored_pixel.rs:442-450`, `Word16` at `:304-356`). The mask is `(1 << BitsStored) - 1` and `u16::MAX` at 16, the extension subtracts `1 << BitsStored` from the masked value and negates the magnitude through the same `unsigned_to_f32`, and `signed_to_f32`'s `i64` path is the same arithmetic. M1 rejected an off-by-one. M8 showed the entry test is the only guard that the loop is entered.
- **Stage 1** (`crates/ocelli-wasm/src/remote.rs:2647-2673`). The hoisted branch calls `ocelli_pixel::modality`, the exact expression `ModalityTransform::apply` calls for the rescale selection (`crates/ocelli-pixel/src/lut.rs:257-259`, `:298-302`). M7 rejected a swap, and M9 showed the branch-entry test is the only guard that the hoist is used. The length rule is the previous body's, and the grid test covers every stored count and destination length from 0 to `4n + 16`, including the bytes written before a refusal.
- **`positive_percentile_window_samples`** (`crates/ocelli-pixel/src/percentile_window.rs:231-264`). The stride is over the same slot count, the bit filter is equivalent to `v > 0.0 && v.is_finite()` for every bit pattern including both zeros, both infinities, NaN and the subnormals, the `u32` selection places the same bits as `f32::total_cmp` because every kept value is positive and finite, the rank is the shared `floor_index`, and the `Empty`, `Scratch` and `TooFew` refusals are the frame route's. M4 and M17 are rejected.
- **The u16 wire** (`crates/ocelli-wasm/src/remote.rs:1659-1688`, `samples_all_exact` `:2591`, `write_u16_wire` `:2604`). Both sites apply `compact_word`, whose bias round trip admits exactly `0..=65535` and refuses `-0.0`, negatives, fractions, NaN and both infinities (`crates/ocelli-cache/src/image.rs:519-528`). `write_u16_wire` refuses a partial frame and a wire of the wrong length. The buffer is reserved once and never resized, and a later frame of a different sample count falls back to f32 because the word count disagrees. `u16_len` is zeroed at the entry of every decode, so a Frame or WrongUid refusal answers zero, which `a_refused_decode_leaves_no_wire_length_answering` proves. M5 rejected a byte-order flip.
- **The u16 wire's f32 equivalence.** `f32::from(word)` of an admitted word is the bit pattern the f32 wire carried, because `compact_word`'s round trip is bit-exact, so the u16 wire is the same samples or it is not sent. The decode worker's `meta.bytes` is the wire's length, and the render worker's `expectedWireBytes` halves the facts record's f32 length, which is the same value.
- **`bulk.ts` routing** (`packages/core/src/bulk.ts:589-681`). A u16 wire is committed only through the u16 export, a sink without the method throws `ExportUnavailable` before the f32 route, an odd length is refused before `alloc`, an unknown form is refused before `alloc`, an absent form is `f32`, and a refused commit releases the ticket. M13 and M15 are rejected, and the absent-form test passes.
- **The decode worker's u16 length cross-check** (`packages/core/src/stack-decode.worker.ts:444`). M14 is rejected, and the fallback to f32 is proven by the new test.
- **The body-read scratch** (`packages/core/src/stack-decode.worker.ts:225`, `:588-590`, `:606-660`). One scratch per worker, sliced to the read length, and the fetch chain serialises `runFetch`, so no two reads hold it at once. `holdSessionBytes` copies `byteLength` bytes from the view, so a subarray of a larger scratch is copied correctly.
- **The pass-1 findings**. D1's false doc comment is corrected and the route test is red under M11, with the second admission site covered by S1. D2's plan sentence is corrected and the render worker's refusal is proven. S1, S2, S3 and S4 each have a new test that is red under the mutation pass 1 named and green otherwise. N1, N2 and N3 are corrected in the LLD and the plan. None of the remediations introduced a new behaviour change.
- **Prose, structure and boundary**. No new `unsafe`, no new `as` cast, `prose_check.py` clean, `fmt`, `clippy`, `tsc` and `eslint` clean. No `wasm-bindgen` outside `ocelli-wasm`. No pixel crosses the main-thread boundary. The histogram and the percentile samples route are fusions of `ocelli-pixel`'s own arithmetic with differential proofs, not a tier path and not a second LUT chain.

## Limitations and handoff

- Not exercised in this pass: the session's u16 commits (`commit_cached_frame_u16`, `cache_frame_u16`, `remember_u16_frame`), the render worker's u16 commit and cache path, and the staging direct copy in `crates/ocelli-wasm/src/decode_support.rs`, which belong to the u16 handoff and staging areas. I ran `packages/core/src/stack-render.worker.test.ts` only for the absent-form case and not as a suite.
- Not exercised: `crates/ocelli-pixel/tests/auto_window.rs` (995s in pass 1) and the two ignored exhaustive tests, all on unchanged source, and their pass-1 receipts stand. `u16_admission_timing` is a timing instrument and was not run.
- Not exercised: the wasm boundary suite, `cpu-canvas.mjs`, any `stack.mjs` mode, the oracle and the matched batch, which need a browser, a GPU or the operator's host. No GPU or browser evidence is claimed by this pass.
- The three TypeScript mutations were run against the copy's `vitest` with the shared `node_modules` symlinked into the copy. The Rust mutations were run with `CARGO_TARGET_DIR=/tmp/opencode/target-f325p2-decode`. Every mutated file was restored byte for byte and checked with `cmp` against the worktree.
- D3 is in the lead's ledger area and overlaps the session reviewer's AS_BUILT coverage. It is reported here because it is a false claim about this area's fixtures.
- This is a bounded clean review of the decode area, not a sprint-readiness statement. The three defects are documentation claims, and the smell is a coverage gap on a live path. The remediation is implementation work and needs a fresh independent pass over the changed material.
