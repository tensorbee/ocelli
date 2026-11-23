# F265 lifecycle browser preflight

**1D / 2S / 2N** in the AC21 both-route lifecycle observer. The one defect is on the local route, where the file's "late record discarded" has no observable of the late response at all, because the product aborts the held request at the switch and the file waits a fixed 300 ms instead of watching what happened to it. The remote half, the duplicate release and the reopens hold. The registration line at `bin/ocelli.sh:354` is correct and the `GATES` description at line 70 names the file.

Reviewed composition tree `ae7f7d6ec2e90a77d0aa6fa7d794fb454663e4ac` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-lifecycle.mjs`, SHA256 `eabb8d11d93a890df82d1c58fa8ac11039efcd9af5a8bfe0c000e51d1c72f206`, 255 lines. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. No browser or build work and no tree touched. The receipt `/private/tmp/F265-claude-lifecycle-browser/results.json` and the four run logs were read, not rerun. Run 4 executed before the registration edit with a byte-identical observer, as the receipt says.

Specification: AC21 at `.claude/plans/F-265-design.md:1553`. Product read: page.html `remoteDisplay` 2296 to 2372, `remoteRelease` 1876 onward and its handler at 3750, `remoteStageReply` and `remoteRenderStageReply`, `remotePairEnsure` 2179 to 2184, `remoteShutdownOwner`, the local request flow 5540 to 5605 with its `current()` guard, `retireSignal` 5471 to 5486 and its callers, `loadLibrary` 7798, and the glue paths `GLUE_URL` in both workers.

## D1. The local-route discard is unobserved, and a fixed sleep stands in for the observable

Lines 216 to 227. The relay holds the `/waveform` POST, the series switches to the image, the hold is released, the file sleeps 300 ms plus two frames and asserts the image state. What actually happens, by reading: the image show path calls `retireSignal` (5043 and its siblings), which calls `vp.signalRequest.abort.abort()` at 5474, so the browser aborts the held fetch at the switch. When the relay later releases, it forwards a request whose client is gone and the response reaches nobody. No late record ever arrives at the page, the `current()` checks after `readSignalResponse` at 5579 and after `prepareWaveform` at 5588 are never reached, and the 300 ms is dead time. `waveformHold.count() === 1` at 227 proves only that the request was held.

Plan sentence: AC21, "A source switch during a pending load discards the reply", with the wrong implementation "A late trace published after the switch". The abort is a legitimate discard, but the file neither observes it nor says that it is the mechanism, and its comment at 212 to 215 claims "the late record must not install", a guard it cannot reach.

Concrete wrong implementation that passes: delete both `if (!current()) return false` lines after the body is read and after the record is prepared. The abort still prevents the install in this test, so every assertion at 226 passes while the guards that cover the window the abort does not, a response fully read before the switch, are gone. Conversely, if a future change dropped the abort and kept the guards, the test's outcome would depend on whether the debug server answered within 300 ms, the status line itself calling it "the slow debug build".

Fix: make the relay record the held request's fate, `req` `aborted` or `close` before the gate opens, and the upstream `res` `finish` after, and return both from `hold`. Assert `clientAborted === true` for this hold and drop the sleep. Say in the comment and the report line that the local route's discard is the abort at the switch and that the `current()` guards are covered by reading, not by this run. If the coordinator wants the guards observed, that needs a hold between the response's end and the draw, which no HTTP relay can give.

## S1. The remote discard does not assert that no `show` was posted

Lines 178 to 182 assert zero `ecg-view` posts, zero `waveform` or `ecg-view` replies, no owner, not busy and the idle sentence. Those are cumulative counters, so an apply-then-undo that reached the worker is caught, and the late render stage status is observed arriving at 175 to 176 with `pairsDead` false. The page-side decision point is `remoteRenderStageReply` at the `!remoteStillOwner` branch, which releases instead of selecting a frame, and its observable is the absence of a `show` post and the presence of a `release` post to the render worker after the late reply. The file records every post and asserts neither. Add `posts.filter(p => p.role === 'render').map(p => p.kind)` deep-equal to `['stage', 'release']` at the discard point, which turns the surface check into the decision check.

## S2. Display again while the first load is still held is not driven

The lifecycle combination I challenged: during the wasm hold, after Show local, refetch the instance and press Display before releasing the hold. By reading, `remotePairEnsure` returns the same live pair, the new decode stage carries the body alone, the new render stage queues behind the blocked old stage in the serial worker, the old stage's reply reaches a kept `stageRender` pending entry and `remoteRenderStageReply` releases generation 1 for the cancelled owner, the new stage is the replacement marker and takes generation 2, and the stale release's refusal does not poison because `remoteOwner` is the new owner. It holds, and it is exactly where AC21's "a duplicated surface" would arise, since both stages bind to one canvas in one worker. The file drives the reopen only after the hold has drained. Add the re-Display inside the hold and assert one `waveform` reply, one drawn surface and the render inbound sequence.

## N1. The duplicate release exercises the empty path

Lines 188 to 191 dispatch a click on the hidden Show local button when nothing is owned. It does reach `remoteRelease` through the handler at 3750, and the post count, owner, busy flag and sentence are asserted, so a release that posted again would fail. The sharper duplicate, a second click while the first release's RPCs are in flight, is inert for the same reason by reading, `remoteOwner` is nulled synchronously in the first call, and is one click away in the file.

## N2. The receipt is against a debug viewer, the gate runs release

As for the sibling observers.

## What holds

The relay holds the right request. The render worker's glue is `/lib/ocelli-wasm/ocelli_wasm.js` (render-worker.js 308) and its module fetches `ocelli_wasm_bg.wasm` beside it, the decode worker uses `/lib/ocelli-wasm-decode/` (decode-worker.js 136), the page's `loadLibrary` imports `@ocelli/core` with no wasm, and the local route never touches the render module, so the first match after arming is the render worker's and the run 4 log's `renderReplied: true` after release is consistent with that. The remote half waits on an observable, the first render reply, not on time. Show local during the pending Display is a real state, asserted at 170 through `remoteDisplayBusy` and the offered button. The reopen on each route draws, and the local reopen is driven twice with the readout and controls checked on the way back. The three author-side false starts were setup faults, the auto-selected waveform and a swallowed wait, corrected without touching the product.

No acceptance of AC21's local-route discard clause is granted until D1 is repaired, since the file currently claims a guard it does not reach and times a response that never arrives.
