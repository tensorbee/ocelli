# F-242 scheduler review, Linux pass 1

**Reviewed**: staged tree `25b13876e8c06ad376d5c4b6d4556252a09bc4b4` at checkpoint `c237d76378b33340e6906b34adccee720b88d703`, limited to the scheduler repair, its controls and related cadence documentation.
**Author / reviewer**: `/root/f242_mpeg2` / independent `/root/f276_pyramid`. The reviewer authored none of the active scheduler repair. All supplementary tests and mutations ran in a separate frozen source copy.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded scheduler change.

## Acceptance challenged

The approved F-241 timing amendment requires accumulated stream PTS
deadlines, the specified loop interval, and restart from actual completion
after an overrun. Every frame remains requested, and stop and source
changes invalidate prior schedules. F-242 AC17 retains its separate
physical-canvas sequence and approved-host speed observation.

An independently chosen metadata table begins with PTS [0,1,3] at
timescale 25. At playback rate 2, deadlines are 0,20,60 ms. Looping range
[0,2] spans 3 + (3 - 1) = 5 PTS units, so the next cycle starts at
100 ms, with frame 1 at 120 ms and frame 2 nominally at 160 ms.
Ten and fifteen ms worker services inside the first cycle retain those
deadlines. A held second-cycle frame 1 completes at 190 ms. The overdue
frame 2 must then issue immediately at 190 ms, and the following wrapped
frame 0 is due at 230 ms. This composes irregular PTS, a non-default
rate, nonzero service, looping and an overrun after a prior wrap.

The actual repaired class passed that request-order and deadline control.
It also passed the standing pause/restart, rate, range, late-reply and
worker cases in the frozen copy. These are protocol and controlled-clock
observations, not proof that every intermediate bitmap reaches a display.

## Evidence

Commands used Node 24.13.0 and the worker's locked Vitest 4.1.11 install.
The frozen source was extracted directly from the reviewed Git tree into
`/tmp/ocelli-s50-f242-review`. Its node_modules link supplies dependencies,
while local video imports resolve to that source copy.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Vitest selector `independent scheduler composition review` against the frozen copy | Reviewed source plus independently chosen PTS fixture above | Now | 0, 1 passed and 227 standing cases deselected |
| Same selector with only the overrun anchor changed from cycle-adjusted PTS to unadjusted source PTS | Separate frozen copy, no active-worker mutation | Now | 1, semantic assertion missed the expected wrapped frame 0 at 230 ms |
| Same selector after exact source restoration | Reviewed source plus same supplementary fixture | Now | 0, 1 passed and 227 standing cases deselected |
| `vitest run packages/core/src/video.test.ts packages/core/src/video.worker.test.ts packages/core/src/video-folder.worker.test.ts` in the frozen copy | Reviewed source and three standing suites, plus the supplementary case | Now | 0, all 3 files and 316 tests passed |
| Initial supplementary selector accidentally invoked from the active worker | Supplementary case absent from that source | Now | 0 with 227 skipped, not counted as execution of the control |
| Worker-reported 279 source and worker cases and named benchmark gate | Existing worker progress note | Prior receipt only | Not rerun or relabeled as reviewer execution |
| Worker profiling helper independent review | `.claude/reviews/F-242-linux-profile-pass-1.md` | Prior independent review | Its bounded helper approval remains separate from this scheduler pass |

The controlled mutation compiled and reached the intended request-order
assertion. It did not produce an unrelated build or environment failure.
Logs are `.claude/scratch/F-242-independent-cycle-mutation.log` and
`F-242-independent-cycle-restored.log` in the worker. The frozen copy
retains the supplementary source for reproduction. Active worker source
was unchanged by this review.

## Defects

None in this bounded pass.

## Smells

None in this bounded pass.

## Nitpicks

None.

## Verified clean

The ordinary on-time path retains the anchor and absorbs worker service
within the next interval. The overrun path anchors the next actual sample
using cycle-adjusted PTS, so a wrapped overrun does not lose time already
played. Range and wrap validation still precede that adjustment. The
retired-run checks after waits and successful shows prevent a historical
completion from overwriting a restarted schedule. Error and superseding
seek paths retain their existing stop behavior. Lateness still uses the
original per-request due time and unchanged guard. The source requests
each sample in order rather than selecting a later index to catch up.

The cadence documentation labels Linux data as a busy-host diagnostic,
keeps the failed approved-host acceptance visible, and leaves post-repair
physical presentation and the speed verdict open.

## Limitations and handoff

This pass does not review the entire MPEG-2 checkpoint, repeat decoder
arithmetic qualification, execute a browser, establish physical bitmap
presentation or supply a feature-profile receipt. In particular, the
late-show unit now holds the overdue successor to observe both protocol
events. That does not establish that an immediately resumed successor
preserves every physical canvas observation. The post-repair real worker
browser control must still qualify the ordered physical frame sequence.

The approved Apple host remains required for AC16 to AC18's acceptance
scope, with the existing 25 frames/s SD floor unchanged. The exact corpus
and feature profile remain outstanding. This bounded review is clean,
while story completion and integration remain open.
