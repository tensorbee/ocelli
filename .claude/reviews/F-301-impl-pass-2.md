# F-301 review, implementation, pass 2

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `5c31e4de4df5c1dba39a3d5bfbb8b9a333ca3fff`, 34 files. The whole story was reviewed, and the delta from the pass 1 tree `e141b392` (nine files: `stack-view.ts` and its test, `stack-render.worker.ts` and its test, `stack.mjs`, `public-api.md`, `benchmarks.md`, `subjects.json`, the plan) was read line by line. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`. It gave the same tree hash. That worktree is removed. The F-301 index was not touched, and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the pass 1 record.
**Result**: 1 defect, 0 smells, 1 nitpick

## Acceptance challenged

- **D1 with a replayed display.** Not tested by the author. Zoom 2 set and accepted, then a trap during `show(5)`. The new worker receives one `display` replay, the refetched frame presents at the zoom 2 camera with the replay's seq, and `fitScale()` reads 50. It also reads 50 in the author's default-display case. Both pass.
- **Destroy racing a show and three prefetches.** Not tested by the author. The show resolves `refused` `destroyed`, the late frames answered afterwards change nothing, and no `error` event fires. It passes.
- **Destroy with a display batch and a resize in flight.** Not tested by the author. It fails, see D1 below.
- **`clear()` called and then `destroy()` before the canvas binds.** `clear()` settles. It passes.
- **Status ids against view request ids**, judged under "Verified clean" and N1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npx vitest run packages/core packages/react` | private worktree, staged tree | now | 0, 70 files, 1510 tests |
| `npx tsc --build --force` | F-301 worktree, staged tree | now | 0 |
| `npx eslint` over `stack-view.ts`, `stack-render.worker.ts`, `stack-workers.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0, clean over 2409 files |
| `cargo test -p ocelli-wasm --lib`, `cargo test -p ocelli-render --lib`, `cargo clippy -p ocelli-render -p ocelli-wasm --all-targets -- -D warnings` | same. No Rust file changed since pass 1 | now | 0, 115 passed. 0, 152 passed and 11 ignored. 0. `target/*/incremental` cleared afterwards |
| `node packages/core/browser/stack.mjs` with no flag, then `--session-clear`, `--dpr`, `--dpr-change` | same, `dist` rebuilt by the tsc run above, `pkg` and `pkg-decode` built 12:24 after the last Rust edit at 11:50 | now, headless Chromium, Linux | 0 for all four, every F-301 line printed |
| `node packages/core/browser/stack.mjs --memory` | same | now | 0. AC30 kept `[16 .. 9]`. AC25 cache half max used 131072 of 131072. AC25 memory half 2031616 bytes after 100 shows and 2031616 after 200, growth 0, bound 16384 |
| Mutation: `recover` without `zoomBySeq.set(0, 1)` | private worktree | now | red, "fitScale reads the fresh worker's seq 0 at zoom 1 after a trap with the default display". Restored |
| Mutation: `destroy` clears waiters without settling them | same | now | red, "destroy before the render worker's cleared reply resolves clear". The P3 probe below goes green under this mutation, so the error events come from the D2 remediation. Restored |
| Mutation: `requested` ignores `caching` | same | now | red, "a prefetch whose fetched reply beats its cached reply is not fetched again". Restored |
| Probes P1 (replay after trap), P2 (destroy races show and prefetch), P4 (clear then destroy before bind) | same | now | pass |
| Probe P3, destroy with a display and a resize in flight | same | now | fails, two `error` events with `detail` `{ name: "error", code: "refused" }` after `destroy()` |

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p2/probes.test.ts`.

## Defects

### D1, `destroy()` dispatches a false `error` event `refused` for every display batch and resize still in flight

**Where**: `packages/core/src/stack-view.ts:1007-1009` (`destroy` settles each waiter with `{ kind: "destroyed" }`), together with `:805-811` (`flushDisplay` treats any reply without `ok: true` as a refusal and calls `dispatchError`) and `:845-847` (`resize` does the same).
**Trigger**: a display batch or a resize posted and not yet answered, then `destroy()`. In the probe, the render fake holds `display` and `resize` replies, then `setDisplay({ zoom: 2 })`, one animation frame, a box change and `resize()`, then `destroy()`.
**Expected**: no event on the host after `destroy`. The view refused nothing. The worker was terminated by the view itself.
**Actual**: two `error` events reach the caller's element after `destroy()` returned and after `viewport.unmounted`, each with `detail.code` `"refused"`. `request` rejects only a reply whose kind is `trap`, so `{ kind: "destroyed" }` resolves as a reply with no `ok`, and both handlers take the refusal branch. `dispatchError` writes to `host` directly, not through the disabled seam, so nothing stops it. Before the pass 1 remediation these waiters were dropped and no event fired.
**Contract violated**: `public-api.md` "Stack view, F-301" names the host's `error` event as the signal of a refused display. The same section's new sentence says `destroy` "resolves every request still waiting on that worker as a trap does", which is false, since a trap rejects and dispatches nothing (`:813-815`, `:849`). A caller that surfaces `error` events, for example as a "window refused" notice, reports a refusal for a view that was only unmounted, which is the React unmount path of `useStackView`.
**Smallest regression**: the P3 probe, a held display and a held resize, `destroy()`, then the host has no `error` event. Settling the waiters in `destroy` the way the trap path does, so each `request` rejects, would keep `clear()` settling and dispatch nothing. The prose sentence must then match whichever behaviour lands.

## Smells

None.

## Nitpicks

- **N1**, `packages/core/browser/stack.mjs:478-479`. The comment says a status id from the top of the u32 range "never meets" the view's request ids. The view's `nextId` counts up from 1 and wraps only after `U32_MAX`, so it does reach `0xfffff001` after about 4.29 billion requests. Within any driver run that cannot happen, and the page listener filters on `kind: "status"` while the view never sends `status`, so a collision could only hand a view waiter the status reply. "Cannot meet within a run" would be exact.

## Verified clean

- **Pass 1 D1, fixed.** `recover` puts `zoomBySeq` entry 0 back at zoom 1 before the replay. A fresh worker's readbacks carry seq 0 until it accepts a display, and `takeReadback` prunes only seqs below the readback's, so entry 0 survives until a replayed seq arrives and then goes. Default display and replayed display both read 50. The fake render worker now echoes the seq of the last display it applied, as the real worker's `readback()` does from `displaySeq`. The fake answers `displayed` with `state` even when no frame is on screen, where the real worker sends none. The view ignores a reply without `state`, so no test result depends on that difference.
- **Pass 1 D2, fixed for `clear`, with D1 above as its side effect.** `clear()` settles after `destroy` with or without the decode workers' replies outstanding: `release` is always answered by `onRelease`, and the pool settles waiting releases on `close` and on a decode trap. The bind, stack, show, cached and presented waiters all handle a `destroyed` reply without a throw or an unhandled rejection. Only the display and resize handlers turn it into an event.
- **Pass 1 D3, fixed.** The `status` reply carries `memoryBytes`, the render module's `memory.buffer.byteLength` from the `InitOutput` that `glue.default()` returns, null before load. A count, no pixel. The worker test asserts 131072 for a two-page fake memory. `stack.mjs --memory` reads it after show 100 and show 200 and asserts growth at most 16,384 bytes. Linear memory grows in 64 KiB pages, so that bound means no growth at all, which is stricter than the plan's text and not weaker. `benchmarks.md` and the `stack_view.worker_memory` note now describe what the driver does.
- **Pass 1 N2, fixed.** `caching` is keyed by index with the epoch it was sent in, cleared by `dropEpoch`, and deleted only when its own epoch's reply or refusal settles it. A prefetch whose `fetched` reply arrives first is not fetched again, and the mutation goes red.
- **Pass 1 N1 and N3, fixed.** The stray JSDoc block now sits above `windowFor`, and the plan's AC26 names all three exports in a dated implementation note.
- **Status ids.** `statusId` starts at `0xfffff000` and increments before use, so ids run from `0xfffff001` to `0xffffffff` and wrap to `0xfffff000`. Every id stays a u32, which the worker's `u32Of` accepts. Wrap is safe. Collision with view ids is impossible within a run, see N1.
- **The React binding.** `useStackView` depends on the three option values, not the object. `OcelliStackView` keys `entries` and `display` by value and guards `show` against an index past the stack.
- **No new `as` cast, `#[allow]` or `unsafe`** in the delta since pass 1. The Rust is unchanged since pass 1 and its casts, allows and fixtures were judged there.
- **`README.md`, `use.html`, `more.html`**: unchanged since pass 1, re-read against the current API. No sentence is stale.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --cine` was not run. It is the operator's measurement.
- `bin/ocelli.sh wasm` was not rebuilt. The Rust is unchanged since the `pkg` build.
- Every browser observation is the CPU raster in headless Chromium on Linux.
- The next owner is the implementer, for D1, followed by a fresh independent pass over the changed material.
