# F-325 review, pass 3, decode area

**Reviewed**: the staged tree `3f4a2dc99178c79f6b544fe1cbc03bb1a44101b0` (`git write-tree` in `/data/projects/ocelli-wt/f325`, HEAD `2326a56a`, base `5b0ca350`), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel/src/{auto_window,percentile_window,stored_pixel}.rs` and their tests, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, the `auto_window` sentence in `examples/folder-viewer/src/use.html`, and the plan's areas E and F. The remediation since pass 2 was read as `git diff ddf0fc78 3f4a2dc9`. No unstaged tracked path exists.

**Author / reviewer**: the author is the implementer of the WIP commit and the staged remediation. This pass is an independent reviewer subagent with no part in the implementation. No further subagents were spawned. Every probe and mutation ran in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p3-decode` with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-decode` and `-j 2`. The worktree was not modified, the copy was compared with `diff -rq` against it after the last restore and was identical, and the tree hash is unchanged at the end of the pass.

**Result**: 1 defect, 2 smells, 4 nitpicks.

## Acceptance challenged

- **Pass 2 S1**, `write_u16_wire` on the reserved-buffer branch. M16 (`write_u16_wire` alone maps `-0.0` to `+0.0` before `compact_word`) now turns `the_u16_wire_writer_refuses_a_partial_frame` red at `remote.rs:4333`, 37 green. Closed at unit level, which pass 2 named as an acceptable regression.
- **Pass 2 D1, D2, D3**. The `decode_staged` doc names all three one-time reservations, and I checked each against the code: mask at `:1810-1826`, VOI LUT at `:1845-1856`, u16 at `:1661-1683`, each guarded by its address being zero. The plan names the custom `decodeWorker` factory as the exception. The AS_BUILT entry names the hand-computed fixtures. All three closed.
- **Pass 2 N1, N3, N6**. AC14's references are `:781` and `:803`, which is where the tests are. `use.html:797` now says `auto_window` returns the pool-of-one window through a histogram when it can. The samples route's doc says the stride is the slot count. Closed. N2 is half closed (see N1 below). N5 is unchanged and stays a nitpick.
- **Pass 2 N4 remediation**, the new `writeFrame` doc sentence. I challenged it with a stand-in sink that has no `commitAllocated`. The sentence is false there. See D1.
- **AC10**, `compact_word`. An independent exhaustive probe over all 2^32 bit patterns compared it with a reference (sign bit clear, finite, `trunc(v) == v`, `v <= 65535`). 0 mismatches.
- **AC7**, the percentile bit filter. An exhaustive probe over all 2^32 patterns compared `bits & 0x8000_0000 == 0 && bits != 0 && exponent != 0xff` with `v > 0.0 && v.is_finite()`. 0 mismatches. Mutations ME (drop subnormals) and MD (drop the exponent test) went red in 3 and 2 tests.
- **AC6**, the histogram route against the pool. I re-derived it against `add_frame` and `add_counted`. A fresh probe on counted values in -65,536 through -1 (200,001 samples, identity and slope -0.7 with intercept 3, with and without padding), a counted -65,536 pair, and a `-0` intercept with slope -1 frame agreed with the pool by bits on the unmutated tree. Three mutations show what the suite does not pin: MA (route never entered), MH (`histogram_stored(0)` answers -65,535) and MH2 (every counted value below -32,768 mapped to its positive magnitude). All three passed every test. See S1 and S2. MB (padding `>=` to `>`) went red in 3 tests.
- **AC13 and AC15**, the TypeScript u16 routing. I re-ran M13, M14 and M15. Each turned exactly one test red, 86 green.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | worktree, start and end | Executed now | `3f4a2dc9...`, unchanged |
| `cargo test -p ocelli-wasm --lib --no-default-features --features decode-worker` | copy | Executed now | exit 0, 38 passed, 1 ignored |
| `cargo test -p ocelli-wasm --test decode_equiv --test remote_independent` (decode-worker) | copy | Executed now | exit 0, 1 and 58 passed |
| `cargo test -p ocelli-pixel --lib --test auto_window_histogram --test percentile_window_samples` | copy | Executed now | exit 0, 57, 5 and 13 passed |
| `vitest run bulk.test.ts stack-decode.worker.test.ts` | copy, shared `node_modules` | Executed now | exit 0, 87 passed |
| `cargo fmt --all --check` | copy | Executed now | exit 0 |
| Exhaustive `compact_word` against reference, 2^32 patterns | standalone `rustc -O` probe | Executed now | 0 mismatches, 15.4 s |
| Exhaustive percentile bit filter against `v > 0 && finite`, 2^32 patterns | standalone probe | Executed now | 0 mismatches |
| M16 `write_u16_wire` maps `-0.0` to `+0.0` | copy | Executed now | exit 101, only `the_u16_wire_writer_refuses_a_partial_frame` red |
| MA `auto_window` never takes `auto_window_histogram` | copy | Executed now | exit 0, 57, 5 and 13 green. S1 |
| MB histogram padding `sample.0 >= low` to `>` | copy | Executed now | exit 101, 3 histogram tests red |
| MH `histogram_stored` maps magnitude 65,536 to 65,535 | copy | Executed now | exit 0, all green. S2 |
| MH2 `histogram_stored` negative only for index >= 32,768 | copy, debug and release with `--ignored` | Executed now | exit 0, 5 green, and the 2,000-frame test green in 9.05 s. S2 |
| ME percentile filter `bits != 0` to `bits > 0x007f_ffff` | copy | Executed now | exit 101, 3 red |
| MD percentile filter drops the exponent test | copy | Executed now | exit 101, 2 red |
| M13, M14, M15 (pass 2's TypeScript mutations) | copy | Executed now | exit 1, one red each, 86 green |
| Probe: counted deep negatives and a counted -65,536 through `auto_window` against the pool | copy, temporary test, deleted | Executed now | exit 0, 4 windows equal by bits |
| Probe: `writeFrame` with `sampleFormat: "u16"` into a sink with only `alloc` and `commit_frame` | copy, temporary vitest, deleted | Executed now | no throw, `commit_frame` received the meta with `sampleFormat: "u16"`. D1 |
| `histogram_index` exhaustive and the stored-pixel exhaustive tests | pass 1 and pass 2 receipts | Prior receipt, source unchanged since | exit 0 |

## Defects

### D1, `writeFrame`'s new doc says a `sampleFormat` meta is refused, and on a stand-in sink it is committed

**Where**: `packages/core/src/bulk.ts:336-338`, against the guard at `:346`.

**What**: the pass 2 N4 remediation added "The bytes are always f32 samples. A u16 wire goes through `acceptTransferredFrame`, and a meta naming a `sampleFormat` is refused here as an unknown key." The unknown-key check runs only inside `if (session.commitAllocated !== undefined)`. `BulkSink.commitAllocated` is optional, and the interface documents a sink without it as "a stand-in sink that still commits by address" (`:94-96`). With such a sink `writeFrame` passes the meta to `commit_frame` unchecked.

**Why it is wrong**: the sentence states an unconditional refusal that the code makes only for one kind of sink. The microscope's severity table makes a false claim in prose a defect. The failure it hides is the one N4 named: a u16 wire committed as f32 words is a quietly wrong pixel.

**Evidence**: a temporary vitest in the copy built `{ alloc, commit_frame }` and called `writeFrame(memory, sink, words, { viewport: 0, columns: 2, rows: 2, generation: 0, sampleFormat: "u16" })`. It did not throw, and `commit_frame` received `{"viewport":0,"columns":2,"rows":2,"generation":0,"sampleFormat":"u16"}`.

**Scope and regression**: this affects callers of the exported `writeFrame` and `BulkSink` that use a stand-in sink. `sessionBulkSink` always has `commitAllocated`, so the stock route is safe. The smallest fix is one of two. Either qualify the sentence to the ticketed sink, or refuse any `sampleFormat` key before the `commitAllocated` branch. The second makes the sentence true for every sink and needs a one-line test with the stand-in sink above.

## Smells

### S1, no test proves `auto_window` enters the histogram route

**Where**: `crates/ocelli-pixel/src/auto_window.rs:1016`, the dispatch, against `crates/ocelli-pixel/tests/auto_window_histogram.rs` and the lib tests.

**What**: the two other decode fast paths each got an entry test in the earlier passes, because an equivalence test passes when the fast path is never taken. Those are `the_sixteen_bit_container_enters_the_word_loop` with `WORD16_UNPACKS`, and `the_rescale_selection_takes_the_hoisted_branch` with `RESCALE_WRITES`. The histogram route has no such counter. Each test compares `auto_window` with the pool, so with the route disabled both sides are the pool and every test stays green.

**Why it will cause a defect later**: Area F's purpose is the measured gain "auto window 3.50 to about 0.95 ms" (`.claude/plans/F-325-design.md:946`). An edit that makes `histogram_index` refuse every sample, or that reorders the dispatch, quietly reverts that gain with a green suite. The plan's sentence that the review fixes "add the fast-path entry tests" (`:915`) reads as covering all three fast paths.

**Evidence**: MA replaced the dispatch so `auto_window_histogram` is never called. `cargo test -p ocelli-pixel --lib --test auto_window_histogram --test percentile_window_samples` exit 0, with 57, 5 and 13 passed.

**Scope and regression**: this costs performance, not correctness. The pool answer is the same. The smallest regression is a `#[cfg(test)]` counter in `auto_window_histogram`'s success path, plus one test asserting that a 16-bit frame increments it and a fractional frame does not. That is the pattern the other two fast paths use.

