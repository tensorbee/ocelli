# F265 page resize independent review, pass 1

Result: **1 defect, 0 smells, 0 nitpicks. Repair required before acceptance.**

Reviewed frozen tree `576eccf2f363bf22612b71333502ea6369abc69a` over `b3da18af85d582240213fb914267c4220b496f33`, exactly page.html, page-remote.test.ts and page-waveform.test.ts. Read `/private/tmp/F265-root-resize-page-handoff.md`, approved absolute canonical resize amendment and separately reviewed renderer be759 contract. Page source blob is `d1f9c709` in the immutable diff.

## D1. UI cancellation before RAF strands an unsent resize indefinitely

At page.html2889-2895, remoteLayoutWaveform records a new unfinished geometryPending and queues resize in pair.batch. Before that RAF dispatches, actual setActive at10723 calls remoteClearWaveformInput. That helper drops pair.batch at3029 and advances choice, but leaves the same unfinished geometryPending behind. No resize was sent and therefore no physical finalizer exists to finish it.

The same-size return/re-layout then hits remoteLayoutWaveform2883-2884, which suppresses identical unfinished geometry. remoteWaveformInput continues to refuse input because geometryPending remains unfinished. Thus a valid displayed waveform can permanently lose controls/readout/resize recovery at unchanged dimensions merely by changing active cell between queue and RAF. A later external size change can recover, but is not a valid substitute for completion of the queued geometry.

Distinguish queued-unsent geometry from admitted in-flight geometry, or explicitly rearm/clear the queued geometry when its batch is retired. Preserve the real admitted-request finalizer lifetime and stale-choice publication fences. Do not invent a second scheduler or automatically retry an ordinary refused geometry.

Required actual-function regression: establish a displayed waveform, change CSS/DPR to queue resize, do NOT flush RAF, call actual setActive away and back, then drive the existing RAF/layout path at those same dimensions. Assert a fresh current resize is eventually sent, native-acknowledged device extent is adopted and input becomes available. Invoke saved old callbacks/ACKs to prove no stale UI revival. Include a queued-geometry cancellation that never sent a request, separately from the existing sent-request cancellation control. The existing test flushes resize before clearing UI, so its physical finalizer prevents this failure and does not cover D1.

## Other reviewed combinations

Geometry and view are coalesced in the existing pair RAF, with source/show/intent/choice guards. Old points retire when geometry queues and actual device extents update only after current success. Pointer mapping includes DPR only through native extent and actual DOM rectangle. The shared complete view validator preserves metadata admission and checks accepted refusal snapshots. Current ordinary refusal restores its accepted view while retaining source and suppressing identical failed geometry retries. Older ordinary refusals cannot roll back a newer geometry candidate.

Admitted resize finalizers survive source shutdown and choice retirement. Exact captured request tuple validates replies before updating physical CSS/DPR ledger, even after Show local. UI adoption additionally requires the original source and current geometry/choice. Current-owner UI cancellation after dispatch schedules the required new geometry acknowledgement, while hidden geometry waits for reveal. Same-worker FIFO means completed old-source resize bookkeeping precedes a later stage's presentation. This admitted branch is sound but differs materially from the unsent case in D1.

The exact pair-scoped canvas fault removes both worker/port owners, pending batches and callbacks and prevents reuse. Displayed failed owner and vp.remoteDisplayed remain, preserving local paint fences and Show local reachability while an opaque alert covers the canvas. Initial pending owner fails without new remote pixels. The handler avoids the automatic poison-to-remoteRelease policy. A fault from another retired pair does not mutate current owner/fetch. Current matching pair failure intentionally clears its staged provider state for fresh acquisition. Existing local committed state is not replaced by a page showFault or fake image header.

The revised DPR point fixture explicitly supplies the legitimate physical CSS/DPR tuple while retaining the original coordinate gold. The local waveform retention fixture only loads the newly reached actual helper and retains its assertions. No tolerance, native/Core/worker code or new bitmap is introduced in this component.

## Evidence limits

Read-only immutable-source and receipt review only. Root reports425 scoped controls/static checks passing and preserves the old-source two semantic failures plus malformed-fault positive. This reviewer performed no tests/runtime, builds/compiler, native/browser/GLM execution, measurements, security/probe/trap work, product/index edits or nested agents. This report does not approve actual browser resize or close AC28.
