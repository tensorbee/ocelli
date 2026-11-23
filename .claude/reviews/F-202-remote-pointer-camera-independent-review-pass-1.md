# F-202 pointer camera B1 independent review

Result: 1 defect, 0 smells, 0 nitpicks. Repair explicit page/cohort disposal cleanup before acceptance.

Reviewed immutable tree `0d397ce61f9360b8fc1acfe8ff15962bd23bcea6` over `6f2a60eeda6a77b31f27d7fefb85c937c7d9b35e`, exactly page.html and page-remote.test.ts. Blobs are `8989d974e2e8461aa6e6c0b96eea47a28c4ce2c5` and `65f3b6cffddceae6ebf38ec25b48b6b6ddc420f7`. Read the handoff, next-input notes and canonical source-controls clarification, plan blob `39906284e9dfa510cc0d8c1c100115684ecfeee2`. Workers/native/browser and the baseline generation bridge remain unchanged.

## D1. Pair disposal leaves the new captured remote gesture owned

remotePairDisposeAll at page.html:3101 directly marks the remote owner cancelled, clears remoteOwner, terminates workers and drops pairs. It bypasses remoteShutdownOwner and never calls remoteEndGesture. A live drag therefore still references the cancelled source, and its pointer capture is not explicitly released. The actual pagehide handler calls this destructor directly. Cleanup currently relies on a separate visibilitychange/lostpointercapture event or later pointer move instead of making the explicit source teardown complete. The existing disposal unit only checks worker/port retirement, so it misses the new input ownership.

Retire the current remote gesture at disposal entry using remoteEndGesture, without touching an unrelated local drag and without adding worker/native cleanup calls. Add an actual-function control starting with a current captured remote gesture while visibility is still visible, calling remotePairDisposeAll, then checking drag null, its capture released, existing ports/workers retired and no extra messages/exports. Preserve the existing pending Display false settlement and no-native-cleanup rule. This is a bounded completion of B1 source/capture retirement, not a new scheduler or event-order assumption.

## Other source checks

Native CSS conversion uses the actual bound width/height divided by current positive finite DOM rectangle extents, never DPR. Literal client delta40/negative20 across800-by600 to400-by300 gives20/negative10. Anchored zoom uses `P + (1-k)*(C-A-P)`: C300/150, anchor200/150, old pan10/negative20 and factor1.5 gives negative35/negative30, with zoom2 to3. The computations retain f64 scalars. Finite positive candidates are validated without a local40 clamp or JavaScript matrix/spacing arithmetic, and native representability remains authoritative.

Pointer starts require current published source/frame/intent/generation/native CSS geometry and no competing drag/grip/move/draft. Source-owned tool selection supplies unmodified left input, while existing middle/right/Ctrl-left profile modes remain. Unsupported modes give a named refusal and do not enter local image paths. Actual toolbar/key tool selection is separate from the global local tool, and highlights restore that local selection after release.

Captured continuation requires the same drag object, owner/pair/epoch/load identity, active viewport, visible document/wrapper, frame, intent, render generation and choice plus the current-publication/native extent gate. Outside-canvas moves remain valid for the captured pointer. Each self-generated replay passes the same gesture to queue authority and advances its expected choice. Other toolbar choices and frame selection retire it immediately. Source shutdown, owned pointerup/cancel, visibility and capture-loss handlers retire only the matched remote gesture/capture. Stale gesture-object completion cannot clear a replacement drag. Active-cell change explicitly ends it before switching. D1 is the missing alternate destructor path.

Moves and Ctrl-wheel reuse complete desired replay and the existing choice/RAF/ACK/settle path, with no new Show/Scroll/decode/facts route. Plain wheel keeps navigation and held-input exclusions. Invalid coordinate/zoom candidates do not enqueue partial native work. Current-frame and CSS mismatch refusals do not cancel navigation. Native presentation failure leaves desired inputs available for a valid same-frame replay. Cancellation does not undo already accepted queued camera choices, consistent with send ownership.

The actual-handler tests use real profile/tool declarations, pointer routes and packCommands. They include DPR1/2 transformed pan, outside capture, five moves in one RAF, literal anchor gold, own versus unrelated choice, wrong pointer IDs, cancel/lost capture, hidden state, actual frame1/resident0 ABA, source replacement, stale completion, resize/current-publication refusal and valid refusal retry. Local camera/window/tool/profile/link and other-cell isolation are checked. The author reports88 units/static checks and two semantic mutants with exact restoration. These are attributed receipts, not executions by this reviewer. They do not cover D1 or establish actual native/browser pointer shape.

Scope B2 W/L, presets, invert, named1:1/cine refinements and matched physical input evidence remain open. No whole F-202/sprint acceptance is implied.

Read-only frozen source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
