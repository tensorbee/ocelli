# F-301 review, implementation, pass 5

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `8165b65a57c9134ebdd11167f5ae0508f74e7aad`, 34 files. The whole story was reviewed. The delta from the pass 4 tree `78952c7d` is six files (`stack-view.ts` and its test, `stack-workers.ts`, `public-api.md`, `feature-availability.md`, `packages/core/README.md`), and it was read line by line. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`, which gave the same tree hash. That worktree is removed. The F-301 index was not touched (its tree hash is unchanged after the pass), and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 1 defect, 1 smell, 2 nitpicks

## Acceptance challenged

- **failMount racing destroy.** Not tested by the author. R3: the first bind is answered `ok: false` and `destroy()` runs in the same task. The only host events are `viewport.mounted` and `viewport.unmounted`, no canvas is left, `drawing` reads `"unavailable"`, a later `show` resolves `refused` `destroyed`, no rejection. R10: `destroy()` while a trap recovery's bind is held, then the bind is refused. The show resolves `refused` `destroyed`, the replacement worker is terminated, no event fires. Pass. R2, a destroy between an accepted bind reply and `mountOnce`'s continuation, leaves one `ResizeObserver` created after destroy, see N1.
- **failMount during a trap recovery with a show in flight.** Not tested by the author with a second show. R4: show(2), trap, show(3) while the replacement's bind is held, then the bind is refused. show(2) resolves `superseded`, show(3) resolves `refused` `render-worker-unavailable`, no canvas, `drawing` `"unavailable"`, the replacement terminated. Pass. R5: a second trap during the replacement's bind. The show resolves `refused` `render-worker-unavailable` and the view stays unavailable, which `public-api.md` states ("the bind is refused or traps"), see N2.
- **The generation counter across a trap recovery.** Not tested by the author. R6: `prefetch([1])` in flight, a trap with no show, `show(2)` recovers, `prefetch([1])` again. Index 1 is fetched a second time at the new worker's epoch 1, equal to the old epoch 1, and the old fetch's late `fetched` reply keeps nothing. `show(1)` then resolves `resident: true` with no further fetch. Pass. The epoch collision is harmless because the trap removed the old prefetch's `cached` waiter and `recover`'s `mount` frees every slot.
- **A prefetch answered after its generation changed.** Covered by the two new tests for `setStack` and `clear`, and R6 for a recovery. The real render worker takes its epoch from `writeStack`, so `clear` does not restart it. Pass.
- **The pool closing after a clear posted its releases (R7), and a decode worker trap while a clear waits on its release (R8).** Not tested by the author. Both resolve the clear with no rejection. Pass.
- **A clear posted to a render worker the view then terminates.** Not tested by the author. It fails, see D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | private worktree, staged tree | now | 0, 70 files, 1520 tests |
| `npx tsc --build --force` | F-301 worktree | now | 0 |
| `npx eslint` over `stack-view.ts` and its test, `stack-workers.ts`, `stack-render.worker.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0 |
| `node packages/core/browser/stack.mjs` with no flag, `--session-clear`, `--memory`, `--dpr-change`, `--dpr` | same, `dist` from the tsc run above | now, headless Chromium, Linux | 0 for each. AC6 to AC10, AC13, AC14, AC16, AC17, AC19, AC28 and AC31 lines printed. AC20 recorded the live-view throw. AC25 memory growth 0 over 200 shows. AC30 kept `[16 .. 9]`. AC12 republished once with the camera unchanged. AC11 edges within 1e-5 at ratios 1, 1.25, 1.5 |
| Mutation M1: drop the closed-pool return in `postStackRelease` | private worktree | now | red, "clear on a view whose pool closed resolves". Restored |
| Mutation M2: `mount`'s catch never calls `failMount` | same | now | red, the four builder, closed-pool and trap-after-close tests. Restored |
| Mutation M3: `requested` ignores the flight's generation | same | now | red, both "prefetched again" tests. Restored |
| Mutation M4: `dropEpoch` does not advance `generation` | same | now | red, same two tests. Restored |
| Mutation M5: the `ready.ok !== true` branch returns false without `failMount` | same | now | green, 48 of 48. See S1 |
| Probes R1 to R11 | same, a `process.on("unhandledRejection")` counter per test | now | R2 to R10 pass (R2 noted as N1). R1 and R11 show D1 |

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p5/probes.test.ts`. It reuses the harness of `stack-view.test.ts` and runs from `packages/core/src`.

Not rerun this pass: `cargo test` and `cargo clippy` for `ocelli-wasm` and `ocelli-render`. No Rust file changed since pass 4, which ran them green.

## Defects

### D1, `clear()` never settles when its render half was posted to a worker the view itself then terminates

**Where**: `packages/core/src/stack-view.ts:545-553` (`unmount` removes the listener and terminates the worker without settling `waiters`), reached from `recover` at `:722-723` and from `failMount` at `:493-494`. `clear` at `:1051-1054` posts `request({ kind: "clear" })` to whatever `worker` is current when `mounted` settles.
**Trigger R1**: a render worker trap with no show in flight, for example during a prefetch's `cache_frame`, a resize or a display. Then `clear()`. Its `mounted.then` posts `clear` to the poisoned worker, which answers every message with `trap` in a later task (`stack-render.worker.ts:1146-1149`). Before that reply arrives a `show` runs, sees `trapped`, and `recover` calls `unmount`, which removes the listener and terminates the old worker. The `trap` reply is never read, the `clear` waiter stays in `waiters` and the clear is pending for good. R1 records `state: "pending"` after the recovered show resolved `shown`.
**Trigger R11**: the same trap, then `clear()`, `setStack(...)` and `show(0)` in one task. `recover` has replaced `worker` before `clear`'s callback runs, so `clear` goes to the replacement, which serialises it behind `bind` (`enqueue`, `stack-render.worker.ts:308-310`). The bind is refused, `failMount` terminates the replacement, and the clear is again pending for good, while `show(0)` resolves `refused` `render-worker-unavailable`.
**Expected**: `clear()` settles. Every other path that ends a worker settles its waiters: a trap rejects them (`:440-445`) and `destroy` rejects them (`:1081-1083`).
**Actual**: the promise neither resolves nor rejects until `destroy`.
**Contract violated**: `public-api.md:837-838`, "It resolves when every one answered, or, for the render worker's part, when `destroy` runs first". Here the render worker never answers and `destroy` does not run. The same class as pass 1 D2. A session-clear routine that awaits `view.clear()` (the target's `onClear`, plan item 10) never reaches `blankDocuments`.
**Smallest regression**: R1 and R11, each asserting `clear()` settles. Settling every outstanding waiter with a `trap` reply inside `unmount`, before the terminate, as the trap handler does, satisfies both. Every consumer already handles a `Trapped` rejection (pass 3 checked them), and the waiters `recover` meets were posted to the old worker after its trap.

## Smells

### S1, the refused-bind branch of `mountOnce` is untested

**Where**: `packages/core/src/stack-view.ts:533-536`, `if (ready.ok !== true) { failMount(); return false; }`.
**Mechanism**: no test answers a `bind` with `ok: false` (the only `bind` in `stack-view.test.ts` is the fake's success reply at `:181`). With the `failMount()` call removed (M5) all 48 tests stay green, and the view would leave an unbound canvas in the host with `drawing` reading `"available"`, the pass 4 D2 symptom. The branch is the plan's ownership row ("a refused bind removes it, `drawing` reads `"unavailable"`") and the case `public-api.md:751` names ("the bind is refused"). R3 and R4 show the branch works today, so this is a hazard, not a present fault.
**Smallest regression**: a render fake that answers `bind` with `ok: false`, then the host has no canvas, `drawing` is `"unavailable"`, the worker is terminated and `show` resolves `refused` `render-worker-unavailable`. R4 in the probe file is one such test.

## Nitpicks

- **N1**, `packages/core/src/stack-view.ts:537-541`. When `destroy()` runs between an accepted bind reply and `mountOnce`'s continuation (R2), the continuation builds a new `ResizeObserver` and observes the removed canvas after `destroy` disconnected the old one. Its callback calls `resize()`, which returns at once on a destroyed view, so nothing is posted or dispatched. A `destroyed` check before the observer is built would close it.
- **N2**, `docs/lld/public-api.md`, the trap paragraph. "A second trap in the same `show` resolves `refused` `trap`" holds for a second trap after the replacement bound. A second trap during the replacement's bind resolves `render-worker-unavailable` and leaves the view unavailable (R5), which the earlier paragraph states ("the bind is refused or traps"). Naming that case in the trap paragraph would remove the apparent conflict.

## Verified clean

- **Pass 4 D1, fixed.** `postStackRelease` returns a resolved promise on a closed pool before `poolState` can throw, and its doc comment matches. The pool now settles waiting releases on `close` and on a decode worker trap. The `released` and `release-refused` replies are matched by the id the pool assigned per release. M1 goes red.
- **Pass 4 D2, fixed for every trigger named there.** `mount` wraps `mountOnce` in a `try`, and a throw that is not a destroy calls `failMount`, which removes the canvas, terminates any started worker and disconnects the link. `show` refuses `render-worker-unavailable` from then on, and `runShow` reports `failure` ahead of `trap`. M2 goes red. The remaining gap is D1 (waiters on the terminated worker) and S1 (the refused-bind test).
- **Pass 4 D3, fixed.** `InFlight` carries `generation`, `caching` stores it, and `requested` and the `cached` handler compare it. `dropEpoch` advances it, including inside `recover`, so the render worker's epoch restarting at 1 after a trap is never used as identity. M3 and M4 go red.
- **Pass 4 N1, fixed.** `packages/core/README.md` now names `error` as the event and `voi-lut-active` as its `detail.code`.
- **Docs written since pass 4.** `public-api.md`'s failure paragraph, its prefetch sentence ("an index already requested for the current stack"), its closed-pool clear sentence, `feature-availability.md`'s new paragraph and the core README paragraph were each checked against the code and the probes. Apart from the `clear` sentence that D1 falsifies and N2, each holds. `drawing` "becomes" unavailable, which is accurate: after a builder that throws, `drawing` reads `"available"` and the canvas is present until the next microtask, when `failMount` runs.
- **The acceptance inventory.** AC1 to AC5, AC9, AC13 to AC15, AC17, AC18, AC21, AC22, AC28, AC29 and AC31's event half have named tests in `stack-view.test.ts`. AC23 has two tests in `OcelliStackView.test.tsx`. AC6 to AC14, AC16, AC17, AC19, AC20, AC28's bitmap half, AC30 and AC31's bytes printed their lines in the driver runs above. AC25's two halves were read by `--memory`. AC24 is the operator's equipped measurement, and AC26 and AC27 were judged in pass 1 and belong to F-304 respectively. The Rust slices are unchanged since pass 1.
- **No new `as` cast, `#[allow]` or `unsafe`** in the delta since pass 4. No pixel crosses the boundary in the new code.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --cine` was not run, since it is the operator's measurement.
- D1 was reproduced with fakes that model the real worker's two relevant behaviours: a poisoned worker answers every message with `trap` in a later task, and messages are handled in order behind `bind`. It was not reproduced in Chromium.
- `bin/ocelli.sh wasm` was not rebuilt, and the driver ran against the existing `pkg`.
- The next owner is the implementer, for D1 and S1, followed by a fresh independent pass.
