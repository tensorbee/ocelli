# F-301 review, implementation, pass 7

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `163913bb37b9a9589b3d584c0a7114da168c3b55`, 34 files. The whole story was in scope. The delta since pass 6's tree `e1fcbb41` is three files: `packages/core/src/stack-view.ts`, its test and `docs/lld/public-api.md`. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`, which gave the same tree hash. That worktree is removed. The F-301 index was not touched (its tree hash is unchanged after the pass), and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Acceptance challenged

- **Pass 6's fixes, each by mutation.** M1 (drop `await Promise.resolve()` in `mount`'s catch) turns "a builder that throws at once" red. M2 (write `epoch` without `stack === mine`) turns both new epoch tests red. M4 (drop `detachWatches` from `failMount`) turns the failed-recovery and the throwing-builder tests red. All restored.
- **The replaced-worker guards.** M3 (drop `worker !== started` at `stack-view.ts:542`) and M5 (`current = true` at `:559`) leave all 57 tests green. By reading, neither guard is reachable. `worker` changes only through `mount` and `unmount`. `unmount` runs from `destroy` (covered by `destroyed`), from `failMount` (called only by the mount that is running) and from `recover` (called only by the live show's `runShow`, which is itself awaiting this mount's `mounted`). A bind that `unmount` interrupts is rejected, so the success path never sees a replaced worker. The guards are defensive, and a surviving mutation is what an unreachable guard gives. No finding.
- **Every call in the gap after a synchronous mount throw.** Not tested by the author as a set. Q1 to Q5 below. Pass, with N1.

## The one-microtask deferral

**Why it is there.** Pass 6 folded `mountOnce` into `mount`, so a throw before the first `await` is now caught synchronously while `createStackView` is still running. `failMount` then calls `detachWatches`, which reads `onWindowResize`, a `const` declared at `:587`, after `let mounted = mount()` at `:582`. Without the deferral that read sits in the temporal dead zone, and even with a hoisted function the watches are armed after the mount, so a synchronous `failMount` would detach nothing and the view would then arm watches on a failed mount. The red M1 test is that case.

**Is it sound.** Yes. `createStackView` is synchronous, so the microtask cannot run before it returns, and by then `armRatio` and the window listener are in place. The extra microtask also runs on failures after the bind's `await`, where it is harmless: `destroyed` and `worker === started` are read after it. The timing matches the tree before pass 6, where `await mountOnce()` on a rejected promise also put `failMount` at least one microtask after the return. `public-api.md` says `drawing` "becomes" `"unavailable"`, which allows it.

**Does it paper over a construction-order problem.** Partly, see N1. The construction order is the cause, and the deferral works around it rather than removing it. Moving `onWindowResize` and the two arming lines above `let mounted = ...` and deleting the `await Promise.resolve()` was tried in the private worktree. All 57 `stack-view.test.ts` tests and the five probes stay green, and the gap disappears: right after `createStackView` returns, `drawing` reads `"unavailable"` and the host holds no canvas. `resize`, which the moved listener calls, is a hoisted declaration, and neither a media query change nor a window resize can fire synchronously during construction, so `mounted` is never read in its dead zone. That is the cleaner fix. The present one is correct and pinned by a test, so it does not block.

**Can anything observe the gap.** Only the getters. Probes, with a builder that throws `SecurityError` and every call made synchronously after `createStackView` returns:

