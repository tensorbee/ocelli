# F-305 review, implementation, pass 2

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-305-claude`) against base `7e004f58` (F-301, reviewed clean at pass 7), staged tree `b9e68f02a88d3c5fd70296c813b845f1c6be8e28`, 19 files. The whole story was in scope, plus the F-301 display flight fix it carries. Probes and mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `7e004f58`, which gave the same tree hash. That worktree is removed. The F-305 index was not touched (its tree hash is unchanged after the pass), and the canonical checkout was neither read nor written.
**Author / reviewer**: author is the F-305 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the earlier review records.
**Result**: 0 defects, 0 smells, 3 nitpicks

## Pass 1 findings, rechecked

| Finding | Fix in the tree | Executed check |
|---------|-----------------|----------------|
| D1, a listener's `clear()` left later listeners on a stale map | `publishMap` returns once `map !== next` (`stack-view.ts:601`) | test "D1: a listener that calls clear()" passes, and goes red with the `map !== next` stop removed |
| D2, two false sentences about the held display | `public-api.md:789-798` and the `displayFlight` comment at `stack-view.ts:507-517` now say a trap or destroy settle posts nothing, the recovery replays the newest display, and a display set during the new bind is posted as well as the replay | probe Q1 below prints the new worker's order `bind, display 7, stack, display 7`, which is what the sentence says. Probe Q5 and the tests "a trap with a batch pending" and P1 confirm the replay is the newest value once |
| S1, an inline `position` overrode the caller's `className` | outer `div` carries `className` only, an inner `position: relative` box at 100% holds host and layer | jsdom and Chromium checks below |
| S2, two unpinned lines | tests P1 and P4 | P1 red with the `unmount` flight reset removed, P4 red with the `cleared` blanking reset removed |
| N1, two unpinned guards | test "N1: a listener removed during a delivery" | red with the `viewListeners.has` check removed, and red with the per-call wrapper removed |

## The operator's reversal: no deferral remains

`onView` delivery is synchronous. `takeReadback` runs from `onMessage` before `waiters.get(data.id)` settles anything, and `publishMap` calls each listener directly. A grep of the staged code, tests, browser driver and docs for a deferral (`defer`, an animation frame used for delivery, a fake `requestAnimationFrame` for `onView`) finds none. The only `requestAnimationFrame` left in `stack-view.ts` is F-301's display flush in `scheduleFlush`. Mutating the listener call to `queueMicrotask(() => listener(next))` turns six tests red, the sync test "delivers each changed readback as it arrives, synchronously" among them, so a reintroduced deferral is caught.

The docs describe the synchronous behaviour. `public-api.md:858-862` says the call is synchronous from the reply's handler, before any waiter settles. The skew paragraph at `public-api.md:893-910` gives the figures as Linux development numbers, headless Chromium at ratio 2, says "These are development numbers, not a bound" and "The figure on the equipped Mac is still owed". The plan's implementation notes say the same. `packages/core/README.md` says the overlay "can trail the drawn image by a few frames" and claims no bound. No document states the drag figure as a bound.

## The display flight fix, against F-301 pass 7's lifecycle

States as pass 7 names them: M mounting, B bound, T trapped, R recovering, F failed, D destroyed, G gap. Evidence: T an existing test, P a probe of this pass, M a mutation of this pass, R reading. Only the cells the flight fix touches are listed.

| Event | M | B | T | R | F | D | G |
|-------|---|---|---|---|---|---|---|
| `setDisplay` flush | flight waits on `mounted`, a second is held (R) | one in flight, later ones held, latest wins (T, M "hold removed" red in 5 tests) | `flushDisplay` returns on `trapped` (T) | a flush during the new bind posts to it, the replay follows past the stack, `bind, display 7, stack, display 7` (P Q1), as the LLD says | `worker` null, nothing posted (T, pass 1 P5) | rAF cancelled, nothing posted (T) | a flight lands through `!ok`, `failMount` runs `unmount`, nothing posted (R) |
| `show` | forced post waits on `mounted` (R) | posts the pending display past the flight (T, M "show unforced" red) | recovery replays `wanted` (T) | forced post of a held value then a trap: the new worker gets the newest once (P Q5) | refused by name (T) | refused `destroyed` (T) | refused (R) |
| display reply | n/a | accepted, held value posted. Refused, held value posted, lone refusal not re-posted (T). Held value equal to the accepted one posts nothing after a refusal (P Q6) and is posted back after an acceptance (P Q7) | n/a | n/a | n/a | n/a | n/a |
| trap reply | bind rejected, `failMount`, which runs `unmount` and resets the flight (R) | flight settled, held value dropped, replay carries `wanted` (T) | late traps settle only old waiters (R) | the ended worker's settle posts nothing to the new one (T, P1, M red) | no listener (R) | no listener (T) | n/a |
| `destroy` | flight lands, posts nothing (R) | flight and held value dropped, no `error` (T) | same (R) | replacement terminated (R) | idempotent (R) | no-op (T) | (R) |
| recovery replay | n/a | n/a | one batch (T) | `unmount` reset is what keeps the old flight from posting `[5, 5]` (T P1, M red) | n/a | n/a | n/a |

Removing `landDisplay(flight)` from the `!ok || destroyed` branch (`stack-view.ts:1116`) leaves every test green. It is an equivalent mutant: every path that resolves `mounted` false either sets `destroyed` or reaches `unmount` (through `failMount`, or through `recover` when the worker was replaced), and `unmount` already zeroes `displayFlight`. Recorded as N3, not a finding against behaviour.

## Acceptance challenged

- **A listener that calls `show()` from `onView`** (Q8, not tested by the author). The forced display flush runs re-entrantly inside the message handler. The listener's last call agrees with `pixelMap()` (generations `[2, 3]`, final 3).
- **A held display equal to the accepted one** (Q6, Q7). Refused flight: nothing more posted, correct since the worker holds that value. Accepted flight: the old value is posted back, correct since the worker now holds the newer one.
- **AC7 layout with a positioning class, jsdom.** With `.absolute`, `.inset-0` and `.relative` rules in a stylesheet and `className="absolute inset-0"` inside a `relative` parent, the outer element has no `style` attribute, computes `position: absolute` and `top: 0px`, and contains the host. With a plain `className="viewer"` (`height: 320px; width: 400px`), the outer computes `position: static`, height `320px`, no inline style. Box style `position: relative; width: 100%; height: 100%`, host `width: 100%; height: 100%`, layer `position: absolute; inset: 0px; pointer-events: none` in both.
- **The same tree in Chromium**, the rendered markup reproduced with an F-301 style canvas (`display: block`, 100% by 100%). `absolute inset-0` in a 400 by 320 relative parent, a plain `.viewer` class at 400 by 320, and a plain class as a `flex: 1` item of a 320 high column: outer, host, canvas and layer all measure `400x320` at `0,0` in every case.

## Nitpicks

- **N1**, `tools/bench/subjects.json:389`. The note still says "The lead during the drag is recorded". The signed re-measure showed the overlay mostly lags, the plan's AC6 says "The lag during the drag is recorded", and the row's own definition reports both. "The offset during the drag, lead and lag, is recorded" would match.
- **N2**, `docs/lld/public-api.md:908`. The LLD gives the two immediate-delivery runs under load at "a load average of 5.5 to 5.7". The plan's implementation notes (`F-305-design.md:291`) put them "under the same load" as the deferral runs, 3 to 5.5. The two records should give one figure. Which is right is not checkable from the tree.
- **N3**, `packages/core/src/stack-view.ts:1116`. The `landDisplay(flight)` on the `!ok || destroyed` branch is an equivalent mutant, see the lifecycle section. Harmless and defensive. The tests N1 and P4 also keep `animationFrame()` calls left from the deferral, which do nothing now. The sync test pins immediate delivery, so neither hides a regression.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npm run build -w @ocelli/core`, then `NODE_OPTIONS=--unhandled-rejections=strict npx vitest run packages/core/src/stack-view.test.ts packages/core/src/index.test.ts packages/react` | F-305 worktree, staged tree `b9e68f02`, no unstaged change in the 19 files | now | 0, 6 files, 123 tests |
| `npx tsc --build --force` | same | now | 0 |
| `npx eslint` over `stack-view.ts` and its test, `index.ts`, `browser/stack.mjs`, `packages/react/src` | same | now | 0 |
| `python3 scripts/prose_check.py`, `python3 scripts/bench_check.py` | same | now | 0, 0 |
| `node packages/core/browser/stack.mjs --overlay` | same, `dist` from the build above | now, headless Chromium, Linux | 0. AC5 overlay within one device px of the lit box at 1, 1.25 and 2, AC8 rows as specified, AC9 480 cell edges at offset 0 |
| `node packages/core/browser/stack.mjs --overlay-skew` | same, load average 2.7 | now, development observation only | 0. 36 captured frames, 24 over one device px, 7 ahead, largest lead 2.00, largest lag 26.00. Last `onView` 85.0 ms after the last `setDisplay`, settled offset 0.00. Inside the LLD's recorded range |
| Mutations, `stack-view.ts` | private worktree | now | Red: `map !== next` stop removed (D1 test), `unmount` flight reset removed (P1), `cleared` blanking reset removed (P4), `viewListeners.has` removed (N1 test), per-call wrapper removed (N1 test), flight hold removed (5 tests), show flush unforced (1), listener call deferred to a microtask (6), `landDisplay` on the reply removed (5), `blanking = true` on clear removed (1). Green: `landDisplay` on the `!ok` mount branch (N3). Restored |
| Probes Q1, Q5 to Q8 | private worktree, appended to `stack-view.test.ts` | now | 5 passed. Q1 `bind, display 7, stack, display 7`, Q5 `[5]`, Q6 `[2]`, Q7 `[2, 1]`, Q8 `[2, 3]` |
| jsdom layout, two `className` values | private worktree, appended to `OcelliStackView.test.tsx` | now | 2 passed, values above |
| Chromium layout, three parents | Playwright from `tools/oracle` | now | `400x320` for outer, host, canvas and layer in all three |

