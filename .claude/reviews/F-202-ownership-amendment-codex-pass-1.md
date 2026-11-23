# F-202 ownership amendment independent review, pass 1

Status: 1 defect, 0 smells, 0 nitpicks. Bounded design review, conditional on the correction below. No implementation or feature acceptance.

Reviewed canonical `.claude/plans/F-202-design.md`, final section `Coordinator implementation amendment, command and response ownership`, beginning line 2795. Whole-file SHA-256 at review: `0e19a44f0f9490d7dfd36ed12ceb743afcd60a7bcb3ffec6b2b2fc80569ab58d`.

## D1. Direct decode refusals need an explicit page correlation owner

The paragraph at lines 2817-2829 maps a page show to a render intent and uses that intent as the decode request id. It then assigns translation of current refusals to the renderer. Actual decode failures do not travel through the renderer. Frozen decode provider `f470f53f32febf0fc3bebc8c139aab8c2161f307`, `examples/folder-viewer/src/decode-worker.js:467-481`, posts a direct Worker-channel status containing the decode id, code and failure flag, with no source generation.

A current decode failure therefore carries the render intent rather than the page show id. A page handler retaining ordinary request-id correlation can fail to settle the current show or route that refusal to an unrelated page request whose id happens to match. A stale refusal likewise has no generation field from which to infer ownership.

Specify that the page retains a decode-intent association with page show id, bound source and page load/request token, scoped to the decode Worker channel. It routes only a still-current refusal to that associated show, retires the association on supersession or source replacement, and never interprets the intent as a page correlation id. Direct decode facts/status handling must not independently publish stale content. This is page orchestration detail and needs no decode-worker export or schema change. Add a current-failure and a superseded-failure control to the listed lifecycle cases.

## Verified coherent

The amendment preserves page-packed transferred bytes and native layout under HLD 24. Envelope ownership scalars distinguish source and intent without treating correlation-id magnitude as freshness. Explicit binding to a successful decode stage avoids comparing independent worker counters, including failed-stage retry. Bootstrap intent supports the first packed batch before a show.

Immutable miss association rejects both old-source replies and an older same-frame miss after a newer resident intent. A repair may discard an earlier cold response and legitimately decode the current frame instead of retaining it. The association rule accommodates both choices.

Persistent publication authority supports repeated view changes and refine-to-final publication without another decode or resident reinstall. New show, stage and release retire that authority. Page load/request checks remain required after awaits and before dispatching callbacks.

F-280 window commit remains at send time. Stage/show ownership responses are setup handshakes and introduce no new per-window acknowledgement. Page-owned window-choice cancellation before flush remains necessary. Pre-stack text correctly limits the replay requirement to lost selection and acknowledges idempotent absolute camera/presentation setters. It makes no disproved doubled-zoom claim.

## Evidence and limits

Read-only canonical design and frozen provider source inspection. The three lifecycle diagnostics were already independently reviewed clean in `/private/tmp/F202-render-lifecycle-controls-independent-review-pass-1.md` and were not executed again. No source edits, native or browser runs, security checks, measurements, gates or subagents. This review does not certify the next renderer repair, serving integration, or feature acceptance.
