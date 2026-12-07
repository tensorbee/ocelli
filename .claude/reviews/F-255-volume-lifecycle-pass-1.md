# F-255 volume lifecycle, independent review pass 1

**Reviewer** Codex, independent of the implementation.

**Frozen staged tree** `7820b1f005a3fe8f6c33a22ae1777a35961a7ef0`.

**Viewer page blob** `f73389a25743ff76330cd44bf85c59e4e458bfba`.

**Volume worker blob** `6526f220ee802588485b8851cc2bce307bacedab`.

**Result** Changes required. Four defects in the page and worker lifecycle
slice. Whole-feature clearance remains pending.

## D1. A late file read erases replacement staging

`volumeStageSeries` at page lines 19027-19095 tracks active staging by
series key and the shared string `staging`. Its old read completion can
call `abandon` after the viewport generation moved. The rejection handler
can also call `fail` after that change. Both delete the current waiter
list for the same key, and the rejection can write a failure sentence for
the old source.

The probe held the old synthetic file read across volume disposal and
same-key staging for two replacement viewports. Both delayed resolution
and delayed rejection erased the replacement staging record and waiter.
Only one of the two replacement viewports constructed. The rejection also
wrote the old failure sentence. Give the stage attempt a distinct owner
identity and qualify completion, abandonment and rejection against it.

## D2. An old worker error terminates the replacement

`volumeEnsure` at page lines 19664-19682 qualifies messages by spawn
through `volumeReply`. The error callback calls `volumeTrap`
unconditionally. A queued error from an old worker can therefore reach
the new worker's lifetime after disposal and respawn.

The probe captured the first worker's error handler, disposed its
cohort, ensured a replacement, then delivered the old error. The real
handler terminated the replacement. Capture the worker in both event
handlers and require it to remain the page's active worker. This also
covers the interval after disposal before the next spawn increments.

## D3. Stack return can leave a local worker residency held

`volumeLeaveCell` at page lines 18750-18770 sends release when the page
already knows its residency or has a remote cohort. `volumeConstructCell`
at lines 19122-19127 discards a construct reply after the generation
changes. The worker acquires the cell's native hold in `runConstruct`,
worker lines 1197-1218, before acknowledging it. Stack return between the
local construct post and acknowledgment can leave a hold for the closed
cell.

The probe held the local construct acknowledgment, returned to Stack,
then delivered a successful result. The real page paths emitted only
construct and never sent release. Retire an in-flight local construct
using its original generation and series identity in the existing
worker FIFO. Preserve other viewports' holds on the same series.

## D4. A lost ray capture leaves the gesture active

The public ray pointer-down path at page lines 10949-10957 installs a
`drag.volumeRay` record and captures the pointer. The only registered
`lostpointercapture` handler checks remote and sculpt state at lines
4151-4161 and 5355. Ray pointer-down and wheel then reject input while
the stale drag is present.

The probe delivered lost capture for the ray gesture's pointer without
pointer-up. The exact handler left the ray drag active. Retire the
matching gesture on capture loss while preserving its committed camera.

## Evidence boundary

The VM loaded exact production page functions from the frozen staged
tree. Controlled synthetic file reads, workers and acknowledgment
delivery reproduced all four findings. The probe exit is zero because
its assertions expect the defects to reproduce. No browser or GPU ran
for this pass. Feature acceptance and the real equipped evidence remain
separate.

Probe SHA-256
`6c33d7a65e7a7fe331b18767f6e6fc0a9dfb82b956e7fdaeff45122fd203d6c1`.
Replay log SHA-256
`0fd4d748649cdc4f01766ff4c7649b3d0d342d8b3f88f0632306ccfede9c4e5e`.
