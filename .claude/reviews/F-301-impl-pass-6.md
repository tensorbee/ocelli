# F-301 review, implementation, pass 6

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `e1fcbb41f1cb8a1bace7a4ae0c36fb52b584ca92`, 34 files. The whole story was in scope. `packages/core/src/stack-view.ts` was read end to end, and the lifecycle was judged as one state machine rather than race by race. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`, which gave the same tree hash. That worktree is removed. The F-301 index was not touched (its tree hash is unchanged after the pass), and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 1 defect, 0 smells, 2 nitpicks

## Acceptance challenged

- **Pass 5's fixes, each by mutation.** M1 (unmount stops settling its waiters) turns both clear tests red. M2 (drop the `destroyed` check after the bind) turns the ResizeObserver test red. M3 (the refused-bind branch without `failMount`) turns the refused-bind test and the queued-clear test red. All restored.
- **A display settled by unmount restores what was sent, and nothing loops.** `unmount` settles with `{ kind: "trap" }`, so a waiting display takes its `catch`, which puts back `accepted` when `sent` is still that batch and dispatches nothing. No `catch` reachable from `unmount` calls `recover`, `flushDisplay` or `unmount`. The only handler that sets `trapped` from a `Trapped` rejection is `runShow`'s, and it returns first on a done ticket. Every show waiter `recover` can settle belongs to a superseded, so done, ticket, because only one ticket is live and it is the one awaiting `recover`. Q1 to Q3 below confirm: one replacement worker, never a third.
- **A display flushed while the replacement's bind is held (Q2).** Not tested by the author. Two batches wait on the new `mounted` behind `recover`'s own continuation. They post after the bind in rising seq order, and the newest display is the last one posted. `recover`'s replay posts nothing when the newest equals the initial display. Pass.
- **Every call on a failed view (Q3).** Not tested by the author as a set. A display and a resize waiting on a replacement whose bind is refused settle without an `error` event. Afterwards `setDisplay`, `resize`, `prefetch`, `clear`, `setStack`, `show`, the old ResizeObserver callback and a ratio change post nothing to any worker and start nothing. `clear` resolves, `show` resolves `refused` `render-worker-unavailable`, no canvas, two `destroy` calls fire `viewport.unmounted` once. Pass.
- **A stack reply that lands after its stack was dropped.** Not tested by the author. It fails, see D1.

## The lifecycle as implemented

States, from the code:

- **U**, unavailable: `canDraw()` false, `mounted` resolved false, no canvas, no worker.
- **M**, mounting: canvas appended, worker started and linked, `bind` waiting, `mounted` pending.
- **B**, bound: `mounted` true, `trapped` false.
- **T**, trapped: bound, `trapped` true, no recovery running. The old worker and canvas stay until a `show`.
- **R**, recovering: `recover` ran `unmount`, cleared `trapped`, `dropEpoch`, and the replacement's `bind` waits on a new `mounted`.
- **F**, failed: `failure` set by `failMount`, no canvas, no worker, no link, `drawing` `"unavailable"`.
- **D**, destroyed. **P**, the pool closed, is orthogonal to all of these.

Transitions: U to D. M to B on an accepted bind, M to F on a refused, trapped or throwing bind, M to D. B to T on a trap reply. T to R on a `show`. R to B on an accepted bind, R to F on a refused, trapped or throwing bind, R to D. B, T and F to D. R to T only through a second trap after the replacement bound, which ends that `show` `refused` `trap`.

Each cell below was checked for an unsettled waiter, a leaked worker or canvas, a second recovery and an event after unmount. Q marks a probe of this pass, T an author test, p2 to p5 an earlier pass's probe, and R a reading of the code.

| Event | M | B | T | R | F | D |
|-------|---|---|---|---|---|---|
| `show` | waits on `mounted` (T) | resident or fetch (T) | one recovery (T, Q1) | supersedes, waits on the new `mounted`, no second recovery (p5 R4, R) | refused by name (T, Q3) | refused `destroyed` (T) |
| `setStack` | stack waits on `mounted` | **D1** | stack posted to the poisoned worker, rejected by its trap reply or by `unmount`, caught (Q1) | **D1** when combined with a stale stack post | nothing posted (Q3) | throws (T) |
| `prefetch` | queued until the stack (R) | pumps (T), **D1** | queued, pump held by `trapped`, dropped by `recover`, see N2 | queued until the new stack (R) | nothing posted (Q3) | throws (T) |
| `setDisplay` flush | waits on `mounted` (R) | one batch per frame (T) | deferred, replayed by `recover` (Q1) | waits, newest last (Q2) | nothing posted (Q3) | throws, rAF cancelled (T) |
| `resize`, observer, ratio, window | waits on `mounted` (R) | one post per change (T) | posted, settled by trap or `unmount` (Q1) | measures the new canvas, equal box posts nothing (R) | canvas null, nothing (Q3) | nothing (T) |
| `clear` | waits on `mounted` (p2) | resolves on both halves (T) | settled by trap reply or `unmount` (T) | posts after the bind, or resolves on a refused bind (T) | resolves at once (Q3) | throws (T) |
| `destroy` | bind rejects `Destroyed`, worker terminated (p3, T) | (T) | (p3) | replacement terminated, no third worker (p3, p5 R10) | idempotent, one `unmounted` (Q3) | no-op (T) |
| trap reply | `failMount` (p5 R5) | waiters rejected, `trapped` (T) | late traps settle only old waiters (R) | replacement's trap during bind, `failMount` (p5 R5) | no listener (R) | no listener (T) |
| bind accepted | B, observer built unless destroyed (T) | n/a | n/a | B, display replay (T) | n/a | returns false, no observer (T) |
| bind refused or throws | `failMount` (T) | n/a | n/a | `failMount`, waiters settled (T) | n/a | n/a |
| pool close | later fetch `aborted` (T) | show `aborted`, clear resolves (T) | recovery fails to `failMount` (T) | fetch `aborted` (R) | nothing (R) | nothing (T) |
| decode trap | n/a | pool replays, release settled (p4, p5 R8) | same | same | nothing | nothing |
| late reply from an ended worker | n/a | n/a | n/a | old listener removed, no dispatch (Q4) | none (Q4) | none (T) |

Every cell holds except the two marked D1. `dispatchError` writes to the host directly rather than through the seam, so a refused display or resize reply after `destroy` could still fire. No path reaches it: `destroy` settles every waiter with `destroyed` into the `catch` branches before it disables the seam, and `onMessage` returns on a destroyed view.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | private worktree, staged tree `e1fcbb41` | now | 0, 70 files, 1524 tests |
| `npx tsc --build --force` | F-301 worktree | now | 0 |
| `npx eslint` over `stack-view.ts` and its test, `stack-workers.ts`, `stack-render.worker.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0 |
| `node packages/core/browser/stack.mjs`, no flag and `--session-clear` | same, `dist` from the tsc run above | now, headless Chromium, Linux | 0 and 0. Every F-301 AC line of each run printed, AC19 and AC28 among them |
| Mutations M1, M2, M3 on the pass 5 fixes | private worktree | now | red each, as listed above. Restored |
| Probes Q1 to Q5b | same, a `process.on("unhandledRejection")` counter per test | now | Q1 to Q4 pass. Q5 and Q5b show D1 |
| Candidate fix for D1: write `epoch` only while `stack` is still the promise that posted it | same | now | Q5 and Q5b green, the 52 `stack-view.test.ts` tests green. Reverted |

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p6/p6probes.test.ts`. It reuses the harness of `stack-view.test.ts` and runs from `packages/core/src`.

Not rerun this pass: `cargo test` and `cargo clippy` for `ocelli-wasm` and `ocelli-render`. No Rust file changed since pass 4, which ran them green.

## Defects

### D1, a stack reply that lands after its stack was dropped sets the view's epoch, and a prefetch sent at that epoch is lost

**Where**: `packages/core/src/stack-view.ts:589-597`, `ensureStack`'s callback runs `epoch = reply.epoch` with no check that `stack` is still the promise that posted it. `pumpPrefetch` at `:683` and `dispatchFetch` at `:663` read that global `epoch`.
**Trigger Q5**: a bound view, a prefetch fetch in flight, then `setStack(entries)` and `clear()` in one task. `setStack`'s stack post goes out in a microtask, `clear`'s `dropEpoch` sets `stack = null, epoch = 0`, and the stack reply then arrives and writes its epoch into the dropped state. `prefetch([3])` posts a new stack. Before its reply, the older fetch settles and `dispatchFetch` pumps: `stack` is not null and `epoch` is the stale value, so index 3 is fetched at the dropped epoch. The render worker refuses that frame as `stale` (`stack-render.worker.ts:779`), the `cached` refusal clears `caching`, and nothing asks again. Q5 records index 3 fetched once, at epoch 2, and never at the current epoch 3.
**Trigger Q5b**: the same with `setStack` called twice in one task, and no `clear`. The first stack's reply sets epoch 2 while `stack` is the second, pending, promise, and a prefetch of the second stack is sent at epoch 2.
**Expected**: a prefetched index of the current stack is fetched at the current stack's epoch, so it is cached. `public-api.md`, "`prefetch(indices)` caches frames without drawing them", with the skip rule naming "an index already requested for the current stack".
**Actual**: the index is requested once at a dropped epoch, refused stale, and counts as neither kept nor requested. Nothing on screen is wrong: a later `show` of that index fetches it and draws the right frame. The cost is a wasted decode and a prefetch the caller asked for that silently never caches.
**Contract violated**: the prefetch sentence above. It is the same class as pass 4 D3, a stack identity read from a value that can belong to an older stack, which that fix closed with `generation` for the `cached` reply but not for the epoch a fetch is sent at.
**Smallest regression**: Q5b, asserting that every fetch of the prefetched index names the second stack's epoch. Writing `epoch` only while `stack` is still that callback's own promise (`const mine = mounted.then(...)`, `if (stack === mine) epoch = reply.epoch`, then `stack = mine`) turns Q5 and Q5b green with every existing test green. It was tried in the private worktree and reverted.

## Nitpicks

- **N1**, `packages/core/src/stack-view.ts:493-497`. `failMount` leaves the ResizeObserver, the ratio media query listener and the window `resize` listener in place until `destroy`. Each calls `resize()`, which returns at once because `canvas` is null (Q3), so nothing is posted. Disconnecting them in `failMount` would make the failed state hold nothing but the seam.
- **N2**, `docs/lld/public-api.md`, the trap paragraph. It describes a trap during a `show`. A trap with no `show` in flight leaves the view in state T, where the old frame stays drawn, displays are held for the replay and queued prefetches are held and then dropped by the recovery's `dropEpoch`, until the next `show` replaces the worker. The behaviour is sound. A sentence naming it, and that prefetches queued before a recovery must be asked for again, would let a caller predict it.

## Verified clean

- **Pass 5 D1, fixed.** `unmount` settles every waiting request with a trap reply before it removes the listener and terminates the worker, on all three of its callers (`recover`, `failMount`, `destroy`, where `destroy` has already settled them with `destroyed`). The two clear tests cover both pass 5 triggers, and M1 turns them red.
- **Pass 5 S1, fixed.** The refused-bind test answers `bind` with `ok: false` and checks the canvas, `drawing`, the terminate and the refusal code. M3 turns it red.
- **Pass 5 N1, fixed.** `mountOnce` returns false before building a ResizeObserver on a destroyed view, with a test, and M2 turns it red.
- **Pass 5 N2, fixed.** `public-api.md` now separates a second trap after the replacement bound (`refused` `trap`) from a trap during its bind (`render-worker-unavailable`, the view left unavailable), which matches p5 R5.
- **The new `public-api.md` sentence on ended workers** ("Whenever the view ends a render worker ... it first rejects every request still waiting on that worker as a trap does, so the clear resolves, and no display or resize waiting on the worker dispatches an `error` event") holds against the code and Q3.
- **The acceptance inventory** is unchanged since pass 5 apart from the lifecycle fixes, and its named tests and driver lines were rechecked by the runs above.
- **No new `as` cast, `#[allow]` or `unsafe`** in the delta since pass 5. No pixel crosses the boundary in the new code.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --cine`, `--memory`, `--dpr` and `--dpr-change` were not rerun, since no code they exercise changed after pass 5's runs.
- D1 was reproduced with fakes whose stack replies are held to fix their order. The order it needs (a stack reply after a same-task `clear` or second `setStack`) is the real order in a browser, since the stack post runs in a microtask and its reply in a later task. It was not reproduced in Chromium.
- The next owner is the implementer, for D1, followed by a fresh independent pass.
