# S52 completion metadata, review pass 8

**Reviewed**: working diff on bundled commit
`366843265c4614c918c55541c9ad1d8d0a653e33`, base tree
`df8beb30ffab51b9a40c095262fbab3e675f3461`.
Tracked diff SHA-256
`49024dc86ac68d0fddca1c6d59ddf488c204732bf11c62a0f10a02c8cfadc3b6`
from `git diff --binary`. Reviewed `packages/core/browser/stack.mjs`,
`docs/lld/benchmarks.md`, `tools/bench/src/stack_view_driver.mjs`, the
three stack runner modules and `tools/bench/tests/stack_view_runners_test.mjs`.

**Author / reviewer**: Codex lead `/root` repaired pass 7. Independent
Codex agent `/root/pass7` reviewed the repairs and authored none of them.

**Result**: 3 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

Replayed all five pass 7 triggers through the repaired source. The
overlay probes also varied timer delivery, asynchronous screencast
delivery and completion of the final viewport change. Test doubles
exercised the production functions without launching a browser.

## Evidence

| Command or case | Source and input | Exit and observation |
|---|---|---|
| `node --test tools/bench/tests/stack_view_runners_test.mjs` | Working diff, current Mac Node v24.13.0 | 0, all 16 tests passed |
| Node VM replays of browser launch, `cine`, `cineRun`, `quiet` and `overlaySkewRun` | Repaired source and synthetic requests, callbacks, clocks and pixels | 0, all expected observations reproduced |
| `node --test --test-name-pattern='worker memory refuses'` | Scratch copy, growth bound temporarily increased by one byte | 1, `Missing expected exception` |
| Same selection with the scratch mutation restored | Repaired memory fold | 0 |
| `git diff --check` | Working diff | 0 |

## Defects

### D1, a missed capture deadline still permits a settled pass

**Where**: `packages/core/browser/stack.mjs:955-962,1757-1761` and
`tools/bench/src/runners/stack_view_overlay_skew.mjs:31-43`.

**Trigger and result**: the +100 ms page timer wakes another 300 ms
late. The driver records a capture request at +400 ms, then accepts and
folds 1 device px. With on-time delivery the same synthetic visual trace
shows 3 px at +100 ms and fails. Comparing the callback after a quiet
period prevents attribution to a superseded callback, but no branch
rejects an observation that missed its capture deadline.

**Contract and regression**: F-305 AC6 requires the one-pixel bound at
+100 ms. Replay an on-time passing sample, a late callback that
invalidates a sample, and a delayed timer with an otherwise passing
screenshot. An invalid recording must retain the timing and refuse
acceptance.

### D2, the last asynchronous drag frame is excluded

**Where**: `packages/core/browser/stack.mjs:1753-1764`.

**Trigger and result**: the final `setDisplay` returns and its worker
render delivers a screencast frame 10 ms later. A synthetic earlier frame
has 1 px of lead and the final drag-caused frame has 8 px. The figure
reports 1 px of lead and one measured frame because `dragEnd` was sampled
before the final frame arrived.

**Contract and regression**: the registered subject in
`tools/bench/subjects.json` counts captured frames from before the drag
through +100 ms after the last callback. Exercise a final asynchronous
frame delivered before the capture deadline and count its offset.

### D3, a missing post-drag callback hangs the measurement

**Where**: `packages/core/browser/stack.mjs:955-962` and `:1755-1757`.

**Trigger and result**: the final `setDisplay` never causes an `onView`.
The previous callback is earlier than `lastSet`, so the driver polls
forever and never emits a refusal. The VM reached its own +1000 ms
watchdog without any overlay record.

**Contract and regression**: absence of the final change is a refused or
failed AC6 observation, so the benchmark must finish and report it. Use
a bounded observation window with a synthetic stalled render or missing
callback, preserving any available drag observations.

## Verified clean

- The approved Chrome stable channel launches headed and checks the
  approved version before measuring. A mismatched version refuses and
  shuts down. The headless path still uses the pinned default.
- Transient hidden and blur events each set a persistent validity flag
  even if the page is visible and focused again before the next sampled
  animation frame. The fold refuses the observation.
- The cold split and mixed arms assign separate request identities to
  each view. The production census and fold accepted exact counts and
  refused a preexisting request, a missing index and a duplicate index.
  The served synthetic cine URLs are marked `no-store`.
- A failing child keeps its emitted machine record in the rejection.
  The memory fold independently rejects excess growth, and the boundary
  mutation proved the test can detect a one-byte relaxation.
- With an on-time timer, the overlay now requests capture at +100 ms.
  A callback arriving during the later confirmation window invalidates
  the earlier sample.

## Limitations and handoff

No real browser, GPU, corpus run or equipped performance measurement
was performed in this review. The lead owns remediation and the next
review request. No index or implementation files were edited by the
reviewer.