### S2, counted stored values from -65,536 through -32,769 are never exercised, so a wrong `histogram_stored` there passes every test

**Where**: `crates/ocelli-pixel/src/auto_window.rs:819-829` (`histogram_stored`), against the draws at `crates/ocelli-pixel/tests/auto_window_histogram.rs:99-108` and the whole-histogram test at `:341-366`.

**What**: the histogram admits stored values -65,536 through 65,535 and maps each counted index back to a stored value through `histogram_stored` before the modality stage. Every counted value in the suite comes from `unsigned` (0 through 65,535), `signed` (-32,768 through 32,767) or small literals. The one test that places -65,536 and every value below -32,768 in a frame makes them all padding. Left-out values are deduplicated from the sample itself and never pass through `histogram_stored`, so that test does not reach it. No lib test calls `histogram_stored` or asserts its round trip with `histogram_index`, which its doc claims (`:817-818`).

**Why it will cause a defect later**: these values are reachable. A signed 32-bit container with Bits Stored 17 or more stores them, and so can any caller of the public `auto_window`. A future edit to the negative branch or to the 65,536 special case would change the modality value counted for those samples, and with it the 1st percentile and the window, with a green suite. That is a quietly wrong window. The plan's "The histogram route equals the pool on the fast subset and on two thousand random frames" (`.claude/plans/F-325-design.md:931-932`) claims coverage of a subset the draws do not span.

