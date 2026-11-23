# F-202 desired camera and toolbar slice A independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable for this bounded source slice and subsequent matched native/browser validation. Pointer interaction, W/L, presets and invert controls remain open.

Reviewed frozen tree `0c07d10b58e063abebfca5906aa0f465f7a2c3de` over `383e158a379fdbdac9ebff2822af3938a02cb75e`. Exactly page.html and page-remote.test.ts change, with respective blobs `86e2bc87c327df90f5765ef3ca8372f674f3d100` and `70f1bdbd0e07b7ad2486b92904b2708f57aede87`. Read the handoff, `/private/tmp/F202-remote-controls-next-assignment-notes.md` and canonical F-202 source-controls/transaction clarifications, plan blob `39906284e9dfa510cc0d8c1c100115684ecfeee2`. Native providers, workers and core are unchanged.

## Complete desired-state replay

The source owns one desired camera with separate current rotation and fitRotation. Replay restores the Fit angle and desired flips before actual native Fit, then restores current angle, absolute Zoom and absolute Pan. This matches native commands.rs semantics: Fit resets pan/zoom and records its centre, while Rotate, Zoom and Pan are setters. It does not silently refit a later rotated frame at its final angle. Mono replay appends the one selected window and explicit invert, giving at most9 commands. Colour replay emits only the7 geometry commands.

Replay takes the explicit Reset/frame window when provided, otherwise the exact current queued batch candidate, otherwise the sent logical window. It does not create a second persistent window owner. remoteWindow remains committed only by remoteFlushBatch after the actual post. A camera action replacing a queued window therefore preserves that candidate without prematurely committing it. After a native atomic refusal, the full desired camera plus sent logical window/invert is re-emitted, rather than assuming the failed batch partially applied. frameFailed alone does not block a valid current retry.

The existing choice/RAF/qualified-command/settle authority remains the sole scheduler and publication path. Multiple actions before RAF replace the batch with complete desired state, retire obsolete callbacks at queue time and produce one transfer. Native refusal remains distinct from desired input and physical publication. The current source can retain desired changes after refusal without claiming those pixels were accepted.

## Source, frame and geometry qualification

The pair captures width, height and DPR from the actual first native binding message. It does not invent new dimensions on source reuse. Failed initial binding cannot expose controls, because no publication exists and the old stage failure handling still retires/poisons the pair. Initial and stepped replays Fit at those actual native CSS extents.

View actions require the exact source owner/pair/load token, a currently published owner frame, valid current facts and intent, matching render generation/intent, no queued selection and no busy Show. Temporary refusal posts no batch, changes no choice and does not cancel navigation. Native presentation failure can recover because the same published frame and known source tuple remain eligible. Selection clears facts before the new Show, so old visible pixels cannot supply geometry to the new frame's controls.

DOM client width/height must equal the actual native bound CSS dimensions. A resized cell gets a named temporary refusal until the separately scoped resize component exists. A CSS transform can change the bounding rectangle without changing native CSS coordinates and is allowed. This slice's centre zoom uses the native fitted centre rather than attempting cursor conversion. No anchored pointer or DPR arithmetic is duplicated here.

New source owners start with null camera, then identity rotation/flips and pan0/zoom1. Same-source frame entry records a new Fit at retained desired rotation/flips and resets pan/zoom, with that frame's own window/invert. Mono Reset restores identity camera and the current record's window/invert. Colour initial/replay/Reset omit SetWindow and SetInvert entirely. Colour geometry remains supported without extending native RGB math.

## Entry points, values and controls

Actual toolbar Rotate and both flips route remotely before local state mutation. Fit preserves the existing internal local activation exception for AC35, while remote user Fit routes through desired replay. Reset and zoomCentre likewise route remotely before their local/link branch. Existing key dispatch reaches these same functions or actual toolbar listeners. Local camera, window and linked-cell state are not used as remote desired state and are not copied by this path.

Zoom multiplication rejects nonfinite/nonpositive factor, resulting zoom or pan candidates before replacing camera or queue authority. It introduces no local0.05-to40 clamp. Finite candidates above40 go to native validation, and underflow-to-zero is rejected. Camera and Pan scalars remain f64 through the existing packer/parser. Window centre/width remain packed f64 and are narrowed once by native finite_f32 before VOI validation. This implementation does not add unnecessary f32 rounding to camera values or bypass native representability/full-rank refusal.

CPU source controls register the real toolbar statements, use actual extracted page functions and real packCommands, and assert complete replay bytes. They cover separate Fit/current angles, five-event batching, preserved local state/links, refusal followed by full window replay, pending-window preservation until send, native CSS mismatch, current navigation refusal, colour zero-presentation batches, mono explicit-invert Reset, invalid zoom preserving a queued choice and stale generation/intent/busy-show refusal. Source reuse and frame-step golds now assert equivalent complete replay rather than the former shorter packet. The handoff distinguishes the two semantic mutations from fixture/type setup failures and reports72 page controls/static checks. These are attributed author receipts, not executions by this reviewer.

This source slice does not establish physical shape, corners, canvas retention after refusal or complete remote controls. The subsequent matched native/browser run must check those outcomes. Scope B anchored gestures, W/L, source catalogue UI, preset and invert entry points remain explicit unfinished work. No whole F-202 or sprint acceptance is implied.

Read-only exact Git source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
