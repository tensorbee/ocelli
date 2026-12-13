# F-300 slices E and F, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: staged `c4b9b9b0da4fd8aa70ff9bcc1fd686a3530da1f1` against HEAD
a27a0849. Probes and mutations ran in a private worktree under the
scratchpad with its own cargo target, since removed. The canonical index was
not touched.

**Count: 3 defects, 2 smells, 3 nitpicks.**

## Defects

### D1, a refused stage 2 leaves the frame current, and the next batch publishes it

**Where**: `packages/core/src/stack-render.worker.ts:500-521`, `:600-607`, `:623-626`.
**Trigger**: frame A (window 40/400) presents. Frame B carries a VOI LUT wire and `accept_voi_lut(enable 1)` answers 0. B replies `presented ok:false code voi-lut`. The caller then sends a Pan.
**Expected**: B is never drawn without its table, and the canvas keeps A.
**Actual**: `current = shown` is set at :501, before the accept and before `presentFrame`. The Pan runs as B's aspect transaction and calls `publishCpuCanvas` (probe RP1: batch names index 1, content 0xbb, publishes 1 to 2). The session dropped any table at the commit, so B is drawn through A's window. A resize does the same through `onResize`. The same holds when `presentFrame` refuses.
**Contract**: the AC10 rule that a frame is drawn only through its own stage 2, and CLAUDE.md's quietly wrong pixel.
**Smallest regression**: in `stack-render.worker.test.ts`, refuse `enable 1` for B, send a Pan, and assert no publish and no aspect batch naming B. The fix sets `current` only after `presentFrame` succeeds, or clears it on any refusal after the commit.

### D2, `decode` decodes whatever is staged, including another view's body

**Where**: `stack-decode.worker.ts:616-632` through `decodeAndPost` :373-378.
**Trigger**: port 2 `stage`s instance 2.25.4. Port 1 `fetch`es URL_A, which restages 2.25.9. Port 2 then sends `decode` frame 0.
**Expected**: a refusal, because port 2's body is gone.
**Actual**: `decoded ok:true`, and 2.25.9's frame is posted on port 2 at port 2's index (probe DP1). View B commits another view's instance under its own stack position.
**Contract**: the header's port scoping ("one view never commits another view's frame"), D-36, scope item 12.
**Smallest regression**: the DP1 sequence. Refuse `decode` with `not-staged` unless the requesting port staged the current body (a stage generation in the message, or `served` set at stage only).

### D3, departure 4's Scroll lets a late older frame draw over the newer one

**Where**: `stack-render.worker.ts:357-367`, `:488`.
**Trigger**: frame 2 presents, then frame 1 arrives on the same epoch, for example from the other pool worker.
**Expected**: per F-301's plan (`.claude/plans/F-301-design.md:206`, `:280`, AC4), "the session's epoch and index rule refuses its late frame".
**Actual**: the worker Scrolls the selection to whatever index arrives, so `commit_cached_frame`'s index check always passes and frame 1 presents last (probe RP2). Same-port abort is per decode worker, so nothing upstream stops it.
**Smallest regression**: RP2. Select from a caller `show` intent and drop a frame whose index is not the selected one, or record this as an open F-301 assumption.

## Smells

- **S1, AC16 "a respawned decode worker draws again" has no code and no owner.** `stack-workers.ts:137-140` and `:372-402` keep a trapped worker in `workers` and keep routing to it. Nothing listens for `trap` at this tree. F-301's plan respawns the render worker only. The test proves only that a hand-made port draws. Departure 3 is not acceptable until a story owns pool respawn or reporting. Today the pool silently loses capacity. A trap also gives a queued fetch from another port no `fetched` reply (probe DP4).
- **S2, both READMEs describe a surface the package does not export.** `packages/core/README.md` says a frame is loaded by `{ url, frame }`, that each view draws through its own render worker, and that `readFrameFacts` reads a decoded frame's record. The root README adds "The package guide shows how". At this tree the only public call is `openStackDecodePool`. `postStackFetch`, `startStackRenderWorker` and `connectStackRenderWorker` are internal, so a reader can do none of it. The docs should be scoped to what is public, or the sentence should say F-301 delivers it.

## Nitpicks

- **N1**: a `fetch` posted after `disconnect` of the same port passes `portOf` (:565), because the deletion is queued. It makes the network request, replies `decode`, and leaves a body whose `served` names a dead port, so other ports' tagged releases never free it (probe DP3).
- **N2**: `MAX_STACK_DECODE_WORKERS` is public but not in the plan's public listing. `docs/lld/public-api.md` names none of the four exports yet, which falls to complete-feature.
- **N3**: departure 5, Fit plus the file window on every commit, show and resize, discards a user's zoom and window on scroll. That is acceptable only until F-301's window-owner flag (`F-301-design.md:210`), so the progress note should record it.

## Departures judged

1 is right, since `cargo test --workspace` now runs the typegen. 2 is harmless. 3 is wrong (S1). 4 is wrong (D3). 5 is interim (N3). 6 is fine.

## Verified clean

- Typegen: moving SERIES to 64 in `facts_record.rs` and content to 56 in `facts.generated.ts` each turned the typegen red. Reading `windowSource` at `windowIndex`, and `series` at `content`, each turned `frame-facts.test` red. All were restored.
- Port scoping: posting on every port turned AC11, AC21 and AC23 red. A tagged release that ignores `served` turned AC23 red.
- Fetch: disconnect mid-fetch replies `aborted`, and the other port's queued fetch draws (DP2). An HTML 200 behind a redirect refuses `not-part10` (DP7). The scheme allowlist applies on both sides. The cap holds both declared and mid-stream. No fetch runs on the main thread, and samples go only on worker ports (D3).
- The suites ran green: 75 focused tests, and 1,416 tests over `packages/core/src`.

Not exercised: browser rows, wasm builds, gates.
