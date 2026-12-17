# F-325 review, pass 6, decode area

**Reviewed**: the staged tree `3e34a276e972eebf1cd878db8c28cfc2d3691371` (`git write-tree` in `/data/projects/ocelli-wt/f325`, before and after the pass), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, `examples/folder-viewer/src/use.html`, plan areas D, E and F. The change since pass 5 was read as `git diff 03091e53 3e34a276`. No unstaged tracked path.

**Author / reviewer**: the author is the F-325 implementer. This pass is an independent reviewer subagent with no part in the implementation or its remediations. No further subagents were spawned. Probes and mutations ran only in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p6-decode`, deleted at the end. The worktree was not modified.

**Result**: 1 defect, 0 smells, 2 nitpicks.

## Acceptance challenged

- **Regression since pass 5.** `git diff 03091e53 3e34a276` touches in this area only one plan paragraph (D-41 wording, line 1386 onwards, not areas D to F). No source, test or LLD file of the decode area changed. Nothing regressed.
- **u16 wire eligibility, `compact_word`.** Derived independently: `value + 2^23` lands in the binade `[2^23, 2^24)` with unit spacing, so a bits difference `shifted.to_bits() - bias_bits` in `0..=65535` forces `shifted = 2^23 + k` exactly, and the round-trip test then forces `value` to have the bits of `k`. Negative zero fails the round trip (`(2^23 - 2^23)` is `+0.0`), a fraction fails it, a negative integer passes it but wraps the subtraction above `u16::MAX`, NaN and infinity give a bits difference far above the range. Mutation M1 (round-trip test replaced by `false`) turns three decode-route tests red, including `decode_reports_no_u16_wire_for_a_negative_zero_sample`.
- **Partial frames.** `write_u16_wire` refuses a remainder, a wire of the wrong length or one inexact sample, so a reserved buffer partly overwritten by an inexact later frame reports length 0. `u16_len` is zeroed at `remote.rs:1463` before every refusal. M2 (that line deleted) turns `a_refused_decode_leaves_no_wire_length_answering` red. The sample buffer is sized once at stage to `kind.sample_bytes(pixels)`, the same expression `decode_staged` returns, so the wire is always exactly half the f32 length.
- **Message contract, decode worker to render worker.** The decode worker posts `sampleFormat` at the message top level and `meta.bytes` as the copied wire's own length. The render worker requires the key through `exactKeys`, checks `meta.bytes` against the facts record's f32 length halved, and re-attaches the form into the handoff meta by spread. Colour u16 is accepted at `pixels * 12 / 2` by both the worker and `cache_frame_with_format`'s `wire_shape`. T1 (`expectedWireBytes` always f32) turns 4 render worker tests red, T2 (prefetch always `cache_frame`) 1 red, T3 (spread dropped) 2 red, T4 (absent form defaulted to f32) 1 red.
- **Histogram auto window against the pool.** Read `add_frame` and `add_counted` against `auto_window_histogram`: same refusal order (`InvalidPadding`, `EmptyFrame`), same stride, the stored-zero test before the padding test, padding bounds ordered once with the same `>=` and `<=`, non-finite modality refused on both counted and left-out values, left-out maximum folded with the same `>=` in first-occurrence order (dedup cannot change a max fold that only moves on a strictly greater value), ranks `div_ceil(100)` and `(99n).div_ceil(100)` read from cumulative counts over a `total_cmp` sort. An independently hand-derived probe passed: stored 1 to 200 through slope -2 and intercept 10 gives low -388 and high 4 with 200 counted, the same with a stored zero and padding 200 to 150 gives low -286 and high 6 with 149 counted, and an all-left-out frame gives low 10 with 0 counted. M3 (`>= rank_low` to `>`), M5 (sign arms swapped in `histogram_index`), M6 (stride 1) and M7 (left-out fold `>`) each turn at least one histogram test red.
- **Modality rescale.** The hoisted branch calls `ocelli_pixel::modality`, the same function `ModalityTransform::apply` calls for a rescale, so the bytes are identical by construction, and the length rule matches the old body over a grid of lengths. The percentile route now reads those stage 1 bytes instead of reapplying the transform, which is the same value per sample. The bit filter keeps exactly `v > 0.0 && v.is_finite()`, subnormals included. M4 (`bits != 0` removed) turns 7 percentile tests red. `the_trial_pt_slice_agrees` was recomputed by hand: 16 zeros, 16,368 kept, values 407 to 790 occur 17 times, index 16,286 lands on 994.
- **16-bit unpack.** `Word16` mask and sign extension read against PS3.3 C.7.6.3, `StoredBits::new` refuses Bits Stored 0, and the exhaustive equivalence test covers every container, Bits Stored, representation and byte order.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git status --short` | worktree | Executed now | `3e34a276...`, every path staged, no unstaged change |
| `git diff 03091e53 3e34a276 --stat` | worktree | Executed now | 8 paths, none a decode area source |
| `cargo test -p ocelli-pixel --lib` | copy, sources touched | Executed now | exit 0, 59 passed, 1 ignored |
| `cargo test -p ocelli-pixel --test auto_window_histogram --test percentile_window_samples` | copy | Executed now | exit 0, 5 and 13 passed |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker --lib` | copy | Executed now | exit 0, 38 passed, 1 ignored |
| same, `--test decode_equiv --test remote_independent` | copy | Executed now | exit 0, 1 and 58 passed |
| `cargo test -p ocelli-cache --lib` | copy | Executed now | exit 0, 44 passed |
| Hand-derived `auto_window` probe, three cases | copy, temporary test file removed | Executed now | exit 0 |
| Rust mutations M1 to M7 | copy, each restored from the worktree | Executed now | each exit 1 with the reds listed above (M1 to M7, M4 7 red) |
| `vitest run` bulk, stack-decode.worker, stack-render.worker, stack-workers | copy, shared `node_modules` | Executed now | exit 0, 4 files, 187 passed |
| TS mutations T1 to T4 on `stack-render.worker.ts` | copy, each restored | Executed now | each exit 1 with the reds listed above |
| Exhaustive `histogram_index` and `compact_word` bit sweeps | pass 3 and 4 receipts | Prior receipt, source unchanged since | 0 mismatches |

## Defects

### D1, the plan says the decode worker sends `meta.sampleFormat`, and it sends a top-level `sampleFormat`

**Where**: `.claude/plans/F-325-design.md:850` ("The decode worker sends it with `meta.sampleFormat = "u16"` and half the f32 length") and the consumer map row at `.claude/plans/F-325-design.md:491` ("`meta.sampleFormat` and half the bytes").
**What**: `packages/core/src/stack-decode.worker.ts:472-473` posts `meta: { series, instance, frame, bytes }` and `sampleFormat` as a sibling of `meta` on the frame message. `meta` carries no `sampleFormat`. The render worker requires the top-level key (`stack-render.worker.ts:739`, `exactKeys` with `"sampleFormat"` in the required list) and only then writes it into the handoff meta itself (`:802`). The plan's own lines 422 and 447, the worker header comments (`stack-decode.worker.ts:69-77`, `stack-render.worker.ts:37-43`), `docs/lld/public-api.md:699-701` and `docs/lld/typescript-packaging.md:219` all name the field on the frame message, so lines 491 and 850 contradict the code and the rest of the plan.
**Why it is wrong**: a false factual claim in prose is a defect under `/microscope` severity. It describes the decode-to-render message contract this pass was asked to examine.
**Evidence**: `git diff --cached 5b0ca350 -- packages/core/src/stack-decode.worker.ts` shows the `meta` literal without the key and `sampleFormat,` beside it. The decode worker test `posts half the f32 wire, named u16` reads `frame.sampleFormat`, not `frame.meta.sampleFormat`. `grep -n "meta.sampleFormat"` over every earlier F-325 review finds no prior report of these two lines.
**Scope and regression**: plan only, present on the reviewed tree. No code consumer is affected. A custom `decodeWorker` written from these lines would put the form only in `meta` and be refused with `attribute` by the render worker's key check, not drawn wrong. Smallest fix: say "with `sampleFormat: "u16"` on the frame message" at both lines.

## Smells

None.

## Nitpicks

### N1, a few plan line references in areas E and F are still off

Pass 5 N2's class, carried. `:847-848` cites `sample_u16_ptr` `:3236` and `sample_bytes_u16` `:3244`, which are the doc comments, the functions are at `:3239` and `:3247`. `:859` cites the zeroing at `remote.rs:1459-1461`, which is at `:1463`. `:936` cites the exhaustive index test at `auto_window.rs:1354`, which starts at `:1362`. Each lands next to the named item.

### N2, the body scratch keeps the largest body read for the worker's lifetime

`packages/core/src/stack-decode.worker.ts:590`. `readScratch` only grows, so one 64 MiB body keeps 64 MiB resident in that decode worker after its stack is gone, where the previous per-body buffer was collectable. The doc comment at `:219-226` states the bound, and it is a memory trade, not a pixel one, so it is recorded here only.

## Verified clean

- `compact_word`'s admission rule, derived independently and pinned by mutation, and its single use in `samples_all_exact` and `write_u16_wire` with no `as` cast.
- The u16 buffer is reserved once, at a fixed address, never resized, and its length is zeroed before every refusal. An inexact frame after the reservation reports 0.
- The decode worker sends u16 only when `u16Len === sampleLen / 2`, the facts record keeps the f32 length, and the render worker refuses a missing or foreign form and a length that is not the facts length halved, mono or colour.
- `bulk.ts`: `acceptTransferredFrame` checks the form, the length and word parity before `alloc`, `commitOwned` never sends a u16 wire to an f32 commit, and `commitAllocatedU16` refuses a target without stack keys.
- `auto_window_histogram` against the pool, by reading and by an independent hand-derived probe with a negative slope and padding. Its buffers are bounded as its doc comment states (512 KiB counts, 128 KiB bitmap, 1 MiB left-out values, 1 MiB sort pairs).
- `positive_percentile_window_samples` keeps the same values, the same stride and the same rank as the stored route. `LutDescriptor`'s manual `PartialEq` covers every field except the new identity.
- `Word16` against the generic unpack.
- `docs/lld/pixel-pipeline.md:289-295` and `:397-408` and `use.html:797` match the code.
- No `unsafe`, no `wasm-bindgen` outside `ocelli-wasm`, no view over wasm memory outside `bulk.ts` in the area.

## Limitations and handoff

- The first Rust run in the copy reported `histogram_stored_round_trips_every_index` red with `+65536` at index 0. The source was correct. `rsync -a` keeps the worktree's mtimes, so cargo judged the shared `target/p3-decode` artefacts fresh and ran a binary an earlier pass had built from a mutated copy. After `touch` on every `.rs` file the test was green, and every result above is from the rebuilt binaries. Later passes that share that target directory should touch the sources after copying.
- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), and the ignored exhaustive and timing tests, whose sources have not changed since their receipts.
- No browser, GPU or real wasm boundary evidence is claimed. Worker and sink tests use fakes.
- This is a bounded review of the decode area. It does not cover the raster or session areas. D1 needs a plan edit and a fresh pass over that edit.
