# F-325 review, pass 8, decode area

**Reviewed**: the staged tree `7aa50b13fce9a6cf3af541e8f654779d638c22d3` (`git write-tree` in `/data/projects/ocelli-wt/f325`, at the start and the end of the pass), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, `examples/folder-viewer/src/use.html`, plan Areas D, E and F, the consumer map and the ACs that name decode tests. The change since pass 7 (`git diff 073b6040 7aa50b13`) touches, in this area, only the plan, the `auto_window` rustdoc and the render worker header. No unstaged tracked change. The untracked `.venv` and `node_modules` links are not part of the tree.

**Author / reviewer**: the author is the F-325 implementer. This pass is an independent reviewer subagent with no part in the implementation or its remediations. No further subagents were spawned. Probes and mutations ran only in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p8-decode` (sources touched after rsync, `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-decode`, `-j 2`, `node_modules` symlinked), deleted at the end with the standalone probe directory `p8-fmt`. The worktree was not modified.

**Result**: 4 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 7 fixes, each checked.** Area E (`.claude/plans/F-325-design.md:877-880`) now says a length disagreement sends the f32 wire, which matches `stack-decode.worker.ts:446-450` and its fallback test. Area F's empty-body list (`:950-951`) no longer names `8fed6832`: `git log -1 --format=%b` line counts are 0 for every listed commit (`63e5b257`, `75808f5f`, `40e4eb4e`, `c655abdf`, `4b90a713`, `3f95f2f6`, `e37f0de5`, `e2f52ab2`) and 3 for `8fed6832`. The render worker header (`stack-render.worker.ts:57`) names `commit_cached_frame_u16`. The plan citations `remote.rs:3239`, `:1441` and `:3358` land on `sample_u16_ptr`, `decode_staged` and the identity wire test. The `auto_window` rustdoc was reworded but still states a false rule (D1).
- **AC15, by probe.** A hand-written sink with `alloc`, `commitAllocated` and `releaseAllocated` and no `commitAllocatedU16` saw no call at all for an odd u16 length (`LengthMismatch`) or a `"u8"` form (`InvalidValue`). A valid u16 handoff then logged `alloc 8`, the eight wire bytes at the allocation, `release 9` and `ExportUnavailable`, with no commit. `sessionBulkSink` over exports without `commit_cached_frame_u16` logged `alloc`, the bytes, `release_bulk 11`, `ExportUnavailable`, no f32 commit, ticket 0. The row's behaviour holds. Its ordering claim is not pinned by any test (D4).
- **Histogram route condition, by probe.** A 2^21-sample frame whose odd samples are 0.5 was answered by the histogram route (`HISTOGRAM_WINDOWS` rose by 1), though its stored values are not all exact integers (D1). The answer equals the pool's because the pool strides the same indices, so this is a prose defect only.
- **`identity_wire` rationale, by probe.** The rustdoc's allocation sequence for `format!` was measured on the pinned toolchain (D2), and Area F's push count was checked against the code (D3).
- **Every AC row naming a decode-side test.** AC5, AC6, AC7, AC10, AC11, AC12, AC13, AC14 and AC15: every named test exists under that name at or beside the cited line (`stored_pixel.rs:904`, `:954`, `auto_window_histogram.rs:141` to `:390`, `percentile_window_samples.rs:262`, `:272`, `:295` to `:367`, `image.rs:1431`, `:1451`, `remote.rs:3358`, `decode_support.rs:356`, `:448`, `:530`, `decode_equiv.rs:194`, `stack-render.worker.test.ts:997` to `:1090`, `stack-decode.worker.test.ts:781`, `:803`).
- **Commit message records, Areas D to F.** `faf71299` (4 body lines, "Show plus draw 673 to 297 us native, bytes identical"), `15624668` (three findings, no number), `43b43e8a` (the accept and handoff numbers), `8fed6832` ("Browser per-slice p50 6.5 to 6.2 ms"), and the empty bodies of `379444cb`, `73e31e48`, `994b978f`, `5bddaaba`, `b3700861`, `274c55d1`, all as the plan says. The progress-note citations (`F-322-progress.md:395-411`, `:436`) carry the quoted numbers.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git status --short` | worktree | Executed now, start and end | `7aa50b13...`, no unstaged tracked change |
| `git diff 073b6040 7aa50b13` | worktree | Executed now | decode area: plan, `auto_window.rs` rustdoc, render worker header only |
| `cargo test -p ocelli-pixel --lib` | copy, sources touched | Executed now | exit 0, 59 passed, 1 ignored |
| `cargo test -p ocelli-pixel --test auto_window_histogram --test percentile_window_samples` | copy | Executed now | exit 0, 5 passed 1 ignored, and 13 passed |
| `cargo test -p ocelli-cache --lib` | copy | Executed now | exit 0, 44 passed, 1 ignored |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker --lib --test decode_equiv --test remote_independent` | copy | Executed now | exit 0, 38 passed 1 ignored, 1 passed, 58 passed |
| `npx vitest run` bulk, stack-decode.worker, stack-render.worker, stack-workers | copy, shared `node_modules` | Executed now | exit 0, 4 files, 187 passed |
| AC15 probe, temporary `p8probe.test.ts` | copy, file removed | Executed now | the call logs above |
| M-A, odd-length and form refusals moved after `alloc`, inside the `try` | copy, restored and diffed | Executed now | exit 0, bulk 58 of 58 green |
| M-B, the same refusals moved after the copy into linear memory | copy, restored and diffed | Executed now | exit 0, bulk, render worker and workers 156 of 156 green |
| `auto_window` strided probe, `HISTOGRAM_WINDOWS` delta | copy, temporary unit test removed | Executed now | delta 1, histogram route taken |
| `format!("{}\\{}\\{}")` over 12, 12 and 15 byte strings under a logging allocator, `rustc +1.97.1 -O` | standalone file in scratch, removed | Executed now | `alloc 12`, `realloc 12 -> 24`, `realloc 24 -> 48`, cap 48 |
| `git log -1 --format=%b <c> \| grep -c .` over 19 cited commits | worktree | Executed now | as listed above |
| Pass 6 mutations M1 to M7, T1 to T4, pass 7 M1 and T1, exhaustive sweeps | pass 6 and 7 receipts | Prior receipt, those sources unchanged | not re-run |

## Defects

### D1, the `auto_window` rustdoc still says a frame with an inexact stored value takes the pool's path

**Where**: `crates/ocelli-pixel/src/auto_window.rs:1006-1011`
**What**: "The samples of a frame whose stored values are exact integers in -65,536 through 65,535 are counted in a bounded histogram, with the pool's own stride above its sample cap ... Any other frame takes the pool's own path." `auto_window_histogram` tests only the sampled values (`:869` stride, its own doc at `:836-837`), so a frame over 2^20 samples whose unsampled values are fractional is not "any other frame" in the routing: it takes the histogram route.
**Why it is wrong**: a false statement of the routing rule in the public doc comment of a pixel-arithmetic function. `docs/lld/pixel-pipeline.md:289-295` ("when every sampled stored value is an exact integer") states it correctly. Pass 7 D4 was this sentence. The fix added the stride but kept the frame-level condition and the "Any other frame" sentence.
**Evidence**: the strided probe above. 2,097,152 samples, odd indices 0.5, `HISTOGRAM_WINDOWS` delta 1, window `Ok`.
**Scope and regression**: doc only, the window equals the pool's. Smallest fix: "The sampled values of a frame whose sampled stored values are exact integers ..." and "Any frame with an inexact sampled value takes the pool's own path".

### D2, the `identity_wire` rustdoc's `format!` growth sequence is not what `format!` does

**Where**: `crates/ocelli-wasm/src/remote.rs:2972-2977`
**What**: "`format!` into a fresh `String` grows from empty by doubling, so a triple of two 12-byte UIDs and one 15-byte UID reserves 8, 16, 32 and 64 bytes and copies the bytes already written four times before the last push fits." On the pinned toolchain the same triple allocates 12 bytes, reallocates to 24 and then to 48, and ends at capacity 48. Three reservations, two regrowths, no 8 and no 64. `Vec`'s amortised growth takes the larger of double and the required length, so the first 12-byte write reserves 12, not 8.
**Why it is wrong**: a false, measurable claim added by this diff (`e2f52ab2`), and the reason the change exists. CLAUDE.md asks for no unmeasured numbers.
**Evidence**: the logging-allocator probe in the Evidence table, `rustc +1.97.1`, output `alloc 12`, `realloc 12 -> 24`, `realloc 24 -> 48`, `len 41 cap 48`.
**Scope and regression**: doc only. The exact reservation is still one allocation where `format!` makes three. Smallest fix: drop the sequence and say `format!` regrows the buffer as it writes, or state the measured 12, 24 and 48.

### D3, Area F says the identity string is "the same three pushes in the same order"

**Where**: `.claude/plans/F-325-design.md:940-941`
**What**: `identity_wire` (`remote.rs:2979-2989`) makes five pushes, the three UIDs and two backslashes. The previous body was one `format!` with no pushes, so "the same ... pushes" has no referent. Area G (`:964-965`) and the rustdoc (`remote.rs:2976-2977`) both say five.
**Why it is wrong**: a false factual sentence in the plan's bit-identity record, contradicting Area G two paragraphs later.
**Evidence**: `sed -n 2979,2989p crates/ocelli-wasm/src/remote.rs`, `git show e2f52ab2`.
**Scope and regression**: plan only. Smallest fix: "The identity string writes the same bytes in the same order as the `format!` it replaces, and its test pins the exact bytes".

### D4, no test pins AC15's "before any allocation", and the test named "before the copy" passes with the refusal after the copy

**Where**: `packages/core/src/bulk.test.ts:1761-1779` (`refuses a u16 handoff whose length is not whole words before the copy`) and `:1800-1823` (`refuses a handoff whose sampleFormat is neither f32 nor u16`), cited by AC15 (`.claude/plans/F-325-design.md:583`).
**What**: AC15 says the odd length and the foreign form are refused "before any allocation". The code does that (`bulk.ts:628-640`, probe above). But the two tests assert only the code, that `commit_cached_frame_u16` was not called, and `allocationTicket() === 0`. The last holds either way, because the `catch` releases a taken slot and `sessionBulkSink`'s release zeroes its ticket. The comment "No slot was taken, so nothing is left to release" reads that assertion as proof that no slot was taken.
**Why it is wrong**: `/microscope` section 2: a test that passes both ways is a defect, because it is counted as coverage. The ordering is the property this refusal exists for (`acceptTransferredFrame`'s doc: no linear memory growth and no copy for a refused handoff).
**Evidence**: M-A (both refusals moved after `alloc`) left bulk 58 of 58 green. M-B (moved after the copy into linear memory) left bulk, render worker and workers 156 of 156 green.
**Scope and regression**: test only, behaviour correct today. A refactor that moves `sampleFormatOf` or the parity check below `alloc` would ship green and copy every refused handoff into linear memory. Smallest fix: count `alloc` calls in `u16Mock` and assert zero in both tests.

## Smells

None.

## Nitpicks

### N1, stale plan line citations

`:859` cites `remember_u16_frame` at `session.rs:1767` (it is at `:1773`). `:446` cites the `ExportUnavailable` refusal at `bulk.ts:483-485` (that is `commitAllocatedU16`'s header, and the throws are at `:501` and `:675-681`). Each lands near the named item.

### N2, the decode worker fallback test's parity comment

`stack-decode.worker.test.ts:819-822` says "26 bytes is even, so the parity rule passes". The decode worker's parity check is on the f32 length (`sampleLen % 2 === 0`), not the u16 one. The 26-byte parity only matters to `bulk.ts`'s rule, which this test never reaches. The test still discriminates (pass 7 T1).

### N3, the body scratch keeps the largest body read, carried from pass 6 N2 and pass 7 N3

`stack-decode.worker.ts:590`. A memory trade stated in its comment, not a pixel one.

## Verified clean

- The pass 7 fixes listed above, against the code, the tests and `git log`.
- The decode worker's u16 selection (`:446-450`), `meta.bytes` as the sent wire's length, the facts check against the f32 length, the header comments, and `readBody`'s scratch reachable only through `runFetch` under `fetchChain`. `onStage` wraps its own `ArrayBuffer`, not the scratch.
- `remote.rs`: `u16_len` zeroed at `:1463` before every refusal and set at `:1690`, the reservation taken once at the first all-exact decode at `samples.len() / 2` and never resized, `write_u16_wire` refusing a remainder or a wire of another length so a later frame of another size sends f32, the accessors and exported getters answering 0 with nothing staged.
- `compact_word` (`image.rs:519`): the 2^23 round trip admits exactly `0..=65535` with negative zero, fractions, negatives, NaN and infinity refused, derived again by hand. Its callers are `new_compact`, `samples_all_exact` and `write_u16_wire`. `new_u16` charges `sample_count * size_of::<Stored>()`, as `new_compact` does.
- `positive_percentile_window_samples` against `positive_percentile_window`: same `rule.step`, same filter expressed on bits (sign clear, non-zero, exponent not all ones), same `Scratch` refusal, same `floor_index`, and `u32` order equals `f32` order on the kept positive finite values. `docs/lld/pixel-pipeline.md:397-408` states this correctly, including the `Decode` refusal of a wrong length at `remote.rs:1638-1640`.
- `Word16::stored_sample` against PS3.3 C.7.6.3: mask by Bits Stored, sign extension from `BitsStored - 1`, no `as` cast. No `as` cast, `#[allow]` or `unsafe` among the added lines of the area.
- `LutDescriptor`'s new identity: hand-written `PartialEq` compares every field but the identity, and both constructors and `Clone` take a fresh value.
- `bulk.ts`: `writeFrame`'s stand-in and ticketed refusals of `sampleFormat`, `commitAllocatedU16`'s stack-key refusal, `sampleFormatOf`, and `FRAME_COMMIT_META_KEYS` without `sampleFormat`.
- `use.html:797` against `auto_window`.
- Plan Areas D to F, apart from D3 and N1: the Area D record and base paragraph, the Area E reservation, zeroing, compact entry and commit record sentences, and the Area F fast-path descriptions, files and citations.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), the ignored exhaustive and timing tests, all with prior receipts and unchanged sources.
- Session-side citations in Area E (`session.rs:3092`, `:3177`) and the AC8 and AC9 session tests are left to the session reviewer.
- No browser, GPU or real wasm boundary evidence is claimed. Worker and sink tests use fakes.
- Bounded to the decode area. D1 to D3 need prose edits and D4 needs two test assertions, then a fresh pass over them.
