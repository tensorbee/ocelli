# F-202 page controller independent review, pass 1

Result: **2 defects, 0 smaller issues, 0 nitpicks**. Repair and independent closure review are required. This is the bounded frame0 Display and Show local slice, not full F-202 acceptance.

Reviewed frozen tree `612a61f220abe9fc104898572523ef67f6cd0a05` over clean provider `1cbc8d85871557e3624db9de79f88f308249ee83`. Exact blobs were read with git show, independently of the unstaged browser work:

- page.html `b78661ac06aaf8461ce8bc057cae666b706baca9`
- page-remote.test.ts `1adf1bf55f7fc9c7b6f1bc078a8cf5de17b6d61c`
- page-video.test.ts `cde1205c8481b508c46e062ee70216d19c3fbdc4`

Canonical F-202 plan blob at review was `2388583f1ca6bd6b6aae13509e530d1406cf390d`. The command/response ownership and decode-release amendments were read, including independent decode/render generations, even RPC versus odd miss ids, dispatch-time packed-window commitment, captured cleanup generations and preservation of the paired workers/ports across Show local. The reviewer did not author this controller repair or its tests.

## D1. Background file-change processing can strand an acquired Display owner

Frozen page.html lines4782-4785 in markChanged iterate the shown local viewports, increment a matching viewport's loadToken and call showIndex. That path is reached by focus/visibility/selection probes when an underlying local File becomes unreadable. It has no remoteOwns or pending remoteDisplayTarget guard.

Concrete combination: Display has already taken the body and created remoteOwner, then its decode or render stage is held. A probe calls markChanged for the underlying local image of that same target viewport. The loadToken changes, so remoteStillOwner now rejects the Display cohort. Its eventual stage finalizer correctly sends the captured acquired-generation cleanup, but the stale-owner branch returns without resolving owner.deferred. remoteDisplay therefore keeps awaiting that promise and cannot run its finally to clear remoteDisplayBusy and remoteDisplayTarget. Further Display is blocked until an explicit release. The same background token mutation also makes an already displayed owner's publication association stale.

Required repair: keep the changedFiles/cache/forget bookkeeping, but do not bump or repaint the local viewport while it is remote-owned or is the current pending remote target. The coordinator confirmed that background change should preserve the remote lifecycle, with the local changed state re-evaluated on Show local. Alternatively, an intentional cancellation would need to settle the exact pending owner and retire its generations, not merely make its predicate false.

Required controls: actual markChanged during a held acquired stage, followed by normal current stage/facts/settle completion, must leave remote ownership live and the Display promise settled. Also cover an already displayed remote viewport and eventual Show local exposing the recorded local-file change. Source/cache bookkeeping must still run.

## D2. Display and Show local leave old local window transactions eligible again

remotePrepareActivation aborts main/prefetch/tile signals and advances liveToken/tileToken, but preserves both loadToken and windowChoice. The local actual window/camera should indeed survive. However, chooseWindow and applyRegion use only the current remoteOwns flag plus those unchanged tokens in their post-await qualification.

Concrete combination: a local applyRegion request is held after the user completes the gesture. It has no AbortSignal. Display then activates, and Show local releases before the old region response arrives. remoteOwns is false again, and the old load/index/windowChoice still match. The old region transaction can invoke chooseWindow and change the restored local window even though activation claimed to retire unfinished local work. A chooseWindow awaiting another cell's shared ordinary-grey promise has the same problem, because aborting this viewport's mainAbort does not own that shared request's signal.

Required repair: advance windowChoice at first activation, or capture an equivalent persistent activation generation in these transactions. Retiring this logical choice must preserve the committed window values, camera and loadToken. The coordinator agreed to the narrow windowChoice increment.

Required controls: hold the actual old applyRegion continuation across Display then Show local and require no later window commit or propagation. Repeat with an actual chooseWindow sharing another cell's ordinary-grey promise, keeping the other cell usable and demonstrating that cancellation of this cell's signal alone is insufficient. An unsuperseded local transaction must still succeed.

## Other reviewed combinations and scope

Sidebar click/double-click are explicitly gated through remoteLocalAction at frozen lines3894-3900, as are the scrubber/drop user paths. An initial informal concern about that caller was withdrawn after exact-source inspection and is not a finding. The quiet loadSeries guard is appropriate for background fillCells.

The source separates captured decode and render generation ownership. Retained stage finalizers clean their own acquired token. The actual providers serialize operations within each worker role, so a hypothetical same-role reversed stage-status order is not used as a defect. Cross-role cancellation is represented in the retained tests. Worker-typed pending entries prevent the decoder channel consuming a renderer RPC. Direct decode facts do not publish. Packed commands capture source/intent, transfer once and commit logical window choice at send before settle. Cancel while Core loads races the owned cancellation promise. Page exit terminates pairs rather than invoking exports on a poisoned instance. Same-page reuse keeps ports/canvas binding once while new sources acquire fresh role generations.

The added CPU harness reads actual inline functions and uses the real command packer. Its fake workers/canvas are functional source controls, not worker, wasm or browser evidence. The coordinator reports97 controls/lint/types passing under the cited receipts. No test, mutation, native, browser, performance, security or GLM execution was performed by this reviewer, and no worktree/index/canonical source was changed.

Interactive remote tools, arbitrary frame scrubbing, target resize/reconfiguration and arming remain later slices. This review does not treat their absence as fulfilled acceptance or approve full F-202 completion.
