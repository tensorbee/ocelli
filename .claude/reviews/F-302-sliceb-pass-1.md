# F-302 review, slice B pass 1

**Reviewed**: staged tree `92816976c2783cb605adf82d03bc518063389a51` in `/data/projects/ocelli-f301`, branch `work/f-302b-claude`, HEAD `047a76a3` plus the staged change set of 10 files. The working tree equals the index, with no unstaged tracked path. `git write-tree` gave the same hash before and after. Mutations and probes ran in a detached `git worktree` under the scratchpad with the staged patch applied, removed afterwards. This report is the only file the pass wrote.
**Scope**: slice B only. `StackView.releaseFrame` and `release()`, the render worker's `release-frame` and `release` messages, `StackDecodePool.releaseBodies()`, the `--release` browser row, and the README, `cache.md` and `public-api.md` text. Slice A was reviewed in its own passes.
**Author / reviewer**: the author is the Claude implementer agent. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of this code.
**Result**: 1 defect, 3 smells, 1 nitpick

## Defects

### D1. The `releaseFrame` doc comment says the next `show` of a released index fetches, and for the index on screen it does not

- **Where**: `packages/core/src/stack-view.ts:177`. The `release()` comment at `:183` says "any other index" without naming the index it excludes.
- **Trigger**: show 0 and then 1, call `releaseFrame(1)`, then call `show(1)`.
- **Expected, from the comment**: a fetch.
- **Actual**: the `show` fast path at `:1269-1278` answers `{ status: "shown", index: 1, resident: true }` and posts no fetch. A reviewer probe in `stack-view.test.ts` asserted `{ status: "shown", resident: true, fetched: 0 }` and passed.
- **Contract**: microscope section 3. The comment ships in the public `.d.ts` and contradicts `public-api.md`, which states the exception correctly: "a `show` of that index with no other `show` in flight still resolves at once". The behaviour itself is sound, since the committed samples stay. Note 5 is judged acceptable. Only the comment is false.
- **Smallest regression**: make both comments name the exception in the LLD's words. Add the probe as a test, because no test covers this cell. "release() makes every next show fetch" checks `index` 2 but never shows it.

## Smells

### S1. Nothing asserts the `cache.released` and `cache.pressure` events after a release

- **Where**: `stack-render.worker.ts:1054` (`drainRing()` in `onRelease`), with `:1039` in `onReleaseFrame` in the same class. `browser/stack.mjs:1590-1594` reads the count and only prints it.
- **Trigger**: delete `drainRing();` at `:1054`.
- **Expected**: a test goes red, because `cache.md` and the worker's comment say each series that held a frame pushes its `cache.released`.
- **Actual**: all 31 render worker unit tests stay green. With the mutation rebuilt into `dist`, `node packages/core/browser/stack.mjs --release` exits 0 and prints "release() freed 3 frames with 0 cache.released events". Unmutated, it prints 3.
- **Contract**: microscope section 2. The ring is drained only on activity, so without this call the events wait for the next publish.
- **Smallest regression**: in the row, `assert.equal(released, 3)`, or `>= 1` if the drain timing is not settled by then. Add a unit test that an `events` reply follows `released`.

### S2. The frame half of the key match has no test at either layer

- **Where**: `stack-view.ts:1075` (`entry.frame === key.frame`) and `stack-render.worker.ts:1035` (`installed.frame === key.frame`).
- **Trigger**: remove either conjunct.
- **Expected**: red.
- **Actual**: the stack-view (109) and render worker (31) suites stay green. Every fixture URL holds only frame 0.
- **Consequence**: `releaseFrame` on frame 0 of a multiframe file would forget the kept facts of its other frames. Each would then cost a needless fetch and decode. The pixels would not be wrong.
- **Proof**: a reviewer probe with the stack `[a.dcm#0, a.dcm#1, b.dcm#0]` and `releaseFrame(0)` expects `show(1)` to make no fetch. It passes on the staged code and goes red with the `stack-view.ts:1075` mutation.
- **Smallest regression**: that probe as a test, plus the same shape against the worker's `kept`.

### S3. The worker forgetting `kept` on a release cannot be observed, and one test title claims that it can

- **Where**: `stack-render.worker.ts:1036` (`kept.delete`) and `:1056` (`kept.clear()`). The test title is `stack-render.worker.test.ts:848`, "... and forgets every kept frame".
- **Trigger**: delete either line.
- **Actual**: all 31 tests stay green. The implementer named the `:1036` half of this gap. `:1056` is the same gap and was not named.
- **Why**: `onShow` checks `frameResident`, and the fake's `release_frame` and `release_series` clear `committed`, as the real session does. So `resident: false` comes from the session, not from `kept`. In the real module the deletion is memory hygiene, which drops the held VOI LUT and mask wires. It is not a correctness guard.
- **Contract**: microscope section 4. The title passes both ways.
- **Smallest regression**: add a fake variant whose release leaves `committed` intact, so a kept entry left behind would answer `resident: true`. The other option is to retitle the test and state at `:1036` that the session's residency is the guard.

### S4. The untagged release aborting every view's fetch is now documented and load-bearing, and no test reaches it

- **Where**: `stack-workers.ts:165-169`, the `public-api.md` `releaseBodies` paragraph, and the purge pattern's "before the new study's first `show`, not after". The code is the decode worker's `abortPort(null)` (`stack-decode.worker.ts:867`, pre-existing).
- **Trigger**: change the untagged case to `abortPort(-1)`, which aborts nothing.
- **Actual**: all of `packages/core/src` stays green, 1568 tests.
- **Why it matters**: the abort is also what keeps an old study's fetch that is still in flight from staging its body after the purge. Without it, "no encoded body of the previous study stays in a decode worker" (plan decision 5) silently fails.
- **Smallest regression**: in a decode worker test, with a pending fetch from port 2, an untagged `release` answers `fetched` `refused` `aborted` for it, and `release_body` is not called afterwards.