The probe file is kept at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-305-p2/probes-applied.test.ts`, and the layout driver at `/tmp/claude-1000/-data-projects-ocelli/62f3cfa5-c3c2-4535-85f0-77eb8caeaff9/scratchpad/review-F-305-p2/layout.mjs`.

Not run: `gate viewer-browser` and `gate viewer-browser-hosted`, on the lead's instruction. `stack.mjs` with no flag and its other F-301 modes, since the flight fix is covered by the unit tests, the probes and the two F-305 modes. The real component in Chromium, since the Chromium check used the rendered markup rather than mounting React. No Rust changed.

## Verified clean

- **Boundary**: no pixel crosses. The map is six numbers from the 96-byte readback and two from the facts. No `wasm-bindgen`, no `unsafe`, no `as` cast, no new worker message.
- **Pass 1's clean list still holds**: the map never runs ahead of a reply (AC4 tests), a throwing listener is reported and the rest run, a destroying listener stops the rest, nothing dispatches after `destroy`, the layer follows the host in document order with `pointer-events: none`, `useStackPixelMap` moves and drops its subscription.
- **Docs**: `README.md`, `packages/core/README.md`, `packages/react/README.md`, `use.html`, `more.html`, `public-api.md` and `viewport.md` read against the tree. No sentence describes a deferred delivery, and no skew figure is stated as a bound.
