# S52 completion metadata, review pass 9

**Reviewed**: working diff on bundled commit
`366843265c4614c918c55541c9ad1d8d0a653e33`, base tree
`df8beb30ffab51b9a40c095262fbab3e675f3461`.
Tracked diff SHA-256
`68267a7986da51a47dba3d5813b05e609362c5586d369df561e3d2f0365316fe`
from `git diff --binary`. The delta from pass 8 covers the overlay driver,
fold, tests and timing description in `docs/lld/benchmarks.md`.

**Author / reviewer**: the Codex lead `/root` repaired the prior findings.
Independent Codex reviewer `/root/pass7` authored none of the repairs.

**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

Replayed the pass 8 F-305 AC6 clock, screencast and lost-callback cases
through the repaired production `quiet`, `overlaySkewRun` and
`foldOverlaySkew`. Used the overlay's synthetic visual trace with 3
device px at the deadline and 1 device px late to distinguish a missed
deadline from a valid aligned image. Also checked a boundary instant
and a callback that supersedes a sample during its confirmation window.

## Evidence

| Command or case | Source and input | Exit and observation |
|---|---|---|
| `node --test tools/bench/tests/stack_view_runners_test.mjs` | Working diff, Mac Node v24.13.0 | 0, all 17 tests passed |
| Node VM replays of the production overlay driver and real fold | Synthetic timer, callback, screencast and screenshot | 0, each expected acceptance or refusal observed |
| Node VM replays of browser selection, transient focus and visibility, and cold fetch accounting | Synthetic observations from the pass 8 challenge | 0, all previous expectations reproduced |
| `node --test --test-name-pattern='missed sampling deadline'` | Scratch copy, deadline window temporarily widened from 1 frame to 100 frames | 1, `Missing expected exception` |
| Same selection after restoring the scratch copy | Repaired fold | 0 |
| `git diff --check` | Working diff | 0 |

## Verified clean

- At a +100 ms capture request, the 3 px settled observation still
  fails the one-device-pixel assertion. At +400 ms the 1 px settled
  observation is retained but refused by the fold. An aligned sample
  at 116.66 ms is admitted, and exactly a 60 Hz frame late is refused.
- The final asynchronous drag frame at 10 ms after the last display
  request is counted. The reported lead rises from 1 to 8 px and the
  captured count from one to two in the synthetic trace.
- With no callback after the last display request, the 30-second
  observation deadline produces the named AC6 error. The fake-clock
  replay reaches the production refusal before its independent watchdog.
- A callback after the +100 ms request but inside the confirmation
  window makes that screenshot ineligible. The previous fixes for
  browser identity, transient visibility and focus, cold-fetch counts
  and preservation of failed observations still pass their replay or
  runner tests.

## Limitations and handoff

No browser, GPU, corpus or equipped performance workload was run in
this pass. The synthetic probe checks the page-clock deadline for the
capture request. It supplies no compositor frame timestamp or AC6
measurement for this Mac. The independent implementation review is
clean for the stated diff.
