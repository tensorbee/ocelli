# F-202 pointer camera browser preflight, pass 1

Result: 1 defect, 0 smells, 0 nitpicks. Add a physical Reset discriminator before accepting this draft's final Reset observation.

Reviewed external `/private/tmp/F202-pointer-camera-browser-draft.mjs`, SHA-256 `9c6985271ad58073f2250fe76e67f4e6e89253495fe38d492b39c618badb6132`, against canonical remote-display.mjs in accepted `6f2a60eeda6a77b31f27d7fefb85c937c7d9b35e` and intended product B1 repair `03af39b71a0fb0e2cb01c684ce7a7f018e306ae8`. The draft's relative imports require installation at its stated canonical location before running. No execution was performed.

## D1. Final Reset quadrant gold also holds before Reset

After the50/20 pan and three anchored zooms, the existing four canvas-quarter points still lie in source B's original four quadrants. At the stated668-by609 extent, initial side609 and left29.5 become approximately822.06 side, left48.9 and centre459.9/384.8 after the anchored zoom. Quarter x positions167/501 and y positions152.25/456.75 still sample0/64/128/255. Therefore the final cameraQuadrants identity wait can pass immediately using pre-Reset pixels if Reset is a no-op.

Add an original-margin pixel after Reset alongside the quadrant gold. For example, reuse the prior right-margin probe `x=.75*w+.25*side`, `y=.25*h`: approximately653.25/152.25 at that extent. Initial/reset source bounds end at638.5, so expected opaque black is0. The pre-Reset zoomed square still covers that point in its top-right64 quadrant. This directly distinguishes physical Reset without reading owner.camera or changing a tolerance. Keep the existing source extent/side-margin preconditions.

## Verified probes and sequencing

The real tool button and mouse down/move/up drive pan at canvas centre by50 CSS pixels right and20 down. DPR1 and explicit DOM/native extent equality establish CSS equals device for these golds. The literal square source has side=min(w,h), initial left=(w-side)/2, and asserted8<left<50 keeps the chosen50-pixel movement discriminating.

At left+25 and .75h, the original bottom-left128 moves to black after the new left edge advances50. At `.75w+.25side` and .25h, the former right margin becomes top-right64. At .75w/y10, the original top-right64 becomes black because pan moves the top edge down20. A missing pan cannot satisfy these three changes. The helper reads actual opaque pixels from the attached visible current pair canvas, not model pan values.

The real Ctrl-wheel input occurs at the viewport quarter point, after capture ended. Each negative10 wheel delta supplies exp(.1), with k=exp(.1)^3. For initial pan50/20, the requested native CSS anchor formula gives `Pnew=P+(1-k)*(C-A-P)`. The derived zoomLeft depends only on input extents/actions, not owner.camera. The midpoint between zoomLeft and the preceding pan-left must now be bottom-left128, rejecting no zoom. The point at zoomLeft/2 must be black, rejecting centre-anchored zoom. At668-by609, a centre zoom places its left edge around negative9.5 and would paint128 at that second probe. The asserted margin/gap and source-pixel-width condition keep these samples away from the transition rather than relying on new antialias tolerances.

Asynchronous publication waits use physical expected pixels, current published frame0, no frame failure and the exact canvas in an unhidden wrapper. Except for D1, consecutive pre-action pictures do not satisfy the corresponding post-action probes. Pointer source B is selected through the preserved actual Show local/fetch/Display sequence, with matching synthetic UID and the previously checked unit-square LINEAR_EXACT0/64/128/255 bytes. Control is released in finally. Decode counts and page errors are checked after the whole new segment, and existing context/global nested cleanup remains intact.

This source proves a meaningful proposed real-input observation, not actual browser success, transformed/DPR2 acceptance or all B1 obligations. The existing unit controls separately cover transformed coordinates and DPR2. No native source, fixture, camera arithmetic or tolerance changes are requested.

Read-only source preflight. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
