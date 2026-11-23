# F-202 camera toolbar browser preflight, pass 1

Result: 1 defect, 1 smell, 0 nitpicks. Strengthen the Fit discriminator before using this source as physical Fit evidence.

Reviewed immutable tree `83e9c98128f8267fb7113452c46089f451fa74a9` over production tree `0c07d10b58e063abebfca5906aa0f465f7a2c3de`. Only `examples/folder-viewer/tests/browser/remote-display.mjs` changes, blob `4c26994d835edb98eaeed84aa807624e9dab16d5`. This is source preflight, not an actual browser run.

## D1. Fit assertion also accepts the preceding zoomed canvas

The added sequence is Rotate, zoom by exp(.1), Fit, Reset. At the stated668-by609 canvas, the literal64-by128 physical source initially fits with scale609/128. Rotate preserves that scale, producing609-by304.5 with29.5-pixel side margins. Zoom then produces about673.05-by336.53, slightly wider than the canvas. Correct Fit at90 produces668-by334.

cameraBounds for Fit samples2.5 percent inside the expected rectangle and far into the expected top margin. Both samples are also correct for the preceding larger zoomed image. Thus a no-op Fit can satisfy this helper immediately using the previous pixels. Current same-frame publication metadata cannot distinguish it, since publishedFrame remains0 throughout.

A straightforward discriminator is Rotate, Fit, zoom, Reset. The Rotate helper still rejects a wrongly refitted rotation using its literal29.5 side margin. At the next Fit helper, expected near-left interior x16.7 is outside the preceding rotated image's left29.5 margin, so a no-op Fit fails. Then pass fitQuarter:true for the zoom helper. Its expected near-top interior is above the preceding fitted image's top margin, so a no-op zoom fails. This changes only action order and requested helper inputs, with no new tolerance or product geometry. Alternatively provide a separately demonstrated discriminating pixel for the current order.

## S1. Page-error assertion precedes the new camera cases

The aspect context's error array is asserted empty before the new controls/source-reuse segment. Add an assertion after that segment too. Otherwise an asynchronous page error from the new work can escape the suite if the expected canvas also appears. Existing nested context/global cleanup should remain unchanged.

## Verified source and arithmetic

cameraBounds derives dimensions solely from the literal64-by64 source and per-frame spacing2/1, the requested quarter/fit-quarter state and requested zoom. It does not read owner.camera or native matrices. DPR1 and canvas-versus-CSS equality were already established for this fresh context. The near-edge inside and distant-margin outside probes are suitable discriminators for Rotate and the current zoom, but D1 prevents treating the subsequent Fit check as independent evidence.

The helpers require the actual pair canvas attached as the viewport wrapper's first child with the wrapper unhidden, publishedFrame0 and no frame failure. Their pixels come from the real transferred canvas through a scratch observation. The physical colour87 follows the existing frame0 rescale/window gold. Parent per-frame cold0/cold1/resident0 source bytes, windows87/128/87, decode0/1 and parse1 checks remain unchanged.

For inverse source A, original quadrants255/191/127/0 map under a positive canvas quarter turn to127/255/0/191. Applying both flips adds a half turn, giving191/0/255/127. These are correct and differ from the prior canvas, so their waits cannot pass on untouched earlier pixels. Source B's0/64/128/255 identity gold differs from that transformed A and tests reset on the retained same worker spawn. Fixed QIDO identities and generated Part10 study/series/instance UIDs agree. Fetching a new selected source goes through the actual validated-fetched state before Display, followed by the actual shown state and pixel observation.

The decode counter comparison checks no extra decode for the geometry actions. It does not by itself count every possible Show, facts or network message, and should not be described as such without the separate unit/protocol evidence. Native/Core/worker code is unchanged by this test tree. The helper's temporary scratch allocations are test observation only, not a proposed render-loop implementation.

No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written. Matching artifact builds and prior controls receipts are coordinator evidence, not runtime acceptance of83e9 by this reviewer.
