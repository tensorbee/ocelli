# F-202 page controller independent review, pass 2

Result: **1 defect, 0 smaller issues, 0 nitpicks**. Both original repair branches are effective, but the pending-file-change repair exposes the adjacent completion gap below. Independent closure remains required.

Reviewed immutable tree `b22be43418d499fc0daf8857fd1a1e52397c176e` over pass1 `612a61f220abe9fc104898572523ef67f6cd0a05` and provider `1cbc8d85871557e3624db9de79f88f308249ee83`. The complete pass1-to-pass2 delta is77 inserted lines in two paths, with no other page change:

- page.html `018e8123cafc78e4ad49cd7a1ffe529860f03d9f`
- page-remote.test.ts `24c0e685d593bd589f06f4f714609a8cbc607f1c`
- unchanged page-video.test.ts `cde1205c8481b508c46e062ee70216d19c3fbdc4`

The separate unstaged browser file was not part of this review. This reviewer authored neither repair.

## Closed original branches

Activation increments only the target viewport's windowChoice, once when it first becomes remote-owned. The committed override, camera and loadToken are unchanged. Consequently both the old region continuation and old ordinary shared-grey window trial fail their captured-choice qualification even after Show local makes remoteOwns false again. The tests exercise actual applyRegion/chooseWindow across the activation/release transition and reject later commit/propagation. The held-grey boundary represents an ordinary shared request that this viewport's abort does not own. The adjacent standing video tests separately exercise ordinary promise sharing.

markChanged's guard is after changed-file/cache/forget bookkeeping, so it preserves that record while preventing a published remote owner's local token from changing. Its current pending-target branch also prevents the original unresolved Display caused by changing loadToken behind an acquired stage. However, preserving that pending target unconditionally creates the following completion gap.

## New D1. The deferred local change has no failure/cancellation restoration path

Concrete combination: the local File shown under a pending Display is marked changed. The new guard skips its local token bump and showIndex, intending Show local to re-evaluate it later. The remote stage or decode then refuses before showRemoteFrame sets remoteDisplayed. remoteFailOwner retires/resolves the acquired owner, and remoteDisplay's finally clears its pending target/busy state. Because no viewport became remoteDisplayed, remoteRelease's restoration loop never applied, and the Show local action disappears. The local changed-file repaint remains skipped. A later probe cannot repair it because markChanged immediately returns for an already marked File. The visible local image can therefore retain its pre-change display indefinitely until an unrelated explicit navigation.

This is a first-slice composition issue, not a request for later interactive remote tools. The coordinator confirmed the new repair policy: keep an already published remote cell isolated, but if the matching viewport is merely the pending remoteDisplayTarget, call remoteRelease before the normal local loadToken bump and showIndex. That cancels and settles the exact pending intent immediately, preserves captured late-stage cleanup, and lets F-224 publish its normal local changed-file result. No deferred repaint registry is needed.

Required controls: replace the pending-preservation expectation with immediate false Display settlement, idle/cancelled remote state and the normal local token/repaint. Cover an acquired held stage and preserve its later own-generation finalizer. Keep a separate published-remote control proving no cancellation/token bump/local paint over the remote canvas. The choice-token region and shared-grey controls should remain green.

## Scope and evidence

Role-specific generations, channel-local RPC associations, dispatch-before-settle ordering, cancellation during Core loading and same-page cohort reuse remain unchanged from the previous review. No additional material first-slice finding was identified. The new regression functions are permanently staged. The coordinator reports original-source semantic RED, repaired100 CPU controls, lint/types and a normal native build. These are coordinator-owned receipts, not executions by this reviewer.

No worktree/index/product/canonical edits, test execution, mutation, native/browser/GPU, performance/security or GLM work was performed here. Full F-202, later frame scrubbing/interactive controls/resize/arming and actual browser acceptance remain outside this bounded review.