**Evidence**: MH (`map_or(65_536.0, ...)` to `65_535.0`) passed all 5 histogram tests. MH2 (`index < HISTOGRAM_ZERO` to `index >= 32_768 && index < HISTOGRAM_ZERO`, so every counted value below -32,768 is taken as positive) passed all 5. It also passed the ignored 2,000-frame test in release, 9.05 s. On the unmutated tree a probe of 200,001 counted values in -65,536 through -1 agreed with the pool by bits under two rescales, with and without padding, so the code is right today and the gap is coverage only.

**Scope and regression**: this affects `auto_window` callers whose stored values fall below -32,768: the decode route's automatic window and any library caller. The smallest regression is a `check` over a counted frame drawn from -65,536 through 65,535, with a non-identity rescale, in `histogram_route_matches_the_pool_on_the_fast_subset`. A second option is a lib test that `histogram_index(histogram_stored(i)) == Some(i)` with the exact value for every index. Either goes red under MH and MH2.

## Nitpicks

### N1, the plan's area E still says a refused decode zeroes the length before returning

`.claude/plans/F-325-design.md:855-857` keeps "A refused decode zeroes the length before returning". The state table at `:546` was corrected to "Every decode zeroes the length before it writes the samples". The area E sentence is the one pass 2 N2 named, and it is still over-broad. The refusals after `:1690` are unreachable today, so this is not a reachable-path error.

### N2, Area F's line references are stale by one or two lines

`.claude/plans/F-325-design.md:906-907` cites `percentile_window.rs:231` and `remote.rs:1642`. `:900` cites `write_modality_samples` at `remote.rs:2647`, and `:912` cites `identity_wire` at `remote.rs:2976-2991`. On the staged tree they are at `:232`, `:1644`, `:2649` and `:2978`, moved by the D1 doc fix.

### N3, two allocation comments describe only one route

