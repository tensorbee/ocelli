# F-301 review, implementation, pass 4

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `78952c7d086f910c14429e54c55d54b84e2b9e15`, 34 files. The whole story was reviewed, not only the pass 3 remediation. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`, which gave the same tree hash. That worktree is removed. The F-301 index was not touched, and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 3 defects, 0 smells, 1 nitpick

## Acceptance challenged

- **Pass 3 D1, the pool closed with prefetches queued.** The two new tests pass, and with the `try`/`catch` in `dispatchFetch` removed both go red (mutation below). Fixed.
- **Pool close racing clear, clear first.** A clear in flight, then `pool.close()`. The clear resolves and nothing rejects. Pass.
- **Pool close racing clear, close first.** Not tested by the author. It fails, see D1.
- **Pool close racing a trap recovery.** Not tested by the author. The show resolves `refused` `trap`, which is defensible, but the recovery leaves an unbound canvas in the host with `drawing` reading `"available"`. See D2, whose wider trigger is a render worker that cannot be constructed.
- **A pool shared by two views, one destroyed.** View A with two prefetches and a show in flight is destroyed. A's show resolves `refused` `destroyed`, B's show is answered and resolves `shown`, a decode worker trap afterwards is recovered and B's next show resolves `shown`, and no rejection is unhandled. Pass.
- **The React hook under `StrictMode`.** Not tested by the author. With the real `createStackView` under jsdom, stubbed `OffscreenCanvas` and a fake render worker: the double effect builds two render workers, terminates the first, leaves one canvas in the host and publishes one view, which reads `"available"`. Unmount terminates both and leaves no canvas. A remount on the same pool leaves exactly one live render worker and one canvas. Pass.
- **A stack replaced while prefetches are in flight.** Not tested by the author with a second prefetch. It fails, see D3. A stack replaced with a show in flight resolves the old show `superseded` and the new show fetches at the new epoch and resolves `shown`. Pass.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | private worktree, staged tree | now | 0, 70 files, 1513 tests |
| `npx tsc --build --force` | private worktree, then the F-301 worktree | now | 0, 0 |
| `npx eslint` over `stack-view.ts`, `stack-workers.ts`, `stack-render.worker.ts`, `packages/react/src` | F-301 worktree | now | 0 |
| `python3 scripts/prose_check.py` | same | now | 0, clean over 2409 files |
| `cargo test -p ocelli-wasm --lib`, `cargo test -p ocelli-render --lib`, `cargo clippy -p ocelli-render -p ocelli-wasm --all-targets -- -D warnings` | private worktree | now | 0, 115 passed. 0, 152 passed and 11 ignored. 0. `target/*/incremental` cleared before removal |
| `node packages/core/browser/stack.mjs` with no flag, `--cine`, `--dpr` | F-301 worktree, `dist` from the tsc run above | now, headless Chromium, Linux | 0 for all three |
| Mutation: remove the `try`/`catch` around `postStackFetch` in `dispatchFetch` | private worktree | now | red, both "the caller closes the pool with prefetches queued" tests. Restored |
| Mutation: `COLOUR_IDENTITY_CENTRE` 128 to 120 in `session.rs` | same | now | red, `rgb_invert_draws_255_minus_each_stored_channel_and_ignores_the_window`, drew `[18, 136, 255]` for stored `[10, 128, 250]`. Restored |
| Mutation: drop `*colour_invert &&` from the colour window's invert | same | now | red, same test. Restored |
| Sweep: `CpuRaster::converted_colour_window(128, 256, true)` then `byte_from_channel`, every x in 0 to 255 | same, a throwaway integration test, deleted | now | every x maps to `255 - x`. Invert off is `is_identity()` |
| Probes Q1 to Q8 | same, with a `process.on("unhandledRejection")` counter | now | Q2, Q5, Q7 pass. Q1, Q3, Q3b, Q4, Q6, Q6b, Q8 show D1 to D3 |
| Sketch for D3: `InFlight` carries a counter `dropEpoch` bumps, `requested` compares it | same | now | Q6 and Q6b pass, `stack-view.test.ts` stays green. Restored, not proposed as the only fix |

The probe files are kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p4/probes.test.ts` and `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-301-p4/strict.test.tsx`. Both reuse the harness of `stack-view.test.ts` or the real `@ocelli/core`, and run from `packages/core/src` and `packages/react/src` respectively.

## Defects

### D1, `clear()` on a view whose pool is closed rejects `InvalidOptions` after it has already blanked the canvas

**Where**: `packages/core/src/stack-view.ts:1005` calls `postStackRelease(pool, joined)` with no guard. `packages/core/src/stack-workers.ts:717`, `postStackRelease` begins with `poolState(pool)`, which throws `InvalidOptions` "the stack decode pool is closed" on a closed pool.
**Trigger**: a view shows a frame, the caller calls `pool.close()`, then `await view.clear()`.
**Expected**: `clear` resolves. `postStackRelease`'s own doc comment (`stack-workers.ts:712-714`) says the promise "resolves once every worker answered, or once the pool closed", and a closed pool leaves no body to release. The same closed pool already makes `show` resolve `refused` `aborted` and `prefetch` drain silently, the pass 3 remediation's contract.
**Actual**: probe Q1. `clear()` rejects with `OcelliError` `InvalidOptions` "the stack decode pool is closed". By then the epoch is dropped and the render worker's `clear` is already posted, because the array literal evaluates `request({ kind: "clear" })` before `postStackRelease` throws. So the canvas blanks and the caller is told the call failed. The sample in `use.html` section 5.8 and `packages/core/README.md` awaits `clear()` with no catch.
**Contract violated**: `postStackRelease`'s doc comment, and `public-api.md` "Stack view, F-301": "`clear()` ... resolves when every one answered", which names no rejection.
**Smallest regression**: show a frame, `pool.close()`, then `await view.clear()` resolves and no rejection is unhandled. A `postStackRelease` that answers a closed pool with a resolved promise satisfies it, as would a `clear` that skips the release when the pool is closed.

### D2, a render worker that cannot start leaves its canvas in the host and `drawing` reading `"available"`

**Where**: `packages/core/src/stack-view.ts:476-486`, `mount` appends the canvas and sets `canvas` before `startStackRenderWorker` (`:483`), and `:519` and `:682` turn a thrown `mount` into `false` with no cleanup. Only the `ready.ok !== true` branch (`:495-500`) removes the canvas and sets `drawing` to `"unavailable"`.
**Trigger**: any synchronous throw from `startStackRenderWorker` or `connectStackRenderWorker`. Q8: a `renderWorker` builder that throws, which is what `new Worker(...)` does under a CSP `worker-src` that forbids the script, and `renderWorker` is documented as "a builder for tests and CSP". Q4: `createStackView` on a pool already closed. Q3 and Q3b: the pool closes, then the render worker traps, so `recover` runs `mount` on a closed pool.
**Expected**: the state the bind-refused path produces, and what `public-api.md` says for a browser without a module worker: nothing left appended and `drawing` `"unavailable"`, or a throw from `createStackView` before anything is appended, as for every other bad option.
**Actual**: Q8 and Q4: `createStackView` returns, one blank `<canvas>` stays in the host, `drawing` reads `"available"`, and every `show` resolves `refused` `CoreLoadFailed`. Q3: the first show resolves `refused` `trap`, then the host holds one new unbound canvas, `drawing` reads `"available"` and the next show resolves `refused` `CoreLoadFailed`. A throw from `connectStackRenderWorker` after a successful start would also leave the started render worker unterminated.
**Contract violated**: `StackView.drawing`, "`"available"` on the CPU route, else `"unavailable"`", which a page reads to decide whether to offer the view, and `public-api.md`'s "nothing is appended or started, `drawing` is `"unavailable"`" for a browser that cannot run the module worker.
**Smallest regression**: Q8, a `renderWorker` that throws, then the host has no canvas and `drawing` is `"unavailable"`. Q3b, close the pool, trap the render worker, `show`, then the host has no canvas.

### D3, an index prefetched again after `setStack` or `clear` is dropped while the old epoch's fetch of the same index is in flight

**Where**: `packages/core/src/stack-view.ts:627-633`, `requested` counts any `inflight` entry with the same index, and `InFlight` (`:359-362`, set at `:610`) carries no epoch. `dropEpoch` (`:556`) clears `queue`, `caching` and `kept` but not `inflight`, rightly, since the slot is still busy.
**Trigger**: `prefetch([1])`, then `setStack(other)` while that fetch is in flight, then `prefetch([1])`. The same holds after `clear()`, and for a superseded show's fetch of that index.
**Expected**: index 1 of the new stack was never requested, so it is queued and fetched once a decode worker is idle. `public-api.md`: "A kept index, the shown index and an index already requested are skipped."
**Actual**: Q6 and Q6b. The second `prefetch([1])` is skipped and never queued. After the old fetch ends, refused `stale` or answered, the decode workers saw exactly one fetch of index 1, the old stack's URL at epoch 1. The new frame is never prefetched, and a later `show(1)` pays the full fetch. No wrong pixel is drawn.
**Contract violated**: `public-api.md` "Stack view, F-301", the prefetch paragraph, and AC28's "caches frames without drawing them".
**Smallest regression**: Q6, prefetch 1, `setStack` with new URLs, prefetch 1, end the old fetch, then the decode workers have seen two fetches of index 1, the second at the new epoch. A counter that `dropEpoch` advances, carried on `InFlight` and compared in `requested`, satisfies it with the existing suite green.

## Smells

None.

## Nitpicks

- **N1**, `packages/core/README.md`, the stack view paragraph: "a window you set on that frame raises an `error` event named `voi-lut-active`". The event's name is `error` and `voi-lut-active` is its `detail.code`, as `use.html` section 5.8 says. "an `error` event whose `detail.code` is `voi-lut-active`" would match.

## Verified clean

- **Pass 3 D1, fixed.** `dispatchFetch` (`stack-view.ts:612-619`) turns the synchronous throw into the `aborted` outcome, frees the slot through the same `.then`, and `pumpPrefetch` drains the queue one aborted fetch at a time. The `cached` waiter is deleted and `caching` settled on the aborted outcome (`:669-673`). The regression tests go red without the fix.
- **`cpu.rs` `raster_rgb_windowed_into`.** Hand arithmetic, PS3.3 C.11.2.1.2 LINEAR at centre 128 and width 256: c - 0.5 = 127.5, w - 1 = 255, so y = ((x - 127.5) / 255 + 0.5) 255 = x, with x <= 0 giving 0 and x > 255 giving 255, the identity on 0 to 255. PS3.3 C.11.6.1 INVERSE over 0 to 255 then gives 255 - y, so stored (10, 128, 250) draws (245, 127, 5), the test's fixture. The f32 path rounds to exactly `255 - x` for all 256 inputs (sweep above). The window reuses `ColourWindow` from `ocelli-pixel`, so no LUT arithmetic is duplicated. `raster_rgb_into` and `raster_color_into` pass `ColourWindow::initial()`, so their output is unchanged.
- **The Rust session changes.** `cache_frame` refuses a foreign ticket, a wrong length, another viewport, a zero or stale epoch and a bad index before it touches the cache, takes the commit's one or three f32 per pixel shape rule, and changes nothing displayed. `clear_cpu_source` zeroes without reallocating. `set_colour_invert` defaults off, so the folder viewer's remote route still draws colour as stored. The render worker turns it on once at bind (`stack-render.worker.ts:843`). No new `as` cast or `unsafe`. The `#[allow(clippy::too_many_arguments)]` on the private `raster_color_windowed` is a lint on arity, not on a cast.
- **The React hook.** `useStackView` destroys before publishing null and the seam is disabled inside `destroy`, so the StrictMode re-run can enable the same host. `OcelliStackView`'s `show` effect guards a late result with `live`, and runs after the `setStack` effect in the same commit.
- **Docs.** `README.md`, `use.html` section 5.8 and the React paragraph in section 6, `more.html`'s new paragraph, `packages/react/README.md` and `packages/core/README.md` were read against the code. Every API name, default (128 MiB), event and code they name exists and behaves as written, apart from D1's unstated rejection, D2's case and N1. `more.html`'s "This folder viewer does not use it" holds: `page.html` never calls `createStackView`. Section numbering 5.1 to 5.8 is contiguous.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --memory`, `--session-clear` and `--dpr-change` were not run this pass.
- `bin/ocelli.sh wasm` was not rebuilt. `stack.mjs` ran against the existing `pkg` build.
- The React StrictMode probe used the real `createStackView` with stubbed `OffscreenCanvas`, `Worker` and `transferControlToOffscreen` under jsdom, not a browser.
- Every browser observation is the CPU raster in headless Chromium on Linux.
- The next owner is the implementer, for D1 to D3, followed by a fresh independent pass.
