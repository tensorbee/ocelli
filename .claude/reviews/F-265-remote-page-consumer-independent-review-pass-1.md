# F-265 first remote page consumer independent review

Result: 1 defect, 0 smells, 0 nitpicks. Require the literal draw-ACK kind before publication.

Reviewed frozen `8c05d6ad01710253c0d7acd5203d9b9d34e0ef65` over `08d1c9c60ec8d2d566982a8ae1205308d9d82101`, exactly page.html, page-remote.test.ts and page-waveform.test.ts. Blobs respectively `6f421507bbc11e09892602fa7dc3f354370ce337`, `7416595f572571d7178de2fcc8c846f3efb3d6db` and `0311d72c184917fe832880c09b494c231f8c3009`. Read the handoff and approved protocol/device-extent clarifications. No execution was performed.

## D1. Status-kind success can impersonate the ecg-view draw ACK

remoteSendWaveformView's pending callback checks exact keys, successful drawn:true and the captured generation/intent/frame, but not `reply.kind === "ecg-view"`. remoteRenderReply's generic status branch can dispatch a current ecg-view pending entry to this callback. A status object with exactly the draw-ACK fields and current tuple therefore activates/resolves Display even though it is not the required draw acknowledgement kind.

Add the explicit literal-kind check and keep the generic status path restricted appropriately: an ordinary correlated status refusal must still resolve failure, but an unrelated successful status must not consume/activate the live draw operation. An actual reply-routing regression should deliver the otherwise-valid draw payload with kind status, assert no activation and live ACK preservation, then deliver the valid ecg-view ACK. Also retain a real status false/code failure case. This closes strict protocol authority rather than relying on the normal renderer never producing a malformed success shape.

## Other source conclusions

Native sourceKind1 enters initial frame0 Show directly through the existing pair RAF, bypassing image Scroll and image facts/commands/Settle. Image facts cannot adopt into waveform ownership. READY requires the live source-owned show/frame operation, matching both generations/frame/show/actual intent, and consumes that operation once. Exact channel metadata and view schemas admit only bounded strings/scalars/booleans, actual parseCount and positive-u32 native device dimensions. The UTF16 preliminary bound is necessary under the existing UTF8 aggregate ceiling, not a separate smaller source label cutoff. No record header, samples, ArrayBuffer or fake76-byte image facts are retained on the page.

Metadata only schedules the default ecg-view under the existing choice and RAF. It does not reveal the remote wrapper or resolve Display. Wrong generation/intent/frame ecg-view replies are ignored before consuming live authority, and newer choices retire old ACKs. Source-refused is a closed static, both-generation-qualified terminal path that borrows no show ID, retires current pending publication and fails initial Display. An already displayed bitmap remains isolated until explicit Show local. The published single-record counter derives from actual successful waveform publication rather than fake facts. Interactive image controls/navigation are refused, with remote ECG interactions and resize deliberately open.

Local activation now retains only a committed signalDisplayed/readyDone record. A prepared first-RAF-held local waveform resolves false and is dropped instead of becoming a future hidden draw owner. A committed local record and modified view remain exact through actual showRemoteFrame/remoteRelease/showIndex, using the existing held-source path without another fetch/parse/prepare. Never-committed and ordinary image recovery remain separate from the committed no-reacquisition policy. Existing pending-Display local-input fences and preset clearing are preserved.

The source controls cover native kind/direct Show, metadata-alone no publication, generations/frame/show/intent and one-shot metadata, malformed metadata/extent, terminal source refusal, false/malformed drawn payload, stale choice and load, image facts rejection, first-RAF retirement and committed local record/view restoration. The missing kind-discriminator composition is D1. The author reports385 scoped units/static checks and a preserved first-RAF semantic RED. These are attributed receipts, not executions by this reviewer. The inherited unrelated cached-diff whitespace failure is disclosed rather than relabelled green.

No actual native worker transport or remote waveform canvas is accepted by this source review. Remote interaction/readout/caliper controls, shared resize preflight/AC28 and whole F-265 acceptance remain open.

Read-only exact Git source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
