# F-301 review, implementation, pass 3

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `9e3d28476ab9b114232b8b771aec446b6de8fec3`, 34 files. The whole story was reviewed, with the destroy and teardown paths read line by line in `packages/core/src/stack-view.ts` and `packages/core/src/stack-workers.ts`. The delta from the pass 2 tree `5c31e4de` is four files: `stack-view.ts` and its test, `public-api.md` and `browser/stack.mjs`. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`. It gave the same tree hash. That worktree is removed. The F-301 index was not touched, and the canonical checkout's files were neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 1 defect, 0 smells, 0 nitpicks

## Acceptance challenged

- **Destroy before the canvas binds**, with a show, two prefetches, a display batch, a resize and a clear all waiting. Not tested by the author. The show resolves `superseded`, since `clear` overtook it, the clear resolves, no fetch is posted, the only host events are the seam's `viewport.mounted` and `viewport.unmounted`, and no rejection is unhandled. Pass.
- **Destroy in the same task as a render worker trap, before `runShow` sees the trap.** Not tested by the author. The show resolves `refused` `destroyed` and no second render worker is started. Pass.
- **Destroy while a running trap recovery waits on the new worker**, once each with the new worker holding its `bind`, its `stack` and its display replay. Not tested by the author. Each case: the show resolves `refused` `destroyed`, the new worker is terminated, no third worker starts, no `error` event, no unhandled rejection. Pass.
- **A show begun after destroy** resolves `refused` `destroyed`. `clear`, `setDisplay` and `resize` throw `InvalidOptions`. A late `trap` and a late `lutActive` reply from the terminated worker dispatch nothing. Pass.
- **Destroy with three prefetches and a show in flight, then the decode workers' late `fetched` replies.** The show resolves `refused` `destroyed`, no further fetch is posted. Pass.
- **Destroy while a `stack` reply is held after `setStack`, with a prefetch and a show waiting.** Pass.
- **The caller closes the pool while prefetched indices are still queued.** Not tested by the author. It fails, see D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | private worktree, staged tree | now | 0, 70 files, 1511 tests |
| `npx tsc --build --force` | F-301 worktree, staged tree | now | 0 |
| `npx eslint` over `stack-view.ts`, `stack-render.worker.ts`, `stack-workers.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0, clean over 2409 files |
| `cargo test -p ocelli-wasm --lib`, `cargo test -p ocelli-render --lib`, `cargo clippy -p ocelli-render -p ocelli-wasm --all-targets -- -D warnings` | same. No Rust file changed since pass 1 | now | 0, 115 passed. 0, 152 passed and 11 ignored. 0. `target/*/incremental` cleared afterwards |
| `node packages/core/browser/stack.mjs` with no flag, `--session-clear`, `--memory` | same, `dist` rebuilt by the tsc run above | now, headless Chromium, Linux | 0 for all three. AC25 memory half growth 0 over 200 shows, AC30 kept `[16 .. 9]` |
| Mutation: `settleWith` resolves a `destroyed` reply instead of rejecting it | private worktree | now | red, "destroy with a display and a resize in flight dispatches no error event". Restored |
| Mutation: `destroy` clears the waiters without settling them | same | now | red, "destroy before the render worker's cleared reply resolves clear". Restored |
| Probes P1 to P6, P8, P9, P10 (the destroy cases above, a show in flight at pool close, one prefetch at pool close) | same, with a `process.on("unhandledRejection")` counter per test | now | pass |
| Probes P7 and P11, pool closed with prefetches queued | same | now | fail, see D1 |

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p3/probes.test.ts`.

## Defects

### D1, closing the pool with prefetches queued leaks an unhandled rejection and refuses a show in flight with the wrong code

**Where**: `packages/core/src/stack-view.ts:612-617` (`dispatchFetch` calls `pumpPrefetch()` inside the fetch outcome's `.then`), `:641-659` (`pumpPrefetch` registers the `cached` waiter and the `caching` entry, then calls `dispatchFetch`, whose `postStackFetch` throws synchronously), and `:659` (`void dispatchFetch(...).then(...)` has no rejection handler). `postStackFetch` throws `InvalidOptions` "the stack decode pool is closed" from `poolState` (`stack-workers.ts:560-562`).
**Trigger**: a view on a two-worker pool, `prefetch([1, 2, 3, 4])`, so two fetches are in flight and two indices queue, then `pool.close()`. `close` resolves both pending fetches `aborted`. Each outcome's `.then` runs `pumpPrefetch`, which takes a queued index, finds an idle slot and calls `postStackFetch` on the closed pool. The throw rejects the promise `dispatchFetch` returned, and that promise's only consumer is the unhandled chain at `:659`.
**Expected**: closing the pool aborts what the view had queued. No rejection escapes the library, and a show in flight resolves `refused` `aborted`, as it does when nothing is queued (probe P9 passes).
**Actual**: P7 records two unhandled rejections, `OcelliError` `InvalidOptions` "the stack decode pool is closed", before `destroy` is even called. P11, the same with `show(5)` in flight, records one unhandled rejection and the show resolves `refused` with code `InvalidOptions` instead of `aborted`, because the show's own outcome `.then` threw inside its `Promise.race`. Each failed pump also leaves its `cached` waiter in `waiters` and its index in `caching` for the epoch, since the throw comes after both are set.
**Contract violated**: the lead's pass 3 criterion that no decode-side wait leaves an unhandled rejection, and `public-api.md` "Stack view, F-301", where a show resolves `refused` with the fetch's refusal code. The pool is caller-owned (D-36) and `close()` is public (`packages/core/README.md` "Stack decode pool"). Nothing in the docs orders `close` after every view's `destroy`, and a React page that opens the pool in a parent and closes it in that parent's effect cleanup can reach this order on unmount.
**Affected consumers**: any page that closes its pool while a view has queued prefetches, including `OcelliStackView` under a parent that owns the pool. The browser reports `Uncaught (in promise) OcelliError` and error trackers record it.
**Smallest regression**: P7, prefetch four indices on a two-worker pool, close the pool, then the test sees no unhandled rejection. P11 adds a show in flight and expects `refused` `aborted`. A `dispatchFetch` that turns a synchronous `postStackFetch` throw into the `aborted` outcome and frees its slot, or a `pumpPrefetch` that stops on a closed pool before registering its waiter, would satisfy both.

## Smells

None.

## Nitpicks

None. Pass 2's N1 is fixed: the `stack.mjs` comment now says the status ids cannot meet the view's ids "within a run".

## Verified clean

- **Pass 2 D1, fixed.** `settleWith` (`stack-view.ts:187-193`) rejects a `trap` reply with `Trapped` and a `destroyed` reply with `Destroyed`, and both `request` and `awaitReply` use it. Every consumer of a rejected wait handles it: `flushDisplay` restores `sent` and dispatches nothing (`:829-831`), `resize` swallows (`:865`), `clear` swallows its render half (`:996`), `ensureStack` rejects into `stack.catch` (`:552`) and every caller of it catches, `mount` rejects into `mounted`'s `.catch(() => false)` (`:519`, `:673`), the prefetch `cached` wait catches (`:657`) and the show's `presented` wait is pre-caught (`:723`) and caught again in `runShow`. Both mutations above go red.
- **No recovery after destroy.** `runShow`'s catch tests `Destroyed` or `destroyed` before `Trapped` (`:754-761`), and the loop's trap branch is reached only through `continue` after a `ticket.done` check. A destroy that lands during `recover()`'s mount terminates the new worker, the bind rejects `Destroyed`, `mount` answers false and `recover` returns without a third worker (probe P3 for bind, stack and display replay held).
- **`destroy` and the decode side.** Fetches on the disconnected port resolve, never reject, and `pumpPrefetch` returns on `destroyed` (`:629`). A clear posted before destroy has its release answered in order before the worker sees `disconnect`. A clear whose bind never answered posts no release at all (`:994`).
- **`public-api.md`'s new sentence** ("`destroy` rejects every request still waiting on that worker as a trap does, so the clear resolves, and no display or resize waiting on the worker dispatches an `error` event") matches the code and the probes.
- **No new `as` cast, `#[allow]` or `unsafe`** in the delta since pass 2. The Rust is unchanged since pass 1 and was judged there.
- **The rest of the story** (Rust slices, worker protocol, React binding, docs, READMEs, `use.html`, `more.html`) is unchanged since pass 2, which judged it clean, and the tests, lint, type check and browser driver above still pass on it.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --cine`, `--dpr` and `--dpr-change` were not run this pass.
- `bin/ocelli.sh wasm` was not rebuilt. The Rust is unchanged since the `pkg` build.
- The React unmount order that would close a parent's pool before a child's view is destroyed was argued, not executed. D1 stands on the direct `close()` sequence alone.
- Every browser observation is the CPU raster in headless Chromium on Linux.
- The next owner is the implementer, for D1, followed by a fresh independent pass.
