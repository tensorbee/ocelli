# F-202 choice and source reset independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable for this bounded implementation slice. Desired-state replay, complete controls and actual camera/canvas acceptance remain separate.

Reviewed immutable tree `383e158a379fdbdac9ebff2822af3938a02cb75e` over `aac16637b9f3ae457cb65fb44fb8c18a1af5ffce`. Exactly two paths change:

| Path | Frozen blob |
| --- | --- |
| `examples/folder-viewer/src/page.html` | `331a5f23da62eebf6813245d837591947294f78b` |
| `examples/folder-viewer/src/page-remote.test.ts` | `ebb1608e6b0e957891d9d80cd903da2a8f8e83f7` |

Read `/private/tmp/F202-choice-source-reset-handoff.md` and canonical F-202 plan blob `39906284e9dfa510cc0d8c1c100115684ecfeee2`, particularly the source catalogue/remote controls and presentation publication clarifications. Workers, native providers, ABI, core and dependencies are byte-identical to the accepted parent.

## Choice authority

Each owner starts with choice0. `remoteNextChoice` at page.html:2681 advances only a safe nonnegative integer below the safe-integer ceiling. It retires that exact owner's commands and settle entries immediately. Invalid or exhausted state becomes null before reporting failure, so callbacks cannot revive a previous numeric choice. Cancellation nulls the counter on the cancelled object. Owner identity, epoch, pair/spawn, load token and source generations remain independently authoritative, so equal counters on reused workers or new sources are not comparable authority.

`remoteQueueBatch` requires current source ownership, no queued selection, current facts and a known intent before packing and admitting a new choice. A stale caller or unready frame cannot reset the failed-frame guard or replace current authority. Packing precedes advancement, so a packing refusal does not partially supersede the prior accepted batch. A valid current retry resets the prior presentation failure and receives fresh choice authority. This permits a refused same-frame presentation to recover without changing its frame or guessing a new render intent.

The batch carries the exact choice. Flush, successful-command callback, settle posting and settle reply each check it with their existing job qualifiers. Queue-time retirement closes the gap where an old ACK arrives after newer input but before its RAF. Even a retained old callback cannot bypass its captured choice check. Accepted frame selection likewise advances choice before selection RAF and removes obsolete presentation/frame RPC authority. Selection then clears facts before a new Show, preventing a same-frame control from borrowing previous-frame metadata while new facts are pending.

Logical window state still changes only after the actual commands post at :2765. Queueing a replacement does not commit its window. Command refusal cannot post settle. Only the exact current successful status posts settle, and only its qualified publication status adopts frame/facts, reveals the remote wrapper or resolves initial Display. The new choice counter adds no worker protocol vocabulary and no acknowledgement-based logical window commit.

## Source camera reset

`remoteInitialPresentation` prefixes Rotate0 and both false flips before the existing Fit while `publishedFrame` is null. The ordering lets actual Fit use identity orientation, and Fit already supplies source pan/zoom reset through the native transaction. A first-source refusal or obsolete settle cannot falsely set the published marker, so a retry continues to include the reset. A new owner on a reused pair also starts with a null marker and resets again.

After first accepted publication, source frame stepping keeps the prior exact Fit/window/invert suffix and does not reset rotation/flips. Local viewport camera state is not written by the new prefix. This source review establishes command ordering and ownership, not an observed physical native transform. Existing native atomic validation and worker frame eligibility remain unchanged.

## Controls and limits

The held command-ACK control supersedes before dispatching the new RAF, asserts no obsolete settle and distinguishes old-sent100 from new-sent200 logical window timing. The held settle control begins with an actually unpublished owner, checks that obsolete success cannot reveal/resolve it, and then completes the current choice. These exercise publication authority rather than merely checking a counter value.

The refusal/retry control keeps the same frame/intent and verifies a new current success produces settle. The source-reuse control accepts a rotation and both flips, steps within that source with the preserved suffix, releases and stages a nonnull new owner on the same pair without repeated port/canvas transfer. It then checks the complete reset-prefixed packed bytes and completes the new Display controller path. The original initial-byte assertion was replaced by a stronger full-packet gold with unchanged numeric Fit/window/invert values.

The author reports64 page controls and scoped static checks passing. These are attributed receipts, not executions by this reviewer. The preserved new-owner setup failure is correctly distinguished from the three intended old-source semantic failures. This slice does not implement bounded desired-state replay after a refused arbitrary camera batch, full controls/catalogue UI or matched browser geometry evidence, and neither its handoff nor this review claims those obligations fulfilled.

Read-only frozen source review. No product/worktree/index edits, builds, tests, native, browser, security, performance, measurement, GLM or nested-agent execution. Only this requested report was written.