- **Q1**: `drawing` reads `"available"` and the host holds the canvas during the gap. Then `setStack`, `clear`, `prefetch([1])`, `setDisplay`, `resize` and `show(0)`, in that order. `show` resolves `refused` `render-worker-unavailable`, `clear` resolves, no fetch reaches a decode worker, no `error` event, and afterwards no canvas, `drawing` `"unavailable"`, no ratio listener and no window listener. Zero unhandled rejections. (With `clear` after `show`, the show resolves `superseded`, which is `clear`'s documented supersede and not a gap effect.)
- **Q2**: `destroy` in the gap. The deferred `failMount` sees `destroyed` and does nothing. Events are `viewport.mounted` then one `viewport.unmounted`, a second `destroy` adds none, watches are gone, `show` resolves `destroyed`.
- **Q3**: `transferControlToOffscreen` throws after the worker started and linked, with and without a `destroy` in the gap. Both ways the worker is terminated, its listener removed, it was sent `start`, `connect`, `disconnect`, and no canvas or watch is left.
- **Q4**: a pool closed before `createStackView`. The builder is never called, `show` resolves `refused` `render-worker-unavailable`, nothing is left.
- **Q5**: the worker started and linked, then `pool.close()` in the gap, then `setStack` and `show`. Same clean end, no rejection.

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p7/p7probes.test.ts`. It reuses the harness of `stack-view.test.ts` and runs from `packages/core/src`.

## The lifecycle, rechecked

Pass 6's states hold against the current code: U, M, B, T, R, F, D, with P orthogonal. This pass adds **G**, the gap: a mount whose step threw before its first `await` has its canvas appended (and its worker started, when the throw came later than the builder), `failure` unset and `failMount` one microtask away. G follows `createStackView` for the initial mount and follows `recover`'s `unmount` for a replacement. G goes to F, or to D on a `destroy` in the gap. F now also holds no watches, since `failMount` runs `detachWatches`.

| Event | M | B | T | R | F | D | G |
|-------|---|---|---|---|---|---|---|
| `show` | waits on `mounted` (T) | resident or fetch (T) | one recovery (T, p6 Q1) | supersedes, no second recovery (p5, R) | refused by name (T, p6 Q3) | refused `destroyed` (T) | refused `render-worker-unavailable` (Q1, Q5) |
| `setStack` | stack waits on `mounted` | a dropped stack's reply sets no epoch (T, M2) | posted to the poisoned worker, rejected and caught (p6 Q1) | a stale stack reply sets no epoch (T, R) | nothing posted (p6 Q3) | throws (T) | stack rejects `CoreLoadFailed`, caught (Q1) |
| `prefetch` | queued until the stack (R) | pumps at the current epoch (T) | held by `trapped`, dropped by `recover` (R, doc now says so) | queued until the new stack (R) | nothing posted (p6 Q3) | throws (T) | nothing fetched (Q1) |
| `setDisplay` flush | waits on `mounted` (R) | one batch per frame (T) | held, replayed by `recover` (T) | waits, newest last (p6 Q2) | nothing posted (p6 Q3) | throws, rAF cancelled (T) | nothing posted (Q1) |
| `resize`, observer, ratio, window | waits on `mounted` (R) | one post per change (T) | posted, settled by trap or `unmount` (p6 Q1) | measures the new canvas (R) | no watch left (T, M4) | nothing (T) | `resize` measures, `mounted` false posts nothing (Q1) |
| `clear` | waits on `mounted` (p2) | resolves on both halves (T) | settled by trap or `unmount` (T) | posts after the bind or resolves (T) | resolves at once (p6 Q3) | throws (T) | resolves (Q1) |
| `destroy` | bind rejects `Destroyed` (T) | (T) | (p3) | replacement terminated (p3, p5) | idempotent, one `unmounted` (p6 Q3) | no-op (T) | one `unmounted`, deferred `failMount` skipped, worker terminated (Q2, Q3) |
| trap reply | `failMount` (p5) | waiters rejected, `trapped` (T) | late traps settle only old waiters (R) | `failMount` (p5) | no listener (R) | no listener (T) | cannot arrive, a reply is a task (R) |
| bind accepted | B (T) | n/a | n/a | B, display replay (T) | n/a | false, no observer (T) | n/a, no bind posted |
| bind refused or throws | `failMount` (T) | n/a | n/a | `failMount`, watches detached (T) | n/a | n/a | this is how G is entered |
| pool close | later fetch `aborted` (T) | show `aborted` (T) | recovery fails to F, watches detached (T) | fetch `aborted` (R) | nothing (R) | nothing (T) | F, worker terminated (Q5) |
| decode trap | n/a | pool replays (p4, p5) | same | same | nothing | nothing | nothing |
| late reply from an ended worker | n/a | n/a | n/a | listener removed (p6 Q4) | none | none (T) | none (Q3) |
| getters `drawing`, canvas | | | | | `"unavailable"`, none | `"unavailable"` | `"available"`, canvas present, see N1 |

Every cell holds. The pass 6 D1 cells now hold by the two new tests and M2. The getter row in G is the only state a caller can see that differs from F, for one microtask, and the documented "becomes" allows it.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | private worktree, staged tree `163913bb` | now | 0, 70 files, 1529 tests |
| `npx tsc --build --force` | F-301 worktree | now | 0 |
| `npx eslint` over `stack-view.ts` and its test, `stack-workers.ts`, `stack-render.worker.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0 |
| `node packages/core/browser/stack.mjs`, no flag | same, `dist` from the tsc run above | now, headless Chromium, Linux | 0. AC14, AC16, AC17, AC19, AC28 and AC31 among the printed lines |
| Mutations M1 to M5 | private worktree | now | M1, M2, M4 red as listed. M3, M5 green, unreachable guards. Restored |
| Probes Q1 to Q5 | same | now | 5 passed, zero unhandled rejections |
| Reorder alternative: arm watches before `mount`, no microtask | same | now | 61 tests green (57 plus Q1 to Q4, Q5 was written later), gap closed. Reverted |

Not rerun: `cargo test` and `cargo clippy` for `ocelli-wasm` and `ocelli-render`, since no Rust file changed since pass 4, which ran them green. `stack.mjs --session-clear`, `--cine`, `--memory`, `--dpr` and `--dpr-change`, since nothing they exercise changed after pass 6.

## Nitpicks

- **N1**, `packages/core/src/stack-view.ts:558` and `:582-591`. The one-microtask deferral is a correct workaround for a construction-order problem: `failMount` can now run synchronously during `createStackView`, before `onWindowResize` is initialised and before any watch is armed. Arming the watches before `let mounted = mount()` and removing the deferral fixes the order itself, keeps every test green and removes the gap, so `drawing` reads `"unavailable"` and no canvas is in the host from the moment `createStackView` returns. The `detachWatches` doc comment and the catch comment would then lose the premise they currently carry.
- **N2**, `packages/core/src/stack-view.ts:554-557`. The catch comment says a throw before the first await is caught "while createStackView is still running". That is true of the initial mount only. A replacement mount's synchronous throw is caught inside `recover`, where the deferral is unnecessary but harmless.

## Verified clean

- **Pass 6 D1, fixed.** `ensureStack` writes `epoch` only while `stack` is the promise that posted it. `mine` is assigned before its callback can run, since the callback waits on `mounted.then`. Both pass 6 triggers are now tests and M2 turns them red. A dropped stack's promise still returns its own epoch to a `show` awaiting it, but that show was superseded by the same `setStack` or `clear` and returns on `ticket.done`.
- **Pass 6 N1, fixed.** `failMount` detaches the observer, the ratio query and the window listener, through the `detachWatches` that `destroy` now shares. `destroy` after `failMount` runs it again, which is idempotent.
- **Pass 6 N2, fixed.** The new `public-api.md` sentences on a trap with no `show` in flight hold against the code: the canvas stays until `recover`, `flushDisplay` returns on `trapped` so the display waits for the replay, `pumpPrefetch` returns on `trapped`, and `recover`'s `dropEpoch` empties the queue.
- **The new display replay test** pins an ordering that holds by construction: the stale display's `catch` runs as a microtask of the trap or `unmount`, before the replacement's bind, which arrives in a later task.
- **No new `as` cast, `#[allow]` or `unsafe`** in the delta since pass 6. No pixel crosses the boundary.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction.
- The gap probes use the fakes. The gap is one microtask long, and no browser event or worker reply can land inside it, so a Chromium run would show nothing a fake cannot.
- No blocking finding. N1 is the implementer's call.
