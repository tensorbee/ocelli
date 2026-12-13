# F-302 review, slice B pass 2

**Reviewed**: staged tree `20184312cc3d0dd276d82de7ace50c6e6a40c709` in `/data/projects/ocelli-f301`, branch `work/f-302b-claude`, HEAD `047a76a3` plus the staged change set of 10 files. No tracked path has an unstaged edit. `git write-tree` gave the same hash before and after the pass. Mutations and probes ran in a detached `git worktree` under the scratchpad with the staged patch applied. That worktree was removed afterwards. This report is the only file the pass wrote. The pass also rebuilt the ignored `packages/core/dist` and ran `tsc --build --force` in the slice worktree.
**Scope**: all of slice B, not only the pass 1 fixes. That covers `StackView.releaseFrame` and `release()`, the render worker's `release-frame` and `release` messages with the `installedSeries` prune, and `StackDecodePool.releaseBodies()`. It also covers the `--release` browser row and the README, `cache.md` and `public-api.md` text.
**Author / reviewer**: the author is the Claude implementer agent. The reviewer is a fresh Claude Opus 5.5 subagent that wrote none of this code and did not write pass 1.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Pass 1 findings, re-checked

| Finding | Fix | Verified by |
|---------|-----|-------------|
| D1, false `releaseFrame` comment | Both comments at `stack-view.ts:173-188` now name the on-screen exception in the LLD's words. Test "D1: the released index on screen still resolves at once" | Read against the `show` fast path and `public-api.md`. The test passes and asserts no fetch and no message for the on-screen index |
| S1, cache events after a release | Two "S1: ... drains the ring" worker tests, and the browser row now asserts `released === 3` | W4 (`drainRing()` removed from `onRelease`) and W5 (removed from `onReleaseFrame`) each turn their own test red |
| S2, frame half of the key | View test "S2: releasing frame 0 of a multiframe file" and the worker's S3 multiframe test | V1 (view frame conjunct removed) and W3 (worker frame conjunct removed) each red |
| S3, worker forgetting `kept` | `releaseKeeps` fake variant, where release leaves `committed` intact | W1 (`kept.delete` removed) and W2 (`kept.clear()` removed from `onRelease`) each red |
| S4, cross-view abort | `stack-workers.test.ts` "F-302 S4" test | D-mut (untagged case changed to `abortPort(-1)`) red |
| N1, `installedSeries` unbounded | Pruned to `stackSeries` after a release with glue | W6 (no prune) and W7 (prune to empty) each red |

### The S4 test drives the real decode worker

`realDecodeWorker` imports `stack-decode.worker.ts` itself into a stubbed `self` realm. Only the wasm namespace is mocked, wrapped to count `stage_part10`. The abort path is the worker's own `abortPort`, through `job.controller` and the `signal` it hands to `fetch` (`stack-decode.worker.ts:506-516`). The stubbed `fetch` honours the signal as a browser does. Nothing in the test mirrors the pool or worker logic. Under `abortPort(-1)` the late response stages its body and the outcome is not `aborted`, so the test goes red.

### The N1 prune

Every entry into the cache is checked against `stackEpoch` before it reaches the session (`stack-render.worker.ts:687` and `:793`), and the session refuses a stale epoch too. So after a release only the current stack's series can gain a frame, and pruning to `stackSeries` forgets only series that hold nothing. Two reviewer probes, run against the staged code and then deleted:

- The lead's case: release, then a new frame of the same stack at the same epoch, then release again. `release_series` was called `[1n, 1n]` and the second release answered count 1.
- A series installed after a release and then superseded by a newer stack while it still holds a frame. Release, stack 2 with a cached frame, stack 3, a stale frame of stack 2 refused, release. `release_series` was called `[1n, 1n, 2n, 3n]`, so series 2 was not forgotten.

`onClear` leaves `stackSeries` as it is and sets `stackEpoch` to 0, so a release after a clear still covers the cleared stack's series.

