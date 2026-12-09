# F-300 slices E and F, review pass 2

Reviewer: independent agent, not the author.

Tree reviewed: staged `9fca3d8a364286a75418d7dabda2d4d2f6690126` against HEAD
a27a0849. Probes and the implementer's mutation script ran in a private
worktree under the scratchpad, since removed. The canonical index was not
touched.

**Count: 0 defects, 3 smells, 2 nitpicks.**

## Pass 1 findings

- **D1, D2 and D3 are resolved.** Each now has a test, and its mutation goes red: "D1 current before stage 2", "D2 owner check dropped", "D3 generation check dropped" and "D3 show keeps pending intents".
- **S1 is resolved.** Respawn, re-post and the named failure each have a mutation that goes red.
- **S2 is resolved.** Both READMEs now describe only `openStackDecodePool`, its options and the shipped worker, and every claim is true at this tree.
- **The `events.test.ts` allowlist** adds only `stack-workers.ts`, which listens to its own decode workers' replies, not to a second catalogue. Its scope is right.
- **N2 is resolved**, since `MAX_STACK_DECODE_WORKERS` is no longer exported.

## Smells

### S1, a frame that arrives before its `request` is dropped as stale

**Where**: `packages/core/src/stack-render.worker.ts`, `commitFrame`'s `wanted.generation !== generation` check, and `stack-workers.ts:543-562`.
**Trigger**: the `request` reaches the render worker on its global scope, and the frame arrives on a `MessageChannel` port. HTML gives every port message queue its own task source, and the event loop picks among task queues in an implementation-defined order. So causality makes the `request` arrive first in practice, but nothing guarantees it.
**Actual**: probe G1 posted the frame first and the `request` 20 ms later. The frame was refused `stale` and never drawn, while the pool's promise for that request resolves `ok: true`.
**Expected**: delivery order does not decide whether a frame draws.
**Smallest regression**: G1 as a test. Adopt a frame whose generation is newer than the port's latest known as the latest, since the frame already carries its generation, index and epoch.

### S2, `postStackFetch`'s promise never settles on `close()` or on a `refused` reply

**Where**: `stack-workers.ts:336-343` and `:354-378`.
**Trigger**: a fetch is pending, then `pool.close()` runs. Or the decode worker answers the fetch with `refused { id }`, a malformed-message reply that the listener ignores.
**Actual**: probe C1 showed the promise still pending after both.
**Expected**: every outcome settles. Settle with `aborted` on close, and map a `refused` naming the pending id.
**Smallest regression**: C1.

### S3, the N1 test does not kill the N1 mutation

The implementer's row "N1 port dropped only in the queue" stays green (exit 0, 17 passed), so 23 of the 24 mutations go red, not 24. With the mutation, the queued deletion still runs before `runFetch`'s first `ports.has` check, so the DP3 test sees no network request either way. The fix is right but unguarded. The test should assert the immediate `refused InvalidValue` reply that only the unmutated code gives.

## Nitpicks

- **N1**: each respawn sends the render worker another `connect` for the same id, and `onConnect` appends the new port without closing the dead one (probe W1: 4 connects for one view after 3 traps). The list grows by one per trap.
- **N2**: there is no respawn budget. A poison URL with N pending requests costs N traps and N fresh instances. This is bounded and is not a loop (W1: each trap fails exactly its named request, and none is re-posted after being named). F-301 must not retry a `trap` refusal automatically.

## Races checked clean

- **W1, a poison URL with three pending requests across two views**: 3 traps, 3 respawns, every promise settled `trap`, and only the newest request's view was told `failed`.
- **W2, a disconnect between the trap and its handling**: the disconnected view resolves `aborted` and is not reconnected. The other view resolves `trap`.
- **W3, an unnamed trap**: it fails every pending request with no re-post. A stray second trap from the old worker is ignored, and a trap after `close()` spawns nothing.
- **A re-posted request** to a respawned worker re-fetches its body, because the new worker holds no stage.
- **The full core suite** passes (1,408 tests), and `tsc --noEmit` on `packages/core` is clean.

Not exercised: real browser message ordering, browser rows, wasm builds, gates.
