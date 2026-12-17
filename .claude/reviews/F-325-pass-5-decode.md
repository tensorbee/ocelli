# F-325 review, pass 5, decode area

**Reviewed**: the staged tree `03091e53a5cba67945ac88660ffe756f18697612` (`git write-tree` in `/data/projects/ocelli-wt/f325`), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, `examples/folder-viewer/src/use.html`, plan areas D, E and F. The pass 4 remediation was read as `git diff 0660685b 03091e53`. No unstaged tracked path.

**Author / reviewer**: the author is the implementer of the staged remediation. This pass is an independent reviewer subagent with no part in the implementation. No further subagents were spawned. Probes and mutations ran only in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p5-decode`, deleted at the end. The worktree was not modified.

**Result**: 0 defects, 0 smells, 2 nitpicks.

## Acceptance challenged

- **Pass 4 D1**, the ticketed sink's code for an undeclared `sampleFormat`. The guard at `bulk.ts:350-358` now runs only when `session.commitAllocated === undefined`, so the ticketed branch reaches `refuseUnknownOptions` and answers `UnknownOption` with `option` `"sampleFormat"`. M1 (the `commitAllocated === undefined` conjunct removed, which restores the pass 4 ordering) turns only `refuses a sampleFormat key on a ticketed sink as an unknown option` red, 72 green. The test also asserts `allocs` is 0. Closed.
- **Pass 4 N3**, every non-f32 value on the stand-in sink. M4 (`!== "f32"` to `=== "u16"`) turns `refuses a meta naming any form but f32 on a stand-in sink before allocation` red through its `"f16"` row. Closed.
- **Pass 4 N4**, one code for one bad form. The stand-in refusal is now `InvalidValue`, the code `sampleFormatOf` gives in `acceptTransferredFrame` (`bulk.ts:700`). M5 (code back to `InvalidOptions`) turns the stand-in test red. Closed.
- **Guard placement**. M3 (the stand-in guard moved after `alloc` and the ticket) turns the stand-in test red on its `allocs` 0 assertion. M2 (guard condition `false`) turns the same test red. So refusal before allocation is pinned.
- **Is `InvalidValue` a documented code here.** `docs/lld/errors.md:502` gives `InvalidValue` to "a frame or stack field outside its integer width in `bulk.ts`". A `sampleFormat` that names no wire form is a bad frame field value, the nearest documented row, and it matches the code `acceptTransferredFrame` already used for the same value. No document names a different code for it. `public-api.md:152` and `:170-177` describe key checking only for a ticketed sink, and the stand-in refusal is a value check, not a key check, so no sentence there is falsified. The docs do not need a line for the refusal to be correct, see N1 for the table's completeness.
- **Decode worker wire choice**, re-mutated. Dropping the half-length cross-check (`useU16 = u16Len !== 0`) turns `falls back to the f32 wire when the reported u16 length is not half the f32 one` red. Sending `bytes: sampleLen` instead of the wire length turns `posts half the f32 wire, named u16, with the facts length unchanged` red.
- **Body scratch aliasing**. `readBody` now returns a view of the shared `readScratch`. Every `readBody` call is inside `runFetch`, and `onFetch` chains `runFetch` on `fetchChain`, so the next job's read starts only after the previous job's `stageHeld` copied the body into wasm. `onStage` takes its body from the message, not the scratch. No path transfers the scratch's buffer. No overlap found.
- **Histogram route ordering under a negative slope or a non-monotone Modality LUT**. `auto_window_histogram` sorts the per-distinct-value modality values under `total_order`, not the stored indices (`auto_window.rs:958`), so the rank walk reads modality order as the pool does.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git diff --stat` | worktree | Executed now | `03091e53...`, no unstaged change |
| `git diff 0660685b 03091e53` | worktree | Executed now | the pass 4 remediation, 12 paths |
| `vitest run bulk.test.ts` | copy, shared `node_modules` | Executed now | exit 0, 58 passed |
| M1 to M5 on `bulk.ts`, each run over bulk, options and errors-class tests | copy | Executed now | each exit 1, exactly 1 red, 72 green, as listed above |
| Two mutations of `stack-decode.worker.ts` | copy | Executed now | each exit 1, 1 red, 30 green |
| `vitest run` (default config) | copy, restored | Executed now | exit 0, 96 files, 2622 passed |
| `python3 scripts/prose_check.py` | copy, `.venv` | Executed now | exit 0 |
| `cargo test -p ocelli-pixel`, ocelli-wasm decode tests | pass 4 receipt | Prior receipt. The only Rust change in the area since is a rewrapped comment in `remote.rs:1751-1757` | exit 0 |
| Exhaustive `compact_word` and percentile filter probes | pass 3 receipt | Prior receipt, source unchanged | 0 mismatches |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, the `errors.md` raise-site table does not list F-325's new raise sites

`docs/lld/errors.md:501-503`. F-325 adds `LengthMismatch` for an odd u16 handoff length (`bulk.ts:636`), `InvalidValue` for a bad `sampleFormat` (`:357`, `:700`) and for a u16 wire without a cached stack position (`:496`), and `ExportUnavailable` for a sink or module without the u16 commit (`:501`, `:677`). The rows name none of these. The table was already incomplete before F-325 (`ExportUnavailable` from the cached-frame export and both workers, `InvalidValue` for a content id without stack keys), and it is a list of where codes come from rather than a contract a caller switches on, so no caller is misled. One clause per row would keep it current.

### N2, a few plan line references are still off by two or three

Pass 4 N1's class. `.claude/plans/F-325-design.md:416` cites `remote.rs:3236` and `:3244`, the doc comments, while `sample_u16_ptr` and `sample_bytes_u16` are at `:3239` and `:3247`. `:491` cites `decode_staged` at `:1439`, which is at `:1441`. `:579`, `:938` and `:962` cite the identity wire test at `:3355`, which is at `:3358`. `:911` gives `auto_window` as `auto_window.rs:1011-1019`, and the function starts at `:1016`. Each still lands in or next to the named item.

## Verified clean

- The pass 4 fix in `writeFrame`: ticketed sink keeps `UnknownOption` with `option`, the stand-in sink refuses every non-f32 value with `InvalidValue` before `alloc`, and the `bulk.ts` doc comment (`:335-342`) describes exactly that. Each of the two new tests goes red under the mutation that removes or moves its guard.
- `acceptTransferredFrame` checks the form, the length and the word parity before `alloc`. `commitOwned` never sends a u16 wire to an f32 commit.
- The remote.rs comment rewrite at `:1751-1757` now names the histogram range, matching `histogram_index` (`auto_window.rs:786-801`) and `auto_window_histogram`'s doc.
- The plan's area F references to `write_modality_samples` `:2650`, the percentile call `:1644` and `identity_wire` `:2979-2989` now match the tree.
- `samples_all_exact` and `write_u16_wire` use `compact_word` and `as_chunks` with no `as` cast. A partial write returns `None` and leaves `u16_len` 0. `u16_len` is zeroed at `remote.rs:1463` before any refusal.
- `pixel-pipeline.md:289-295` and `:397-408` and `use.html:797` still match the code. No new `unsafe`, `as` cast or `wasm-bindgen` outside `ocelli-wasm` in the area.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), the ignored exhaustive tests, and the ocelli-wasm decode tests, whose only change since the pass 4 receipt is a comment.
- No browser, GPU or real wasm boundary evidence is claimed. The sink tests use hand-built sinks.
- Every mutated file was restored from its saved original before the full suite ran green. The copy is deleted.
- This is a bounded clean review of the decode area. It does not cover the raster or session areas.
