# F-305 review, implementation, pass 1

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-305-claude`) against base `7e004f58` (F-301, reviewed clean at pass 7), staged tree `19752fb9bb9ff915984c967898fabed80debb850`, 19 files. The whole story was in scope, plus the F-301 display flight fix it carries. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `7e004f58`, which gave the same tree hash. That worktree is removed. The F-305 index was not touched (its tree hash is unchanged after the pass), and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-305 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the F-301 review records.
**Result**: 2 defects, 2 smells, 2 nitpicks

## Acceptance challenged

- **AC1 to AC3 and the spacing case, by hand.** The camera maps canvas to image as `(m0 x + m4 y + m12, m1 x + m5 y + m13)`. Its 2 by 2 inverse is `[m5, -m4; -m1, m0] / det`, so `a = m5 / det`, `b = -m1 / det`, `c = -m4 / det`, `d = m0 / det`, and `(e, f) = -(A t)`, which is what `cameraAffine` writes. The quarter turn camera `m1 = -1/25`, `m4 = 1/25`, `m13 = 5` gives `det = 1/625`, `a 0, b 25, c -25, d 0, e 125, f 0`, and image `(4, 2)` goes to `(75, 100)`. That agrees with `viewport.md` step 3, `(dx, dy)` to `(-dy, dx)` clockwise on y-down. Pixel Spacing `2\1` on a 4 by 2 image is 4 by 4 mm in 200 by 100 CSS, 25 per mm, so `a 25` (1 mm columns), `d 50` (2 mm rows) and `e 50` from the letterbox. Image `(0.5, 0.5)` goes to `(62.5, 25)`, the C.7.6.2.1.1 pixel centre. `scale = hypot(a, b)` is the image x step, which the doc names correctly, and differs from the y step under non-square spacing as it should. The stack view exposes no rotation, so AC2 is exercised only through hand-built cameras, which is what the plan asks.
- **AC5 and AC9 in Chromium.** `stack.mjs --overlay` at ratio 1, 1.25 and 2: every overlay edge inside the canvas within one device pixel of the lit box, AC9 480 cell edges at offset 0 at each ratio, AC8 pointer and wheel rows as specified.
- **Re-entrancy not tested by the author: a listener that calls `clear()`.** Red, D1.
- **A display wanted during a recovery's bind.** Contradicts the new LLD sentence, D2.
- **The implementer's "unreachable" reset in `unmount`.** It is reachable. See S2 and the lifecycle table.

## The display flight fix, against F-301 pass 7's lifecycle

States as pass 7 names them: M mounting, B bound, T trapped, R recovering, F failed, D destroyed, G gap. Evidence letters: T an existing test, P a probe of this pass, M a mutation of this pass, R reading.

| Event | M | B | T | R | F | D |
|-------|---|---|---|---|---|---|
| `setDisplay` flush | flight waits on `mounted`, a second is held (R) | one in flight, later ones held, latest wins (T, M7 and M9 red) | `flushDisplay` returns on `trapped`, nothing held (T) | a flush in the bind posts to the new worker, then the replay posts the same value again after the stack (P3, D2) | `worker` null, nothing posted (P5) | rAF cancelled, settle lands, nothing posted (T) |
| `show` | forced post waits on `mounted` behind the first (R) | posts the pending display past the flight (T, M8 red) | recovery replays `wanted` (T) | no second recovery (R) | refused by name, no display posted (P5) | refused `destroyed` (T) |
| trap reply | bind rejected, `failMount`, flight lands on `!ok` (R) | settles the flight, pending dropped because `trapped`, replay later carries `wanted` (T) | n/a | late traps settle only old waiters (R) | no listener (R) | no listener (T) |
| `destroy` | flight lands, posts nothing (R) | flight and pending dropped, no `error` dispatched (T) | same (R) | replacement terminated, flight forgotten (R) | idempotent (R) | no-op (T) |
| failed mount | flight lands through `!ok`, pending posts nothing, `show` refused, no hang (P5) | n/a | n/a | `failMount` on the new worker, flight forgotten (R) | n/a | n/a |
| pool close | no interaction with display flights (R) | same | same | same | same | same |
| recovery replay | n/a | n/a | replay is one batch when the ended worker's settle lands first (T) | when `runShow`'s continuation reaches `unmount` before the old flight's `catch`, the `unmount` reset is what stops a second post. Without it the new worker receives `[5, 5]` (P1 under the mutation, S2) | n/a | n/a |

The ordering in the last row is the microtask order of the trap's settle loop. The waiters are settled in insertion order. When the show's `presented` waiter was registered before the display's, `runShow` resumes at depth 2 ahead of the display's `.then().catch()` handler, so `recover` runs `unmount` before the old flight lands. P1 sets that up with `show(5)` first, then `setDisplay` zoom 2 (in flight) and zoom 5 (pending), then a trap.

## Defects

### D1. A listener that calls `clear()` leaves later listeners on a stale map

- **Severity**: Defect.
- **Where**: `packages/core/src/stack-view.ts:593-607`, `publishMap`.
- **Trigger**: two `onView` listeners, the first calls `view.clear()` when it receives a non-null map. Show a frame.
- **Expected**: every listener's last call is null, matching `pixelMap()`, as `public-api.md` says `onView` fires "with null once when the map drops".
- **Actual**: the inner `publishMap(null)` runs both listeners with null, then the outer loop resumes and calls the second listener with the old map. P2 prints `first [1, null] second [null, 1] pixelMap null`. The second listener ends holding generation 1 for a blanked canvas, and saw the two calls in reverse order.
- **Contract**: AC7's "holding a stale map after clear" rejected implementation, and the LLD sentence above. `useStackPixelMap` is not affected because it reads `pixelMap()`, but an `onView` consumer that uses the argument, as the README examples do, is.
- **Smallest regression**: P2 in `p1probes.test.ts`. A fix stops the outer loop once `map !== next`, the same way it already stops on `destroyed`.

### D2. Two sentences about the held display are false

- **Severity**: Defect (a false claim in an LLD).
- **Where**: `docs/lld/public-api.md:789-795`, and the same claim in the `displayFlight` comment at `packages/core/src/stack-view.ts:499-507`.
- **Trigger 1**: "posted when that reply or its trap or destroy settle arrives". On a trap or destroy settle, `landDisplay` calls `flushDisplay`, which returns on `trapped` or `destroyed`, so the held display is not posted then. It is replayed by `recover` or dropped.
- **Trigger 2**: "the recovery's replay is the one display the new worker receives". P3: trap, then `show(2)` and a `setDisplay` zoom 7 in the same task. The rAF flush runs while the new worker binds, with `trapped` already false, and posts 7. `recover` then resets `sent` to the initial display and holds a replay, which is posted after the first reply. The new worker receives `bind, display 7, stack, display 7`.
- **Expected**: prose that matches the code. The duplicate is harmless and predates this story, so narrowing the sentences is enough, for example that the held display is dropped on a trap or destroy and the recovery replays the newest display, and that a batch the ended worker never answered is not posted to the new one (which is what the `unmount` reset does guarantee, P1).
- **Smallest regression**: P3 for the sentence, P1 for the narrowed one.

## Smells

### S1. `className` on the outer `div` cannot position it

- **Severity**: Smell.
- **Where**: `packages/react/src/OcelliStackView.tsx:46` and `:111`, `style={OUTER}` with `position: relative` inline on the element that takes `className`.
- **Mechanism**: an inline style beats any non-`!important` class rule, so a `className` that positions the view is silently overridden. The target's element is `<div ref={el} className="absolute inset-0" />` inside a `relative` wrapper (`dicom-tools` `viewer/StackViewport.tsx:536`), so F-307's natural port is `<OcelliStackView className="absolute inset-0" ...>`. Under F-301 that worked. Under F-305 the outer becomes a static-sized `relative` block whose only children are absolute, so its height is 0, the canvas measures 0 and the view draws at 1 CSS pixel.
- **Evidence**: a Chromium page with those Tailwind rules. F-301's layout measures `400 x 320`. F-305's outer and host measure `400 x 0`.
- **Contract**: the plan's consumer map names the target's editors as the consumer, and the target's layering as the model. The LLD documents `position: relative`, so this is not a false claim, but it is a defect waiting in F-307.
- **Smallest regression**: a test that a `className` carrying `position: absolute` keeps the outer absolute, or a documented and tested rule that `className` must not position the element. Any fix that lets the class position the outer while it remains a containing block will do.

### S2. Two load-bearing lines that no test pins

- **Severity**: Smell.
- **Where**: `packages/core/src/stack-view.ts:760-761` (`displayFlight = 0` and `displayPending = false` in `unmount`) and `:636` (`blanking = false` on `cleared`).
- **Mechanism**: deleting either leaves all 84 `stack-view.test.ts` tests green (M6 for `:636`, the unmount mutation for `:760-761`), but each changes behaviour.
  - Without the `unmount` reset, P1 sends `[5, 5]` to the replacement worker instead of `[5]`. The implementer recorded this as a surviving mutation kept defensively. It is reachable, by the ordering in the lifecycle section, and it is what makes the narrowed D2 sentence true.
  - Without the `cleared` reset, P4 (`clear()`, the render worker answers `cleared`, the decode workers have not answered `release`, then `setStack` and `show(0)`) never publishes the drawn frame's map. `onView` stays at `[null]` and `pixelMap()` null with a frame on screen, until some later change. A busy decode pool makes that window real.
- **Smallest regression**: P1 and P4 as tests. Each goes red under its mutation, verified this pass.

## Nitpicks

- **N1**, `packages/core/src/stack-view.ts:599` and `:1303`. The `viewListeners.has` check (unsubscribe during a dispatch) and the per-call wrapper in `onView` (the same function subscribed twice is two subscriptions) both survive deletion (M10, M13). The second is a claim in `public-api.md`. One test each would pin them.
- **N2**, `packages/core/browser/stack.mjs` `overlaySkewRun`. The settled half is measured 100 ms after the last `onView` once 300 ms pass quietly, as the implementation notes amend, so the instrument has no bound on how long after the last `setDisplay` the map settles. It printed 102 ms here. The backlog the flight fix removed is pinned only by the unit tests (M9 red), and a printed ceiling would make the browser row catch its return.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core/src/stack-view.test.ts packages/core/src/index.test.ts packages/react` after `npm run build -w @ocelli/core` | private worktree, staged tree `19752fb9` | now | 0, 6 files, 115 tests |
| `npx tsc --build --force` | F-305 worktree | now | 0 |
| `npx eslint` over `stack-view.ts` and test, `index.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py`, `python3 scripts/bench_check.py` | same | now | 0, 0 |
| `node packages/core/browser/stack.mjs --overlay` | F-305 worktree, `dist` holding the staged `stack-view.ts` | now, headless Chromium, Linux | 0. AC5 at 1, 1.25 and 2 within one device px, AC8 as specified, AC9 offset 0 |
| `node packages/core/browser/stack.mjs --overlay-skew` | same | now, development observation only | 0. Drag 38 frames, 26 over one device px, largest 26.00. Settled offset 0.00, last `onView` 102 ms after the last `setDisplay` |
| Mutations M1 to M16 | private worktree | now | Red: M1 swap `b` and `c`, M2 half pixel, M3 `sameAffine` false, M4 no blanking guard, M7 no pending post, M8 unforced show flush, M9 no hold, M12 extent ignores facts, M14 layer pointer `auto`, M15 layer before host, M16 no determinant check. Green: M5 and M11 (each covers the other), M6 (S2), M10 and M13 (N1). Unmount reset removed: green (S2) |
| Probes P1 to P5 | private worktree | now | P1 pass (`[5]`), and `[5, 5]` with the unmount reset removed. P2 fails (D1). P3 passes and prints `[7, 7]` (D2). P4 passes, and fails with the `cleared` reset removed. P5 passes |
| Layout probe, Tailwind `absolute inset-0` under inline `position: relative` | Chromium from `tools/oracle` | now | F-301 `400 x 320`, F-305 `400 x 0` (S1) |