`crates/ocelli-wasm/src/remote.rs:1750-1754` says the automatic window "materialises only its own pool of at most 2^20 values". On the histogram route it materialises a 512 KiB count array and its bounded side buffers instead, and the pool only on fallback. `packages/core/src/stack-decode.worker.ts:219-221` says a same-shape stack "allocates nothing per slice". The stream's chunk views and the `chunks` array are still per slice. Only the joined body buffer is reused, which `:586-587` says correctly.

### N4, the decode worker's message list omits `warm`

The header at `packages/core/src/stack-decode.worker.ts:17-23` lists every main-to-worker message. It does not list the new `{ kind: "warm" }` that `dispatch` accepts at `:877-884` and `warmStackDecoder` posts. The list is incomplete, not false.

## Verified clean

- **`Word16`** (`stored_pixel.rs:304-356`). `StoredBits::new` refuses Bits Stored 0 and any High Bit other than Bits Stored minus one, so `bits_stored - 1` cannot underflow and the shift is always zero. The mask, the sign extension and the magnitude conversion match `stored_sample` and `signed_to_f32`. Both lengths are checked before dispatch, so the `as_chunks` zip covers every sample. Pass 1 and pass 2's exhaustive receipts stand on unchanged source.
- **`auto_window_histogram`** (`auto_window.rs:853-1005`), re-derived independently against `add_frame` and `add_counted`. The checks are the same in each route: the same error precedence (padding validity, then empty), the same stride and visited indices, and stored zero by `bits & 0x7fff_ffff`. Padding containment matches `StoredRange::contains` on the min and max bounds. Left-out dedup by exact stored value keeps first-seen order, so the `>=` fold sees equal modality values in the pool's order. `NonFiniteModality` covers the same distinct set. Cumulative ranks equal `select_nth_unstable_by` under `total_cmp`, including duplicate modality values from distinct stored values. `counts` cannot saturate because at most 2^20 samples are walked. `frames` is 1. The fallback on a non-integer sample discards every partial buffer. The doc's buffer sizes (512 KiB, 128 KiB, 131,073 left-out entries in a 262,144 capacity, 1 MiB of pairs) check out.
- **`positive_percentile_window_samples`** and its call (`remote.rs:1624-1648`). `staged.samples` is sized `sample_len` at stage (`:1052`), and for a monochrome frame that is `4 * sample_count`, so the new length refusal is unreachable and the stride equals the old route's over `stored_scratch`. Stage 1's hoisted rescale writes the values the old route computed through `transform.apply`. The bit filter is exhaustively equal to the old predicate.
- **`compact_word`** is exhaustively the u16 rule. Both admission sites apply it, `write_u16_wire` refuses a wrong-length wire and a partial frame, and a partially written reserved buffer is never reported because `u16_len` is 0. A colour frame's exact RGB display values may take the u16 wire, and the render worker's three-samples rule (AC13) covers that.
- **The decode worker's u16 selection** (`stack-decode.worker.ts:443-452`). `meta.bytes` is the transferred buffer's length, the facts record still carries the f32 length, and the cross-check falls back to f32. The body scratch is used only inside `runFetch`, which `fetchChain` serialises through its awaited `enqueue`, and `stageHeld` copies it into linear memory before the next read.
- **`bulk.ts` u16 routing** (`:589-690`). The form is checked before `alloc`, odd lengths are refused, a sink without the u16 export throws `ExportUnavailable`, and a refused commit releases the ticket. M13, M14 and M15 were re-run and are each red.
- **Docs**. `pixel-pipeline.md:289-295` and `:397-408` match the code. `use.html:797` matches. No new `unsafe`, `as` cast or `wasm-bindgen` outside `ocelli-wasm` in the area.

## Limitations and handoff

- Not exercised: the session's u16 commits, the render worker's u16 path and the staging direct copy, which belong to the session and staging areas. `stack-render.worker.test.ts` was not run.
- Not run: `tests/auto_window.rs` (995 s in pass 1), the ignored exhaustive `histogram_index` and stored-pixel tests, and the timing instruments. Their prior receipts stand on unchanged source.
- No browser, GPU or wasm boundary evidence is claimed. The `writeFrame` probe uses a hand-built stand-in sink, not a generated session.
- The temporary probe files were deleted, and every mutated file was restored from the worktree and checked with `diff -rq`.
- This is a bounded review of the decode area. D1 is a prose defect with a one-line fix. S1 and S2 are coverage gaps on a live fast path where the code is correct today. All three need remediation and a fresh independent pass.
