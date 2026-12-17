# F-325 review, pass 7, decode area

**Reviewed**: the staged tree `073b6040d4f9abc48fb7c0f638fefaf60703728b` (`git write-tree` in `/data/projects/ocelli-wt/f325`, before and after the pass), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, `examples/folder-viewer/src/use.html`, plan areas D, E and F and the consumer map. Every path is staged, no unstaged tracked change.

**Author / reviewer**: the author is the F-325 implementer. This pass is an independent reviewer subagent with no part in the implementation or its remediations. No further subagents were spawned. Probes and mutations ran only in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p7-decode` (sources touched after rsync, `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-decode`, `-j 2`), deleted at the end. The worktree was not modified.

**Result**: 4 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 6's fixes.** The consumer-map row (`.claude/plans/F-325-design.md:491`) now says "`sampleFormat` on the frame message and half the bytes", and Area E (`:849-850`) says "`sampleFormat: "u16"` on the frame message". Both match `stack-decode.worker.ts:472-473`. Citations: `remote.rs:3239` and `:3247` (Scope, `:415`) land on `sample_u16_ptr` and `sample_bytes_u16`. `:1463` lands on `staged.u16_len = 0`. `auto_window.rs:1362` lands on the exhaustive index test. `:406` lands one line above `voi_wire_max` (`:408`) and `:1802-1806` lands on the comment above the `mask_wire_max` reservation, close enough to identify. Area E's `sample_u16_ptr` `:3236` (`:847`) was not updated, see N1.
- **Decode-to-render contract, executed.** The decode worker sends u16 only when `u16Len !== 0`, the f32 length is even and `u16Len === sampleLen / 2`, and otherwise sends f32. Mutation T1 (a disagreement throws `attribute`, which is what the plan's Area E says) turns `falls back to the f32 wire when the reported u16 length is not half the f32 one` red, so the code and its test contradict the plan (D1).
- **u16 length zeroing and later refusals.** `u16_len` is zeroed at `remote.rs:1463` before every refusal and set at `:1690` after the wire is written. Every `?` after that point was read: `window.function?` at the record step was already checked at `:1615`, `mask_wire_max` returns `None` only on `usize` overflow for a pixel count whose sample buffer already exists, `voi_luts.get(at)` and `write_voi_wire` read a buffer reserved to `voi_wire_max`, the maximum over every item. The plan's "unreachable" claim holds by reading. A `ReconstructionBusy` retry keeps the samples but zeroes the u16 length, so the retry can only send f32, which is safe.
- **Bulk sink refusal order, executed.** A probe in the copy gave a hand-written sink with `alloc`, `commitAllocated` and `releaseAllocated` but no `commitAllocatedU16` a valid u16 handoff: it refused `ExportUnavailable` after one `alloc`, with the eight wire bytes written into linear memory at the allocation, and one `releaseAllocated`. So the export refusal is after the view (D3). The parity and form refusals are before `alloc`, as stated.
- **Histogram auto window, executed.** A probe of `auto_window` on a 2^21-sample frame (even indices exact, odd indices 0.5) returned `counted = 1048576`, half the frame, which contradicts `auto_window`'s new doc comment (D4). Mutation M1 (histogram `rank_high` only, `auto_window.rs:975`, `div_ceil` to floor division) turns `negative_zero_is_left_out_by_the_histogram_route` and `histogram_route_matches_the_pool_on_the_fast_subset` red.
- **Commit-message record, executed.** `git log -1 --format=%b` line counts over every commit Areas D to F cite: `8fed6832` has 3 body lines and `faf71299` and `15624668` 4, every other cited commit 0. Area F's list includes `8fed6832` among the empty bodies (D2). Area D's statements about `faf71299`, `15624668` and the four empty commits are correct.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git status --short` | worktree | Executed now, start and end | `073b6040...`, every path staged |
| `cargo test -p ocelli-pixel --lib` | copy, sources touched | Executed now | exit 0, 59 passed, 1 ignored |
| `cargo test -p ocelli-pixel --test auto_window_histogram --test percentile_window_samples` | copy | Executed now | exit 0, 5 passed 1 ignored, and 13 passed |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker --lib` | copy | Executed now | exit 0, 38 passed, 1 ignored |
| same, `--test decode_equiv --test remote_independent` | copy | Executed now | exit 0, 1 and 58 passed |
| `cargo test -p ocelli-cache --lib` | copy | Executed now | exit 0, 44 passed, 1 ignored |
| `npx vitest run` bulk, stack-decode.worker, stack-render.worker, stack-workers (from the copy's root) | copy, shared `node_modules` | Executed now | exit 0, 4 files, 187 passed |
| T1, decode worker throws `attribute` when `u16Len !== 0 && !useU16` | copy, restored and diffed | Executed now | exit 1, 1 red: `falls back to the f32 wire when the reported u16 length is not half the f32 one` |
| Bulk probe, hand-written sink without `commitAllocatedU16` | copy, temporary test removed | Executed now | exit 0 asserting `{code: "ExportUnavailable", allocs: 1, released: 1, written: [1,0,2,0,3,0,4,0]}` |
| `auto_window` strided probe, 2^21 samples | copy, temporary test removed | Executed now | exit 0, `len 2097152 counted 1048576` |
| M1, histogram `rank_high` floor division at `auto_window.rs:975` only | copy, restored and diffed | Executed now | exit 1, 2 red |
| `git log -1 --format=%b <c> \| grep -c .` for 17 cited commits | worktree | Executed now | `8fed6832` 3, `faf71299` 4, `15624668` 4, the rest 0 |
| Pass 6 mutations M1 to M7, T1 to T4, exhaustive sweeps | pass 3 to 6 receipts | Prior receipt, those sources unchanged | not re-run |

## Defects

### D1, the plan says a u16 and f32 length disagreement refuses, and the decode worker sends f32 instead

**Where**: `.claude/plans/F-325-design.md:875-877` ("The two lengths are cross-checked in the decode worker (`u16Len === sampleLen / 2`), so a disagreement refuses rather than misreads.")
**What**: `packages/core/src/stack-decode.worker.ts:446-450` computes `useU16` from that comparison and, when it fails, copies the f32 samples and names them `"f32"`. Nothing refuses. The worker's own comment at `:439-444` says "so the f32 samples are sent instead", and the test `falls back to the f32 wire when the reported u16 length is not half the f32 one` (`stack-decode.worker.test.ts:818`) pins the fallback.
**Why it is wrong**: a false claim in prose is a defect under `/microscope` severity, and this one describes the decode-to-render contract.
**Evidence**: T1 implements the plan's sentence (a disagreement throws `attribute`) and the fallback test goes red. Restored, it is green.
**Scope and regression**: plan only, present on the reviewed tree. No code consumer. A later implementer "restoring" the planned refusal would turn a safe f32 send into a refused frame. Smallest fix: "so a disagreement sends the f32 wire rather than misreads".

### D2, Area F lists `8fed6832` as an empty-bodied commit, and its body records a measurement

**Where**: `.claude/plans/F-325-design.md:947-950` ("Every one of ... `8fed6832` and `e2f52ab2` prints a subject and an empty body ... so no mutation proof and no measurement is recorded in any of those commit messages").
**What**: `git log -1 --format=%B 8fed6832` prints a three-line body ending "Browser per-slice p50 6.5 to 6.2 ms." The plan's own `:954-955` then quotes that measurement, so the paragraph contradicts itself.
**Why it is wrong**: a false factual claim in the plan's evidence record.
**Evidence**: `git log -1 --format=%b 8fed6832 | grep -c .` prints 3. The other eight commits in the list print 0.
**Scope and regression**: plan only. Smallest fix: drop `8fed6832` from the list.

### D3, AC15 says a sink without the u16 export is refused before any view, and it is refused after the copy

**Where**: `.claude/plans/F-325-design.md:583`, AC15 ("refuses a sink without the u16 export, a zero allocation and an odd length before any view").
**What**: `acceptTransferredFrame` (`packages/core/src/bulk.ts:645-660`) calls `session.alloc`, builds the view and copies the wire, then `commitOwned` (`:674-681`) throws `ExportUnavailable` when `commitAllocatedU16` is absent, and the catch releases the slot. The same order holds for `sessionBulkSink` over a module without `commit_cached_frame_u16`: `alloc`, the copy, then `commitAllocatedU16` throws at `:501`. Only the odd-length and the form refusals are before `alloc`.
**Why it is wrong**: a false claim in an acceptance row. The refusal itself is safe (no commit, slot released), the stated ordering is not what runs.
**Evidence**: the probe above recorded one `alloc`, the eight wire bytes present at the allocation address, one `releaseAllocated`, code `ExportUnavailable`.
**Scope and regression**: plan only. Smallest fix: "refuses a zero allocation and an odd length before any view, and a sink without the u16 export before any commit, releasing the slot".

### D4, `auto_window`'s new doc comment says every sample is counted, and a frame over the cap is strided

**Where**: `crates/ocelli-pixel/src/auto_window.rs:1006-1010` ("Every sample of a frame whose stored values are exact integers in -65,536 through 65,535 is counted in a bounded histogram").
**What**: `auto_window_histogram` steps by `stored.len().div_ceil(sample_budget(1))` (`:869`) and admits the frame when every sampled value is exact, as its own doc comment (`:836-837`, "a sampled stored value") and `docs/lld/pixel-pipeline.md:289-295` ("every sampled stored value", "strided exactly as the pool strides it") correctly say. For a frame above 2^20 samples only every stride-th sample is counted, and an unsampled fractional value does not send the frame to the pool.
**Why it is wrong**: a false claim in the public doc comment of a pixel-arithmetic function, contradicting the two other statements of the same rule.
**Evidence**: the strided probe returned `counted = 1048576` for a 2,097,152-sample frame whose odd samples are 0.5.
**Scope and regression**: doc only, the arithmetic agrees with the pool. Smallest fix: "Every sampled value of a frame whose sampled stored values are exact integers ...".

## Smells

None.

## Nitpicks

### N1, stale plan line citations, carried from pass 6 N1

`:847` still cites `sample_u16_ptr` `:3236` (the function is at `remote.rs:3239`, Scope `:415` already says so). `:491` cites `decode_staged` at `remote.rs:1439` (it is at `:1441`). `:579` and `:939` cite the identity wire test at `remote.rs:3355` (it is at `:3358`). Each lands beside the named item.

### N2, the render worker header still names only `commit_cached_frame`

`packages/core/src/stack-render.worker.ts:56-57` says the frame "commits at that stack position through `commit_cached_frame`". A u16 frame commits through `commit_cached_frame_u16`. The F-325 paragraph at `:39-43` of the same header says so, so no reader is misled.

### N3, the body scratch keeps the largest body read, carried from pass 6 N2

`stack-decode.worker.ts:590`. Stated in its doc comment, a memory trade, not a pixel one.

## Verified clean

- Pass 6's fixed consumer-map row and Area E sentence, against the worker code and test.
- The decode worker's u16 selection, its `meta.bytes` as the sent wire's length, the facts check against the f32 length, the header comments at `stack-decode.worker.ts:69-77` and `stack-render.worker.ts:37-43`, and `expectedWireBytes` and `sampleFormatOf` in the render worker.
- `remote.rs`: the u16 reservation is per staged instance (`Staged` built with an empty `u16_wire` at `:1070`), as the mask and VOI LUT wires are, never resized, and its address taken at full length. The zeroing, the post-write refusals and the `ReconstructionBusy` interaction, as above. The accessors and the exported getters return 0 with nothing staged. `samples_all_exact` and `write_u16_wire` refuse remainders and a wrong wire length.
- `compact_word` is the one admission rule: its only callers are `new_compact` (`image.rs:600`) and the two decode helpers.
- `readScratch`: grown only after the 64 MiB cap check, and `readBody` is called only from `runFetch`, which `fetchChain` serialises through the whole enqueue, so no two bodies share it.
- `bulk.ts`: form and parity refusals before `alloc`, `writeFrame`'s stand-in and ticketed-sink refusals of `sampleFormat`, `commitAllocatedU16`'s stack-key refusal.
- `docs/lld/pixel-pipeline.md:289-295` and `:397-408` against `auto_window_histogram` and `positive_percentile_window_samples` (`rule.step(slots.len())`, the bit filter, the `Scratch` refusal, the decode route's `Decode` refusal of a wrong length at `remote.rs:1638-1640`). `use.html:797` against `auto_window`.
- Plan Areas D to F: the `faf71299`, `15624668` and empty-commit records in Area D, the Area E reservation, zeroing, compact-entry and charge sentences, the Area F fast-path descriptions and citations other than D2 and N1.
- No `unsafe`, no `wasm-bindgen` outside `ocelli-wasm`, no view over wasm memory outside `bulk.ts` in the area.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), the ignored exhaustive and timing tests, all with prior receipts and unchanged sources.
- Not verified: Area F's "borrows the little-endian OW words" wording against `dicom-core`'s `PrimitiveValue::to_bytes`, which is outside this repository.
- No browser, GPU or real wasm boundary evidence is claimed. Worker and sink tests use fakes.
- Bounded to the decode area. D1 to D4 need prose edits (three in the plan, one doc comment) and a fresh pass over them.