The probes are kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-305-p1/p1probes.test.ts` (P1, P2, P3, P5, appended to `stack-view.test.ts`). P4 is written out in S2.

Not run: `gate viewer-browser` and `gate viewer-browser-hosted`, on the lead's instruction. `stack.mjs` with no flag and its other F-301 modes, since the flight fix is covered by the unit tests and the two F-305 modes. No Rust changed.

## Verified clean

- **Boundary**: no pixel crosses. The map is six numbers from the 96-byte readback and two from the facts. No `wasm-bindgen`, no `unsafe`, no `as` cast, no new worker message.
- **The map never runs ahead of a reply**: AC4's held-display test, and M4 and M12.
- **A listener that throws** is reported through `reportError` and the rest run (T). **A listener that destroys the view** stops the rest and the show settles `refused` (T). Nothing dispatches after `destroy`: `publishMap` returns on `destroyed`, listeners are cleared, `onView` after destroy subscribes nothing (T).
- **React**: the layer follows the host in document order, both `position: absolute; inset: 0`, so it paints above the canvas without a `z-index`. The layer is `pointer-events: none` and a child with `auto` takes its own click (T, M14, M15, and AC8 in Chromium). `useStackPixelMap` unsubscribes on unmount and on a new view (T), and reads `pixelMap()`, which does not throw after `destroy`.
- **Docs**: `README.md`, `use.html` and `more.html` sentences checked against the tree. The only false sentences found are D2's.
