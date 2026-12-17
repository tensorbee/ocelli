# F-325 review, pass 9, session, cache and packaging

**Reviewed**: staged tree `339e3672` in `/data/projects/ocelli-wt/f325`, `git diff --cached 5b0ca350`, with the delta since pass 8 read as `git diff 7aa50b13 339e3672`. No unstaged paths. `git write-tree` in the worktree still printed `339e3672` at the end of the pass.
**Author / reviewer**: an independent reviewer agent. It wrote none of the F-325 code, the plan or passes 1 to 8.
**Result**: 0 defects, 0 smells, 1 nitpick (carried from pass 8)

## Acceptance challenged

- **The delta leaves this area alone.** It touches `auto_window.rs`, `cpu.rs` and `remote.rs` rustdoc, `render-graph.md`, `bulk.test.ts` and the plan. Of those, only the plan and `bulk.test.ts` are in this area. None of `session.rs`, `image.rs`, `stack-render.worker.ts`, `stack-view.ts`, `stack-workers.ts`, the React files, the LLDs in scope, README, AS_BUILT or the ledgers changed.
- **The plan's moved citations.** `session.rs:1773` is `let words = Rc::new(words);` in `remember_u16_frame`, the wrap the sentence describes. `bulk.ts:501` is the `commit_cached_frame_u16` `ExportUnavailable` throw in the session sink, and `bulk.ts:675` is the `commitAllocatedU16 === undefined` check in `commitOwned`. All three are correct.
- **The new allocation assertions in `bulk.test.ts`.** Mutation M1 moved `acceptTransferredFrame`'s whole-word `LengthMismatch` check below `session.alloc`. The test `refuses a u16 handoff whose length is not whole words before the copy` went red at the new assertion with `expected 2 to be +0`. The code was then restored and `cmp` confirmed it matched the worktree. The assertion discriminates.
- **Drop-in for `@ocelli/core`.** `warmStackDecoder` is exported from `stack-workers.ts` only. `index.ts` re-exports only `openStackDecodePool` and `INCUMBENT_PET_WINDOW` from that module, and the package `exports` map has the single `.` entry. So it is not public, which matches `public-api.md`. The only public addition is the type `SampleFormat`. No public export was removed (`^-export` over `packages/core/src` is empty). `public-api.md:748-756` was checked against `openStackDecodePool`'s code. `eager` is set by a factory or by an explicit `decodeWorkers`. `warm` is `factory === undefined`. `warmStackDecoder` clears `warm` before posting, so it posts once per pool. The lazy start in `postStackFetch` answers `aborted` and leaves `slot.worker` null, so the next demand retries.
- **Drop-in for `@ocelli/react`.** The props and exports are unchanged. The only additions are the internal `StackKeyCache` and `DisplayKeyCache` interfaces. Pass 8's differential key probe covered behaviour, and this pass did not repeat it.
- **The decode worker's `warm`.** It is posted after `start` on the same worker, so the order holds and `moduleUrl` is set. A load failure goes through `ensureInstance`'s retryable rule, and the rejection is swallowed with `.catch(() => undefined)`.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -j 2 -p ocelli-wasm -p ocelli-cache --lib`, `CARGO_TARGET_DIR=target/p3-session` | fresh rsync copy of tree `339e3672`, `.rs` touched | now | exit 0. ocelli-wasm 152 passed, 2 ignored. ocelli-cache 44 passed, 1 ignored |
| vitest on `stack-workers`, `stack-render.worker`, `stack-view`, `bulk`, `stack-decode.worker` and `OcelliStackView` tests, node 24.23 | same copy, node_modules symlinked | now | 6 files, 318 passed (304 plus 14, the same count as pass 8 across the two node versions) |
| M1, move the u16 whole-word refusal after `alloc` | `packages/core/src/bulk.ts` in the copy | now | red, 1 failed of 58, `expected 2 to be +0`. Restored and `cmp` clean |
| `python3 scripts/deviation_check.py` | worktree | now | `OK: 41 deviations declared, every citation resolves` |
| Ledger rows | BACKLOG `:512`, CURRENT_SPRINT `:13`, SPRINT_TRACKER `:322`, allocation.json | now, read | status `done` in both tables. The tracker is dated 2026-12-16. The allocation entry's sprint, dependency and matched batch figures agree with AS_BUILT |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, carried from pass 8, `cache_committed_frame`'s doc names a condition the shape check made unreachable

`crates/ocelli-wasm/src/session.rs:907-908` still says the samples exist only when the commit produced "a multiple of four bytes for the f32 wire or of two for the u16 wire". Both commit forms are refused `Shape` earlier unless the length is one or three samples per pixel. The sentence is not false. It does not block.

## Verified clean

- **AS_BUILT F-325 entry.** It is unchanged since pass 8 and is still true after the delta. The delta's `bulk.test.ts` allocation counts fall under the "worker and bulk tests for the u16 wire" it names, and the rustdoc rewordings change no claim it makes. The crate list was checked against the diff: `Stored::as_le_bytes`, the `bytemuck` dependency and the `PrimitiveValue` re-export are present. The cited `use.html:797` is the `auto_window` sentence, and it still agrees with the reworded `auto_window` rustdoc ("when the frame admits one").
- **`ocelli-cache` public surface.** It adds `CompactSamples` and `compact_word` and removes nothing.
- **Lazy pool paths.** `connectStackRenderWorker` gives an inactive slot a closed placeholder port. `disconnect` and `postRelease` treat a null worker correctly, and `postRelease` answers `false`. `replaceTrapped` returns early on a null worker. The `terminate` handle uses `worker?.`.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and wasm size. This pass did not re-measure the benchmark figures in `build-targets.md`, `benchmarks.md` and README. Pass 7 checked them against each other.
- Pass 8's React differential probe was not repeated, because neither the React files nor `stack-view.ts` changed in the delta.
- This is a bounded clean review of one area on tree `339e3672`. It is not the completion gate's verification of that tree.
- The scratch copy was deleted, and the worktree was not modified.
