# F-202 frame navigation independent review, pass 1

Result: 2 defects, 0 smells, 0 nitpicks. Not approvable yet.

Reviewed immutable tree `4fc4951cc400a7f1856fda8b80adcc9dec04444d` over `3a4a00db1dbd395f3fe1a56858775e3b929c7ae0`. Only page.html and page-remote.test.ts differ. Their blobs are `757cc1f94bc39076b1f10afb408e3629f1d6f434` and `7dc99e5b1e6547481ab3852e8bc6cd7e7855eee5`. Canonical plan read is blob `2388583f1ca6bd6b6aae13509e530d1406cf390d`, particularly AC29, AC32, AC33 and final command/response ownership and decode-release amendments. Read-only source review, without tests, native builds, browsers or worktree/index changes.

## D1. A refused own-presentation batch can still publish the new frame

At page.html:2724-2733 the page posts presentation commands and immediately posts settle. For a current published owner, the command refusal handler calls remoteFailOwner, which only sets frameFailed and reports the failure while retaining ownership. Its settle pending entry remains live. At :2746-2756 a matching successful settle does not check that failure, and replaces publishedFrame/publishedFacts and the visible chrome.

Concrete sequence: publish frame0, select frame1, receive its valid facts, flush its own-window batch, receive the current command refusal, then its matching successful settle. The page first reports failure and then accepts frame1 as published. This is feasible in the actual provider protocol: render-worker.js runCommands refuses if applyPackedBatch cannot apply the commands, but does not retire its publication. runSettle subsequently publishes that retained record using whatever presentation was previously applied. Native StackViewport::apply_commands is atomic on refusal, so frame1 can be drawn with frame0's window, violating the per-frame presentation requirement.

The repair must prevent actual canvas publication after a failed presentation, not merely ignore the successful settle response after pixels have already changed. Either gate issuance of settle on that exact command's qualified success while retaining logical window commit at send, or add an equally explicit native/worker publication barrier. Keep published metadata and failure text unchanged on refusal, allow a new properly qualified retry, and test the actual command-refusal then settle-success sequence. Current tests cover stale command refusals but not this current-job case.

## D2. Consumed or refused facts authority remains reusable

At page.html:2607-2612 a live show entry is required only while intent is unknown. Once intent is known, equality of the stored tuple suffices even after the operation's pending entry was consumed by facts or removed by a terminal decode/render refusal. Such a reply clears pair.showBusy, overwrites owner.facts and queues another initial presentation at :2615-2631.

A duplicate current-tuple facts reply after a successful publication therefore reruns the initial presentation. A late same-job facts reply after a reported terminal refusal can resurrect that failed job without a new show. More seriously, after frame1 refuses, a same-target retry sets up a selection commands ACK wait but retains the old showId and intent until its next show. Old frame1 facts arriving in that interval pass the tuple checks, clear the selection's showBusy and schedule presentation before selection qualification. New input can then use the cleared wait to issue another selection. This defeats both terminal-job retirement and the selection ACK barrier.

Require a live operation-specific facts authority for both resident show and cold frame completion, consume it once, and retain only the explicit unknown-intent resolver needed when newer input supersedes a show. Facts for a consumed or refused job must not clear an unrelated selection/recovery wait. Add same-job duplicate facts after success, late facts after terminal refusal, and same-target retry-with-selection-ACK-held controls. Keep the valid latest-target-after-unknown-show behavior and current/stale refusal controls.

## Other reviewed behavior and scope

The shared initial/stepped selection path, latest-target coalescing, known-intent Scroll admission, ACK-before-show ordering, frame-bound arithmetic, immutable odd decode mappings and source-generation cleanup are otherwise coherent on the inspected paths. The native command implementation preserves selection on a real atomic command refusal, so leaving selectedFrame unchanged on refusal is appropriate. The separate published frame/facts correctly retain prior chrome through ordinary pending selection, facts and settle. Resident facts carry the frame's own window before publication and avoid another decode.

The coordinator reports 209 CPU controls and scoped static checks passing. Those are author receipts, not independent executions. Existing controls meaningfully cover cross-job supersession but do not establish the same-job terminal properties above. Actual multiframe browser observation and remaining remote view controls, resize, arming and other acceptance work are outside this source review. No full-feature acceptance is claimed.
