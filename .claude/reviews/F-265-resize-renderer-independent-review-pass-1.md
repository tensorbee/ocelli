# F265 resize renderer independent review, pass 1

Result: **0 defects, 0 smells, 0 nitpicks. Bounded renderer source approved.**

Reviewed immutable tree `be759cbe310b2ca2490fbc48efd6d2f42657ef6d` over `197062752a3a135ff9aee2d5bf28ae6808a84fd2`. Exactly render-worker.js and render-worker.test.ts differ. Source blob `5f9aedbaa1c4a53cc158b4952f6855c0002618d0`, test blob `b5468143c707bcdeda913114506c37460c63785e`. Read the handoff and receipt census. Canonical absolute F265 design SHA-256 at review: `ceff5c9a5624ddf2f993d6107a7d3857977c3512e972658ca6cf2785f784c7e7`.

## Ownership and transaction

Resize outer schema is exact and complete, with required generation, intent, frame and positive finite CSS dimensions/DPR. Invalid/stale envelopes use the existing early refusal before native preview or accepted-state disclosure. Owned requests require the actual held waveform, active source, current native-derived source kind, source-ready state, render/decode source binding and current publication intent. The new publication drawn flag starts false for each Show and becomes true only after that Show's actual ecg-view completion. An older Show's successful pixels or current metadata alone therefore cannot authorize resize.

The current tuple is qualified before the synchronous transaction. Native preview is obtained through the already loaded bulk leaf and guarded export, with current-memory scalar copy provided by the accepted adapter. Private candidate view is validated and snapshotted before the SAME shared preflight plans future geometry. No duplicate rounding or draw arithmetic occurs. Missing export, checked byte or derived geometry refusal happens before native resize, retains owner.view and source, and returns the accepted snapshot/current extent under the owned request. A later valid request can retry.

After admission, native resize, actual extent comparison, conditional shared draw, accepted-view commit and success reply run without an await. Actual canvas disagreement, native catchable failure or post-admission provider failure cannot fall back to an ordinary refusal. Equal device extent and equal view still invoke native CSS/DPR bookkeeping, but avoid dimension writes through the existing native provider and avoid redundant shared draw. Changed view at unchanged extent still draws. Success reports actual extents and drawn status, not a preview-only claim.

## Fault and lifecycle combinations

Canvas failure has a separate monotonic canvasFaulted flag. It drops held waveform, publication, pending port/image work and source state, disarms the image ring timer, and emits one exact pair-scoped canvas-fault. It performs no native release over possibly inconsistent state. Future page dispatch, port dispatch and guarded native calls refuse or remain silent before exports. The only deferred waveform import continuation checks canvasFaulted before preparation/adoption. The single serialized tail also orders page and port operations, so a newer stage cannot interleave inside an admitted resize.

Independently traced the cross-source combination: a completed resize followed by queued replacement commits actual physical canvas dimensions before the replacement stage and new waveform READY. The old source's later resize fails qualification before preview. A mutation fault instead quiesces that queued stage, since its intended source shares the damaged pair canvas. This is physical-pair authority rather than borrowed source-generation error authority. Page finalizer bookkeeping and the opaque error card remain future consumer responsibilities, not claims this renderer can establish alone.

Ordinary ecg-view retains the approved separate no-touch source-refusal policy. Shared preflight runs before its canvas writes. Derived failure retires source/publication through the existing false-status path. A preflight-admitted context/provider failure uses canvas-fault rather than leaving a partial signal as a named source error. Guarded mocked RuntimeError follows the existing Rust-trap path, and failCanvasCohort suppresses duplicate non-trap fault reporting once poisoned. No actual trap execution is inferred.

## Controls and evidence limits

Author receipts report106 renderer controls and scoped lint, workspace types, syntax and diff checks passing. New controls discriminate drawn-this-Show, future-only derived overflow, native refusal and valid retry, unchanged extent/view versus changed view, real shared preflight/no reparse, actual extent disagreement, partial mutation, post-background context throw, no later native/port/stage work, current release and cross-source FIFO. The old source semantic context-fault failure and earlier fixture/setup failures remain separately recorded. Changes to existing observations track the approved preflight/draw split and cohort fault behavior rather than altered pixel golds or tolerances.

Read-only frozen-source and receipt review only. No product/index edits, runtime/tests, compiler, native/browser/GLM execution, measurements, security/probe/trap acquisition, encoding or nested agents. Source approval does not establish actual native resize integration, page physical-ledger correctness, browser pixels or AC28 completion.
