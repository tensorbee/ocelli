# F-202 B2 window and presets independent review

Result: 1 defect, 1 smell, 0 nitpicks. Repair the active-cell preset consumer before acceptance.

Reviewed immutable tree `fcbc9b9c6fec4e1e46e021153c8678b3cf74b235` over `592dbe8f27b184db6411acf5f17366b710e9f84f`. Exactly page.html and page-remote.test.ts change, blobs `88e611eacf07005c44ac5edfeb14f89b3f800572` and `0054d9caaf4c6fa7874d5013f49e69b1a8594499`. Read the handoff, canonical source-catalogue/controls clarification and existing input notes. Prior pointer browser, native providers, workers and protocol remain byte-identical to the base. No execution was performed.

## D1. Leaving the remote cell keeps its preset buttons visible

remoteSyncPresets intentionally selects rows only when the remote owner's viewport is active. However, actual setActive at page.html:9680 calls syncControls and then remoteSyncViewportChrome. When switching from a remote cell to a local cell, syncControls takes the local path and syncWindowList takes its local path, neither synchronizing remote presets. remoteSyncViewportChrome(local) returns before its preset sync. The prior remote rows therefore remain visible for the inactive source. Their callbacks correctly refuse because owner.vp is no longer active, but the user is left with visible controls that do nothing and describe the wrong active source.

Synchronize preset visibility at the common active/control transition for both remote and local branches. Keep the catalogue and source owner alive for the still-displayed inactive remote cell. Switching back must restore its rows without native requests or changing the local window state.

A concrete actual-function control can begin with published({fixturePresets: RELAY_PRESETS}), whose visible rows are exactly `1 Bone` and `2 Lung`, add a second local fixtureViewport(cell1), and install actual setActive/syncControls/syncWindowList/remoteSyncPresets rather than leaving the harness's syncControls mock. Stub only unrelated existing painter/check helpers. Call actual setActive(1), require remote list hidden with zero children and local window rows restored. Invoke the saved old remote button and require no RAF/native post. Call actual setActive(0), require the same two source rows restored and unchanged catalogue generation, with no additional worker/decode traffic. The frozen source fails the first hidden/empty assertion. This is a source-traced failure recipe, not an executed diagnostic receipt.

## S1. Unknown current facts are labelled as colour

setTool('wl') at :4106 and chooseRow at :6692 use `facts?.kind !== 0` for colour refusal. During ordinary mono navigation, facts is cleared before the new Show, so null facts take this colour arm. A real W/L tool click or number key then reports colour unavailable despite the currently displayed mono image and no current colour disposition. Preserve navigation and distinguish missing/current-publication readiness from actual kind1 colour. A temporary current-frame wait before colour classification, or an explicit kind1 test with the appropriate readiness gate, keeps the named refusal honest. No incorrect batch is posted today, so this is a presentation/classification smell rather than an applied-window defect.

## Verified catalogue and lifecycle behavior

The page catalogue validator has at most3 exact five-key rows, unique known IDs, exact constant labels, LINEAR and finite f32 centre/width with width>=1. Numeric values come from native metadata rather than a JavaScript preset table. The native/decode source owns those values. Generation is captured before catalogue validation, so invalid metadata releases the actual acquired generation. Cancellation/release/destructor clear rows and their generation, old detached callbacks require exact live owner and active viewport before use.

remoteCatalogue checks source ownership and captured decode generation against the pair. The apparent old-stage assignment-before-owner-check is not counted as another defect: the real worker serializes stage responses, page onmessage consumes its one-shot pending entry synchronously before calling remoteStageReply, and that callback has no await. The existing renderer-WASM hold does not reorder decode-stage callbacks. No reachable newer-ready/older-stage-finalizer reorder was identified. Stale button callbacks and changed source UID are separately guarded.

## Verified preset, W/L and refusal behavior

Actual remote buttons and number keys choose the current native row. ApplyPreset is emitted for first dispatch, with its token held only on the queued batch. Camera/invert coalescing preserves that pending token and numeric candidate. New numeric W/L explicitly replaces it. The sole persistent logical window is still committed only after send. Following native refusal, replay uses the sent numeric pair rather than assuming ApplyPreset applied or maintaining a second persistent preset/window owner. Reset and frame entry supply their own explicit window and retire an unsent preset token.

W/L reuses the existing captured gesture/source/frame/intent/choice fencing and bound CSS mapping. Its origin comes from a qualified pending pair or sent window. The allowed sensitivity mapping changes width by native CSS dx and centre by negative native CSS dy. Candidate normalization uses Math.fround once to match native f32 window domains, allowing representable positive0.004 for LINEAR_EXACT/SIGMOID while refusing zero, f32 underflow and LINEAR below1. There is no0.01 minimum or two-decimal rounding. Invalid input leaves queued authority unchanged, and the existing complete replay/oneRAF/qualified ACK pipeline remains intact.

Invert changes the remote desired scalar and explicit replay, not local vp.invert. Actual colour W/L, preset and invert attempts with known colour facts name their unavailability and enqueue no geometry or Presentation batch. Colour geometry/Reset remain supported. The1:1 button/backslash and cine button/Space use their exact approved named refusals before local play/camera mutations. Region/measurement tools remain explicitly unsupported.

The tests include actual toolbar/preset/number-key routes, malformed catalogue cleanup, ApplyPreset versus numeric replay, stale preset ACK supersession, f32 small-width controls, transformed DPR1/2 W/L, local/other-cell/link isolation, colour no-post refusals, source A/B callbacks and local inspector provider isolation. The author reports102 units/static checks and semantic ApplyPreset/floor mutations. Those are attributed receipts, not runs by this reviewer. D1's actual active-switch composition is missing. Existing profile-pan expectations are preserved while replacing the now-supported W/L refusal with still-unsupported wlregion.

Actual native preset pixel values, browser reachability, W/L/invert pixels and full feature/sprint acceptance remain separate obligations. No physical proof follows from synthetic native-shaped catalogue rows alone.

Read-only frozen source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