## Nitpicks

- N1. `installedSeries` (`stack-render.worker.ts:315`) only grows, so every `release()` makes one `release_series` call per URL the worker was ever given. After a release, every series outside the current stack holds nothing. The set could be reset to `stackSeries` there.

## The implementer's notes, judged

1. **Cross-view abort.** Acceptable. The operator's D-36 answer makes `releaseBodies` an untagged page-level purge. The abort is required for the purge to be complete, since an in-flight fetch would otherwise re-stage an old body. The behaviour is documented, with the order to follow. A view does not retry an aborted show, so a second view that already moved to the new study shows `refused` `aborted` and the app must reshow. The docs say so. The gap is the missing test, S4.
2. **Count of workers that held a body.** It matches the plan's "staged bodies dropped", because a decode worker holds at most one body. Mutating the count to `answers.length` and the settle to ignore `released` both go red.
3. **Synthetic keys.** Correct. Indices with the same URL and frame share one cache entry, so releasing one releases all of them. The comment and the LLD both say so, and the "same frame of the same file" test covers it. The frame half is S2.
4. **`release()` over every installed series.** This matches the plan's "every series id the view has installed". See N1.
5. **On-screen show after release.** The behaviour is sound and the LLD states it. The plan's AC5 and its state table say "every next show fetches", and the implementation narrows that for the frame on screen. I accept the narrowing because the committed samples stay. The public comment is D1.
9. **F-301's `clear()` releases only the current stack's series.** This is pre-existing and outside the slice. The purge table does not rely on `clear()`: the study change uses `release()` and sign-out uses `destroy()`. No document in this diff is made false by it.

## Lifecycle cells

The progress note `.claude/scratch/F-302-progress.md` carries no table. I checked the new cells against the F-301 lifecycle states (pass 7) and the tests:

| State | `releaseFrame` / `release` | Test |
|-------|----------------------------|------|
| U, no `OffscreenCanvas` | false / 0, nothing started | U |
| M, bind pending | posted after the bind | M |
| B | releases, forgets at call and reply | AC5 tests, in flight across `setStack`, cached before release |
| T, trapped | nothing posted, false / 0 | T |
| T, trap with a release in flight | settled false / 0 | T, T then R |
| R, recovering | waits, posts to the replacement only | R, T then R |
| F, builder throws or bind refused | false / 0 | F and G, F |
| G, one-microtask gap | false / 0 | F and G |
| D, destroy in flight, late reply | settled, nothing dispatched | D |
| P, pool closed | render cache still released | P |
| worker refusal | false / 0, no error event | refused |
| show of the on-screen index after a release | resolves at once | **none**, D1 |
| `releaseBodies`: closed, close in flight, `release-refused`, decode trap | 0 / settled | AC6 tests |
| `releaseBodies`: cross-view abort | `aborted` | **none**, S4 |

Mutations of the view's forget at call, forget at reply, the generation guard, `kept.clear` in `release()` and `count === 1` were each red. So were the worker's `installedSeries` mutated to `stackSeries`, and the pool's count, settle, closed guard and per-slot posting.

## Purge pattern docs against behaviour

- The README sentence, the six-row table and the ordering sentence agree with the code: `release()` before `setStack` because `setStack` releases nothing, and `releaseBodies()` before the new study's first `show` because of the abort.
- The `--release` row on the real modules confirmed four things:
  - `releaseFrame` returns true and then false.
  - The other frame stays resident with no fetch.
  - `release()` frees 3 frames with the bitmap hash unchanged.
  - `releaseBodies()` returns 1 and then 0, and the next show fetches its file again.
- "A release in flight across `setStack` ... leaves the new stack's frames cached" holds in the unit test. Its generation guard mutation is red.
- `use.html` and `more.html` are unchanged and correctly so, because the folder viewer does not call these APIs.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core packages/react` | scratch worktree, staged patch | now | 0, 71 files, 1594 tests |
| `npx tsc --build --force` | `/data/projects/ocelli-f301` | now | 0 |
| `npx eslint` over the six changed sources and `browser/stack.mjs` | scratch worktree | now | 0 |
| `python3 scripts/prose_check.py` | scratch worktree | now | 0 |
| `npm run build -w @ocelli/core`, then `node packages/core/browser/stack.mjs --release` | scratch worktree, wasm `pkg` and `pkg-decode` linked from f301 | now, headless Chromium, Linux | 0, the AC5 and AC6 lines quoted above |
| Same row with `drainRing()` removed from `onRelease` | scratch worktree, rebuilt | now | 0, "0 cache.released events", S1 |
| View mutations M1 to M7 | scratch worktree | now | M6, the frame conjunct, green (S2). All others red |
| Worker mutations W1 to W5 | scratch worktree | now | W2 red. W1, W3 green (S3). W4 green (S2). W5 green (S1) |
| Pool mutations P1 to P4 | scratch worktree | now | all red |
| Decode worker untagged abort mutated to `abortPort(-1)` | scratch worktree | now | 1568 passed, S4 |
| Reviewer probes, on-screen show after release and the multiframe key | scratch worktree | now | on-screen: shown, resident, 0 fetches. Multiframe: green, and red under M6 |

## Limitations

- `gate viewer-browser` was not run, by the lead's instruction. `gate --floor`, `package_check` and the wasm size gate were not run, because slice B changes no Rust.
- The React suite in the scratch worktree resolved `@ocelli/core` through the shared `node_modules`. The React package does not call the new APIs.
- `tsc` in the scratch worktree failed only because of that resolution. In the slice worktree it passed.
