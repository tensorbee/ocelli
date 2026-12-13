# S52 completion metadata, review pass 7

**Reviewed**: commit `366843265c4614c918c55541c9ad1d8d0a653e33`, tree
`df8beb30ffab51b9a40c095262fbab3e675f3461`.

**Author / reviewer**: the bundle commit names Atul Sharma as its author.
The imported implementation predates this review. The independent Codex
reviewer `/root/pass7` authored none of the reviewed implementation.

**Result**: 5 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

F-301 AC24 requires the approved Chrome stable identity, a visible and
focused page, and a cold arm that fetches each index exactly once. F-301
AC25 and F-305 AC6 must preserve an observed bound failure for reporting.
F-305 AC6 requires the one-device-pixel bound at 100 ms after the last
change. These checks used the real folds and selected production driver
functions with synthetic browser, clock and child-process responses.

## Evidence

| Command or case | Source and input | Execution | Exit and observation |
|---|---|---|---|
| `node --test tools/bench/tests/stack_view_runners_test.mjs` | Bundled HEAD, synthetic fixtures | Current Mac, Node v24.13.0 | 0, all 13 assertions passed |
| Same suite in scratch, then `--test-name-pattern='refuses a settled offset'` | Copy with overlay bound temporarily changed from 1 to 2 | Current Mac | Complete pristine copy 0, mutation 1 with `Missing expected exception`, restored selection 0 |
| Synthetic child through `runDriver('--memory', { headed: true })` | Child emitted AC25 metrics, then exited 1 | Current Mac | Probe 0, reproduced rejection and lost measurements |
| Isolated production `cine` and `cineRun` using Node `vm` | Nominal 30/s with a transient hidden state, and separate nominal cold results with zero requests | Current Mac | Probe 0, both invalid observations reached success data |
| Isolated production `overlaySkewRun` using Node `vm` | Last callback at 1000 ms, 3 device px at +100 ms, 1 at +400 ms | Current Mac | Probe 0, screenshot taken at +400 ms and settled assertion passed |
| Playwright default executable resolution, no launch | Locked installation resolved the headed default | Current Mac | Probe 0, executable named Google Chrome for Testing |
| `withinTolerance(4, 5, 0.1, 'device_pixels')` and reverse direction | Synthetic offsets through the comparison consumer | Current Mac | Probe 0, increase labelled worse, decrease better |

The initial scratch suite setup omitted `allocation.json` and failed its
registry-dependent cases. Copying the missing input gave the complete
13-test scratch pass. The controlled mutation failed specifically at the
expected boundary assertion.

## Defects

### D1, the settled screenshot is sampled too late

**Where**: `packages/core/browser/stack.mjs:1721-1728`, with the 300 ms
quiet comparator at `:951-957`.

**Trigger and result**: the driver waits 300 ms with no new `onView`, waits
another 100 ms, then takes the screenshot it labels 100 ms after the last
`onView`. A synthetic frame with three pixels of error at +100 ms and one
at +400 ms passed the driver's settled assertion.

**Contract and regression**: F-305 AC6 and the registered subject require the
bound at +100 ms. Preserve a sample timestamped relative to the last
callback, and use the later quiet window to establish that this callback
really was the last. Probe with a mock clock and an offset that crosses
the bound between +100 ms and +400 ms.

### D2, failing observations lose their measured values

**Where**: `tools/bench/src/stack_view_driver.mjs:107-125` and `:138-145`.
The overlay driver emits its reading before asserting at
`packages/core/browser/stack.mjs:1743-1747`. Worker growth follows the
same ordering at `:1543-1546`.

**Trigger and result**: a child emitted a valid AC25 machine record with
a 65,536-byte growth against a 16,384-byte bound and exited 1. The runner
kept the stderr failure but discarded the sample, including both worker
readings and the cache figures. A failing settled overlay likewise loses
its emitted detail. The operator prompt requires measured failures to be
recorded with their figures.

**Contract and regression**: a failed measurement stays failed and its
detail must reach the caller. Cover an emitted record followed by exit 1,
asserting both the failure status and preservation of the exact observed
data without admitting it as a successful benchmark figure.

### D3, cine launches the default Playwright browser

**Where**: `packages/core/browser/stack.mjs:1812` and
`tools/bench/src/stack_view_driver.mjs:168-187`.

**Trigger and result**: an equipped cine run using the current setup
launches Playwright's default headed Chromium, which resolves here to
Google Chrome for Testing. A supplied `OCELLI_F262_CHROME_VERSION` does
not affect selection or validation. Equal versions across three runs pass
the wrapper even when all three differ from the approved Chrome stable.

**Contract and regression**: F-301 design AC24 specifies Chrome stable at
the approved version for acceptance. Check the equipped path selects
Chrome stable and refuses an observed version mismatch before accepting
a figure. Keep the regular development path available with the pinned
Playwright Chromium.

### D4, transient visibility loss and lack of focus pass cine validity

**Where**: `packages/core/browser/stack.mjs:1016-1067` and
`tools/bench/src/runners/stack_view_cine_rate.mjs:40-42`.

**Trigger and result**: the cine page checks `document.hidden` only after
the timed window and never checks focus. A fake clock made the page hidden
from 2.0 to 2.1 seconds within the timed interval, then visible again.
The production function returned `hidden: false` with 300 presentations.

**Contract and regression**: AC24 requires visible and focused operation
and refuses an observation in which the page was hidden. Exercise a
hidden-to-visible transition and a blur-to-focus transition during a
nominally passing sample, then require the fold to refuse the sample.

### D5, cold cine arms have no fetch-count acceptance check

**Where**: `packages/core/browser/stack.mjs:1453-1498` and
`tools/bench/src/runners/stack_view_cine_rate.mjs:32-61`.

**Trigger and result**: a fresh view is constructed before the initial
show and prefetch, but the producer and fold collect no cold-fetch
counts. Two synthetic cold results with zero actual requests and 300
resident presentations each were accepted at 30/s. Duplicate fetches and
missing indices likewise have no refusal path. The pre-warm-up
`show(0)` and prefetch are compatible with starting with an empty cache
when counted as part of the cold path.

**Contract and regression**: the F-301 AC24 plan says a cold run is
invalid unless each view begins empty and every index is fetched exactly
once. Observe the counts across the cold setup and timed run. Exercise
both views showing the same series, where totals for an undifferentiated
URL cannot establish the count attributable to each view.

## Verified clean

The runner entry points and registry agree on subject IDs, modes and tier
C. The covered Linux refusal happens before an artefact build or browser
launch. The parser refuses absent, duplicate and wrong-mode records. Both
served module paths are inspected for the debug name section before the
driver starts. A resident miss is refused. Given valid census inputs, the
cine fold emits the lowest per-cell median, and the memory fold carries
cache use and both render-memory readings. The overlay fold preserves
signed detail and compares the largest absolute drag offset in device
pixels. The comparison consumer treats a larger offset as worse.

## Limitations and handoff

No browser, GPU, corpus or equipped timing workloads were run. The
synthetic probes demonstrate acceptance instrument behavior only. The
lead owns remediation and a fresh independent pass. The sprint gates
must run on the eventual staged tree.
