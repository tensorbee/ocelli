# F-241/F-267 publication amendments independent review, pass1

Verdict: 1 material consumer-coverage defect, 0 smells, 0 nitpicks. The coherent painted-identity policy is sound, but these amendments are not yet sufficient as complete publication-contract closure. The finding is a pre-existing consumer mismatch exposed by explicitly extending the policy, not a new source edit introduced by the prose.

Read the two proposed coordinator appendices in canonical F241/F267 plans. Their SHA256 identities at review are `aa0bcc527ef500216a643b25a5919859e9f3beec3c4f31eb6d6d7bf52fbe575d` and `ffcf8433c0b765d17f2ac31323e0a215b37e8a6df763343aed6e76f0e3f3b65f`. The root held these texts stable. Source context is the previously reviewed ordinary/video publication path through96033/bd5a. Read HLD boundary/data path and worker protocol, viewport publication/frame-source LLD and README corner claims. No new executable work was performed.

## Policy assessment

Keeping image identity, acquisition facts, committed window label and actual retained pixels together is the stronger and internally coherent publication model. The HLD's frame-id/metadata handoff and the viewport's source-owned samples/geometry support associating facts with the data being shown. They do not independently mandate the exact example-page pending-label policy, so this remains a deliberate project compatibility amendment, as the text says, rather than a falsely cited normative HLD command.

The proposed text explicitly revises the conflicting F267 AC11 expectation instead of pretending the old browser test passes. It retains per-frame acquisition precedence/values and no-facts scan fallback, changes no pixel tolerance and requires qualified held file/frame admission and a physical retained-canvas witness. The original failure should remain recorded. Classic formatting and MR field checks must remain positive controls after repair.

The actual source already has the common accepted identity: adoptGrey assigns shownFacts and paintedImage only after a qualified draw, paintOverlays selects displayedImage and matches its own file/frame facts. Therefore the observed pending Image3/Frame3/Thickness4 tuple is coherent frame2, followed by coherent frame3/Thickness5 after release. That source behavior predates F279. The amendment's treatment of that observation is reasoned and not a product fix made solely to erase a failed test.

## D1: Pending region interactions are not bound to the retained identity

The expanded contract leaves an important visible-image consumer unresolved. onPointerDown requires displayedImage and converts the pointer using retained painted geometry through clampedImagePoint. It arms wlregion over those visible pixels. On release, however, applyRegion selects currentImage(vp), the navigation intent, rather than the accepted painted image. During ordinary targetB pending while paintedA is retained, the real region gesture drawn on A can POST B's file/frame with A's rectangle. Once B's region result returns, the current ownership predicate can accept it and commit B's extrema while A was the image used for the user's selection. Changing only corner expectations does not test or define this combination.

This is a concrete source composition, not a request to run another broad gate. It requires no fabricated malformed data: hold B's exact preview after a real A paint, keep B selected, make an ordinary region drag on the retained image, and observe the existing currentImage-based request. Distinct A/B intensities and dimensions should make an incorrect source/rectangle combination visible. Existing F279 settled-image region controls do not cover it, and the published-identity metadata tests do not cover pointer routing.

Add an explicit pending-interaction ruling and desired-contract control before calling the common publication contract complete. Either bind that image-derived gesture to the actually painted image with proper current ownership checks, or deliberately refuse/defer it while the drawable selected image differs. Do not blanket-return for every displayed/current mismatch before the undrawable-image notice: F279 AC8 intentionally arms a region after selecting an undrawable source with retained dimensions, and requires its exact NO_WINDOW notice before choice mutation or request. Preserve that case and ordinary settled colour/mono behavior. Window-link propagation should continue to follow an actually committed source choice, not synthesize a new identity from the corner rewrite.

This finding does not argue for replacing coherent labels with pending scan labels. It argues for qualifying the remaining image-derived consumer against the coherent identity policy being adopted. It should be named in the amendment or an explicit linked follow-up repair record, with completion blocked until its required behavior is decided and verified.

## Other bounds

Readout, marks/measurement drafts and reference-line scheduling generally already bind displayedImage or recheck it, unlike the region path above. Their existence is supporting source context, not new actual-browser evidence. README's shown-frame acquisition wording is compatible with the new policy, though its generic current-image phrase should be interpreted as the displayed image. No claim that every consumer has been exhaustively tested is justified by the proposed corner fixture alone.

No files were edited, no index was changed, and no Cargo/native/npm/browser/security/guard/probe, encoding, memory or performance task was run. The amendments have not received unconditional closure approval from this review. A repaired corners browser test remains future evidence, and whole-feature and sprint acceptance remain separate.

## Assessment of root's proposed pending-gesture repair

Root proposes checking the selected source's undrawable kind first, preserving AC8's NO_WINDOW notice, then discarding a region gesture before choice/library/fetch when displayedImage differs from currentImage. This is a sound minimal policy for the exact heldB interval and avoids applying A's visible rectangle to B. Silent discard leaves the existing loading state unchanged and does not fabricate a source window.

The same D1 also needs gesture-start ownership. A region can begin on paintedA, then pendingB can physically publish before pointerup. At the final apply call both displayedImage and currentImage are nowB, so the proposed end-only check passes, although the stored first corner was converted in A's geometry. Capture the painted image in drag.region when the gesture arms and require it to remain the same accepted source before applying. The selected undrawable refusal should retain its first position. Add a control for publication during an armed gesture in addition to holding B throughout it. This is one source/geometry-ownership defect with two schedules, not a separate finding count.
