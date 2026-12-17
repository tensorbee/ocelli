# F-325 review, pass 4, decode area

**Reviewed**: the staged tree `0660685bfebba133985ed79284487b2df0e6a971` (`git write-tree` in `/data/projects/ocelli-wt/f325`, start and end of the pass), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel/src/{auto_window,percentile_window,stored_pixel}.rs` and their tests, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, the `auto_window` sentence in `examples/folder-viewer/src/use.html`, and the plan's areas D and E. The pass 3 remediation was read as `git diff 3f4a2dc9 0660685b`. No unstaged tracked path.

**Author / reviewer**: the author is the implementer of the staged remediation. This pass is an independent reviewer subagent with no part in the implementation. No further subagents were spawned. Every probe and mutation ran in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p4-decode` with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-decode` and `-j 2`. The worktree was not modified. After the last restore the copy was compared with `diff -rq` against it and was identical apart from the worktree's own untracked `crates/ocelli-wasm/target`.

**Result**: 1 defect, 0 smells, 4 nitpicks.

## Acceptance challenged

- **Pass 3 D1**, the `writeFrame` doc against a stand-in sink. The new guard at `bulk.ts:347-354` runs before the `commitAllocated` branch. MW1 (guard condition replaced by `false`) turns only `refuses a meta naming a u16 form on a stand-in sink before allocation` red, 71 green. MW2 (the same guard moved after `alloc`) turns the same test red, because it asserts `allocs` is 0. Closed for the stand-in sink. The guard's precedence on the ticketed sink is a new defect, see D1.
- **Pass 3 S1**, histogram route entry. MA (`auto_window_histogram` returns `None` for every non-empty frame) turns `auto_window_takes_the_histogram_route_for_an_exact_frame` red, 58 green. It is the only lib test calling `auto_window`, so no concurrent test can raise the shared counter and mask a miss. Closed.
- **Pass 3 S2**, `histogram_stored` over -65,536 through -32,769. MH (`map_or(65_536.0, ...)` to `65_535.0`) and MH2 (`index < HISTOGRAM_ZERO` to `index >= 32_768 && index < HISTOGRAM_ZERO`) each turn `histogram_stored_round_trips_every_index` red, 58 green. The expected value is stepped from -65,536 by one in `f32`, independent of the implementation, and every step is exact. Closed.
- **Pass 3 N1**, plan area E zeroing sentence. `.claude/plans/F-325-design.md:856-858` now says every decode zeroes the length before it writes the samples. `remote.rs:1463` is the assignment, before every refusal in `decode_staged` that can follow a staged image lookup. Closed.
- **Pass 3 N3 and N4**. The decode worker scratch comment (`stack-decode.worker.ts:219-226`) and the new `warm` line (`:24`) match the code at `stack-workers.ts:481-486`, which posts `{ kind: "warm" }` once to slot 0 when no custom factory is set. The remote.rs comment is better but its fallback condition is incomplete, see N2.
- **Callers of `writeFrame`**. Grepped every call site in `packages/`, `examples/` and `tools/`: `boundary.wasm.test.ts`, `options.test.ts`, `errors-class.test.ts`, `instance-bytes.test.ts`, `bulk.test.ts`, `examples/viewer-react/src/core-worker.ts:90`, `tools/bench/page/session-worker.mjs:16` and `:33`, and the two `use.html` examples. None passes a `sampleFormat` key, and no caller spreads a `HandoffMeta` into a `writeFrame` meta. The full vitest suite is green (96 files, 2621 tests). `boundary.wasm.test.ts` needs a built module and was checked by reading only.
- **Error code conventions**. `scripts/error_code_check.py` governs the Rust `ErrorCode` registry and does not cover the shell's string codes. The shell's contract is `docs/lld/public-api.md:152` and `:168-172` and `docs/lld/errors.md:497-502`, which D1 tests.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | worktree, start and end | Executed now | `0660685b...`, unchanged |
| `git diff 3f4a2dc9 0660685b` | worktree | Executed now | the pass 3 remediation, 17 paths |
| `cargo test -p ocelli-pixel --lib --test auto_window_histogram --test percentile_window_samples` | copy | Executed now | exit 0, 59, 5 and 13 passed |
| MA, `auto_window_histogram` returns `None` | copy, lib tests | Executed now | exit 101, only the route entry test red |
| MH, `histogram_stored` maps magnitude 65,536 to 65,535 | copy, lib tests | Executed now | exit 101, only the round trip test red |
| MH2, every index below 32,768 taken as positive | copy, lib tests | Executed now | exit 101, only the round trip test red |
| `vitest run` bulk, stack-decode worker, options, errors-class, index, instance-bytes | copy, shared `node_modules` | Executed now | exit 0, 113 passed |
| `vitest run` (whole default config) | copy | Executed now | exit 0, 96 files, 2621 passed |
| MW1, writeFrame guard condition `false` | copy, bulk, options, errors-class | Executed now | exit 1, 1 red, 71 green |
| MW2, writeFrame guard moved after `alloc` | copy, bulk | Executed now | exit 1, 1 red, 56 green |
| MW3, guard `!== "f32"` to `=== "u16"` | copy, bulk, options, errors-class | Executed now | exit 0, 72 green. N3 |
| Probe: ticketed sink, four metas through `writeFrame` | copy, temporary vitest, deleted | Executed now | see D1 |
| `python3 scripts/prose_check.py` | copy | Executed now | exit 0 |
| `cargo test -p ocelli-wasm` decode-worker lib, `decode_equiv`, `remote_independent` | pass 3 receipt | Prior receipt. `remote.rs` changed since only in one comment | exit 0 |
| Exhaustive `compact_word` and percentile bit filter probes | pass 3 receipt | Prior receipt, source unchanged | 0 mismatches |

## Defects

### D1, on the stock ticketed sink an undeclared `sampleFormat` key no longer throws `UnknownOption`

**Where**: `packages/core/src/bulk.ts:347-354`, the new guard, ahead of `refuseUnknownOptions("FrameCommitMeta", ...)` at `:360`.

**What**: `FrameCommitMeta` does not declare `sampleFormat`. Before the pass 3 remediation, `writeFrame` with a ticketed sink refused `{ ..., sampleFormat: "u16" }` with `UnknownOption` and `error.option` `"sampleFormat"`. The new guard runs first on every sink, so the same call now throws `InvalidOptions`, message `writeFrame commits f32 samples only`, with no `error.option`. It also hides any other unknown key in the same meta.

**Why it is wrong**: `docs/lld/public-api.md:152` lists `FrameCommitMeta` as checked by `writeFrame` with a ticketed sink, and `:168-172` says an own key the list does not name throws `OcelliError` code `UnknownOption` with `error.option` set. `docs/lld/errors.md:497` says the same. HLD section 23 makes the code, not the message, what the shell switches on. Both documents are now false for this key on `sessionBulkSink`, the stock sink. The pass 3 fix was only needed for a sink without `commitAllocated`, where no unknown-key check runs.

**Evidence**: a temporary vitest in the copy built a sink with `alloc`, `allocationTicket`, `commit_frame`, `commitAllocated` and `releaseAllocated`, then called `writeFrame` with `{ viewport: 0, columns: 1, rows: 1, generation: 0 }` plus each extra:

```
{"sampleFormat":"u16"}          | InvalidOptions |              | writeFrame commits f32 samples only
{"sampleFormat":"f32"}          | UnknownOption  | sampleFormat | FrameCommitMeta has no option "sampleFormat"
{"zz":1}                        | UnknownOption  | zz           | FrameCommitMeta has no option "zz"
{"sampleFormat":"u16","zz":1}   | InvalidOptions |              | writeFrame commits f32 samples only
```

The same value of the same undeclared key gets a different code depending on whether it says `"f32"`. Under MW1, which restores the pass 3 behaviour, the first row is `UnknownOption`, and the suite stays green except the stand-in test. So no test pins the ticketed sink's code for this key.

**Scope and regression**: this affects every `writeFrame` caller on `sessionBulkSink` that passes a handoff-shaped meta by mistake, which is the misuse the guard exists for. No pixel is affected, because both codes refuse before `alloc`. The smallest fix is to run the guard only when `session.commitAllocated === undefined`, so the ticketed sink keeps its `UnknownOption`, and to reword the bulk.ts doc to match. The regression is one assertion that `writeFrame` on a ticketed sink with `sampleFormat: "u16"` throws `UnknownOption` with `error.option` `"sampleFormat"`. The other option is to keep the guard first and record the exception in `public-api.md` and `errors.md`. That makes the shell's code depend on the key's value.

## Smells

None.

## Nitpicks

### N1, the plan's Area F line references are still stale

Pass 3 N2 is unchanged, and the remote.rs comment fix moved the lines once more. `.claude/plans/F-325-design.md:902`, `:909` and `:914` (and `:959`) cite `remote.rs:2647`, `:1642` and `:2976-2991`. On this tree `write_modality_samples` starts at `:2650`, the samples-route call is at `:1644`, and `identity_wire` starts at `:2979`. The `:1459-1461` reference at `:546` and `:858` points at the comment above the assignment, which is at `:1463`.

### N2, the remote.rs automatic window comment names only one fallback trigger

`crates/ocelli-wasm/src/remote.rs:1753-1755` says the window takes its pool "when a sample is not an exact integer". `histogram_index` also returns `None` for an exact integer outside -65,536 through 65,535, and `StoredPixelDescription` admits Bits Allocated 32 (`stored_pixel.rs:199`). So a 32-bit frame storing 70,000 takes the pool. The bound the comment exists to state, nothing proportional to the frame, holds either way. `auto_window_histogram`'s own doc (`auto_window.rs:836-838`) states the condition correctly, and the comment could say "a sample outside the histogram".

### N3, the stand-in test pins only `"u16"`, while the doc claims every non-f32 value

The bulk.ts doc says a `sampleFormat` other than `"f32"` is refused on every sink. MW3 (refuse only `"u16"`) left all 72 tests in bulk, options and errors-class green. `SampleFormat` is `"f32" | "u16"`, so another value comes only from an untyped caller. A second `it.each` row with `"u8"` or `undefined` would pin the claim.

### N4, two shell codes for the same bad `sampleFormat` value

`acceptTransferredFrame` refuses a `sampleFormat` that is not a `SampleFormat` with `InvalidValue` (`bulk.ts:693-697`). `writeFrame` refuses the same value with `InvalidOptions`. `errors.md:498` describes `InvalidOptions` as a value that is not an options object, and `:502` gives `InvalidValue` to bad frame fields in `bulk.ts`. Other modules already use `InvalidOptions` for bad option values (`dicomweb-viewer.ts:587-590`), so the convention is loose and this is a preference. It goes away if the D1 fix restricts the guard to the stand-in sink and uses `InvalidValue` there.

## Verified clean

- **`HISTOGRAM_WINDOWS`** (`auto_window.rs:817-820`, `:1021-1024`) is `#[cfg(test)]`, so no release or integration-test build carries the atomic. It counts every `Some` answer of the route, including its refusals, which the entry test does not depend on.
- **`histogram_stored_round_trips_every_index`** covers all 131,072 indices against an independently stepped value, and also checks the round trip through `histogram_index`. Both pass 3 mutations are red.
- **`writeFrame`'s guard** comes before `alloc` on every sink. MW2 proves the test checks that order. Every existing caller in the repository passes no `sampleFormat`, and the full suite is green.
- **The remediated docs**. The plan's area E sentence and state-table row match `remote.rs:1459-1463`. The `warm` line matches `stack-workers.ts:481-486`. The scratch comment matches `readBody`'s reuse. `pixel-pipeline.md:289-295` and `:397-408` and `use.html:797` still match the code. `prose_check.py` is clean.
- **Fresh read of the area**. `auto_window_histogram`'s rank walk, padding containment, zero handling and fallback were re-read against `add_frame` and `add_counted` with no new finding. `positive_percentile_window_samples` steps `rule.step(slots.len())` over exactly `4 * stored_count` bytes, so its index set is the frame route's. The decode worker sends u16 only when `u16Len` is non-zero and exactly half `sampleLen`, and `meta.bytes` is the transferred length. `compact_word` refuses `-0.0`, every non-integer, every negative and every value above 65,535. Pass 3's exhaustive probe stands on unchanged source. No new `as` cast, `unsafe` or `wasm-bindgen` outside `ocelli-wasm` in the area.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts`, which needs a `wasm-pack` build. `tests/auto_window.rs`, about 995 s. The ignored exhaustive tests. The ocelli-wasm decode-worker tests, whose only change since the pass 3 receipt is one comment.
- No browser, GPU or wasm boundary evidence is claimed. The D1 probe uses a hand-built ticketed sink with the `sessionBulkSink` shape, not a generated session. The guard runs before any sink method, so the result does not depend on the sink's internals.
- Every mutated file was restored from the saved original and checked with `diff -rq`. The probe file was deleted. The copy is deleted at the end of the pass.
- This is a bounded review of the decode area. D1 needs a one-branch fix and a one-assertion test, then a fresh independent pass over that change.