### The browser row's band thresholds

The row's budget is five frames of 16384 bytes, 81920 bytes. The bands are from `crates/ocelli-cache/src/tier.rs:55-99` and `cache.md` "Pressure bands": `Elevated` when `used * 2 >= budget`, `Critical` when `used * 10 >= budget * 9`. Worked by hand:

- Three frames: 98304 doubled is at least 81920, and 491520 is below 737280, so `Elevated`.
- Two frames: 65536 doubled is below 81920, so `Low`.

Any budget B with 4F < B <= 6F gives exactly that pair, where F is one frame. Five frames is inside it and the row's comment states the derivation. Four frames would put three frames in `Critical` and make `release()` cross twice, which the `+ 1` assertion would catch. The thresholds therefore come from the documented bands and were not tuned. The `release()` half's single crossing holds whichever held series the set yields first, since any one of the three leaves two frames.

## Nitpicks

- N1. `public-api.md:1018` and `:1021`. In the documented study-change order of `release()`, then `releaseBodies()`, then `setStack`, a frame already decoded and in transit on a port can land between the `release()` reply and `setStack`. It is cached under the old stack's epoch, which is still current at that point. Row 4 says such a late load is dropped by the epoch, which holds only after `setStack`. The cost is one old-study frame held within the budget, and the next `release()` frees it because its series stays in `installedSeries` (probe 2 above). It is never a wrong pixel. Calling `setStack` first, then `release()` and `releaseBodies()` before the first `show`, closes the window. A sentence in row 4 would also do. The order is the approved plan's, so this is not blocking.
- N2. `stack-render.worker.ts:1035`. Removing the `installed.instance === key.instance` conjunct keeps all 35 worker tests green (W8). The view always installs `instance: 1` (`stack-view.ts:1368`), so no reachable input tells the two apart today. It becomes testable only if a view ever keys a second instance.

## Lifecycle cells

The pass 1 table holds. The two cells it marked **none** now have tests: the on-screen show after a release (D1 test) and the cross-view abort (S4 test). U, M, T, T then R, R, F, G, D, P and the worker refusal cases were re-run green in the full suite.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | `/data/projects/ocelli-f301`, staged tree | now | 0, 71 files, 1601 tests |
| The four stack suites | scratch worktree, staged patch | now | 0, 221 tests |
| `npx tsc --build --force` | `/data/projects/ocelli-f301` | now | 0 |
| `npx eslint` over the six changed sources and `browser/stack.mjs` | `/data/projects/ocelli-f301` | now | 0 |
| `python3 scripts/prose_check.py` | `/data/projects/ocelli-f301` | now | 0 |
| `npm run build -w @ocelli/core`, then `node packages/core/browser/stack.mjs --release` | `/data/projects/ocelli-f301`, headless Chromium, Linux | now | 0. "releaseFrame true then false with one cache.pressure at 32768 bytes and no cache.released ... release() freed 3 frames with 3 cache.released events and one cache.pressure". "releaseBodies() resolved 1 then 0" |
| Worker mutations W1 to W8 | scratch worktree | now | W1 to W7 red, each in the test named for it. W8 green (N2) |
| View mutations V1 (frame conjunct), V2 (series conjunct) | scratch worktree | now | both red |
| Decode worker untagged abort to `abortPort(-1)` | scratch worktree | now | red, the S4 test |
| Reviewer probes, the N1 prune (two cases) | scratch worktree, then removed | now | both green on staged code |

## Limitations

- `gate viewer-browser` was not run, by the lead's instruction. `gate --floor`, `package_check` and the wasm size gate were not run, because slice B changes no Rust.
- The browser row was not re-run under a band or drain mutation. The S1 drain half was proved red in that row by pass 1. The band thresholds were checked by hand against `tier.rs` above.
- N1's in-transit window was reasoned from the message order and the epoch checks. It was not reproduced in a browser.
