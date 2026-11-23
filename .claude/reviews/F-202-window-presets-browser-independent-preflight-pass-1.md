# F-202 B2 window and presets browser preflight, pass 1

Result: 2 defects, 0 smells, 0 nitpicks. Correct the undefined error-array reference and Bone byte gold before execution.

Reviewed `/private/tmp/F202-B2-browser-draft.mjs`, SHA-256 `4e0fd351cfe3175337e1b61c1dedec368f53f110a4f88ac8a07c50c919542607`, against the prior21d4 pointer browser and intended production B2 `fcbc9b9c6fec4e1e46e021153c8678b3cf74b235`. This is external draft source with intentionally canonical-relative imports. No runtime execution was performed.

## D1. Undefined aspectErrors reference aborts the new W/L case

At line630 the added segment asserts `aspectErrors`, but this context declares `const errors = []` and captures page errors into errors. There is no aspectErrors binding. The script will throw ReferenceError after otherwise successful pixel assertions. Assert the actual context error array, retaining its post-case placement.

## D2. Bone gold72 ignores the approved grey ramp quantization

The CT frame0 modality value is exactly1000-1024=negative24. For LINEAR centre300/width1500, the normalized continuous value is:

`(-24 - (300 - .5)) / (1500 - 1) + .5 = 426 / 1499`.

Nearest continuous byte would round to72. However, the renderer's approved grey LINEAR/LINEAR_EXACT path uses the pinned1024-entry ramp, documented in colour.rs:417-479. Its bin is `floor(1024 * 426 / 1499) = 291`, and the stored ramp byte is `roundEven(255 * 291 / 1023) = roundEven(72.5366...) = 73`. Intermediate f32 rounding cannot cross either boundary here. Expected72 would reject the correct renderer.

Use73 and document the pinned ramp step. This is a fixture arithmetic correction to existing policy, not a tolerance or renderer change. Preserve the draft's original72 and its preflight finding as historical evidence.

## Verified pixel golds

The same ramp preserves the other CT expectations: soft40/400 has bin349 and byte87, lung negative600/1500 has bin905 and byte226. Inversion complements the ramp position, giving168 for the soft result, and Reset restores87. The actual CT catalogue buttons/number keys supply the existing native windows, without a JavaScript numeric preset table in product code. Native labels match `1 Soft tissue`, `2 Lung`, `3 Bone` in the source catalogue order.

Source B is unit-square MONOCHROME2 with source bytes0/64/128/255 and LINEAR_EXACT127.5/255. The real40/negative20 CSS W/L movement at this DPR1 equal-extent view uses speed255/200=1.275, giving centre153 and width306. Normalized LINEAR_EXACT becomes x/306. Ramp bins0/214/428/853 produce0/53/107/213. Complemented ramp positions produce255/202/148/42. In particular, the last inverse42 is justified by the pinned ramp rather than subtracting the already rounded213 byte or rounding continuous42.5. These supplied W/L and inverse golds are correct.

## Actual inputs and wait discrimination

Preset selection uses an actual visible remote-presets Lung button and real3/1 number keys, after blurring the preset button. Playwright actionability remains in force, with no force click or direct function substitute. Actual browser execution must still establish panel reachability. Sequential expected pixels differ from their preceding canvases:87 to226 to corrected73 to87 to168 to87. Thus no-op preset/invert/Reset actions cannot satisfy their new pixel waits once D2 is fixed.

The uniform helper observes the actual canvas in the remote wrapper, then asserts all four quadrant interiors. This CT context has a square uniform source, so its quarter samples remain inside the fitted image. Native frame0/per-frame source and existing visible publication were already established before the new controls. Named1:1/cine cases check their exact different status strings, retain87 pixels and compare local model/decode state. They do not claim a separate count of every command or play timer from the decode observer alone.

The W/L case uses actual selected tool, mouse down/move/up and captured source B. The sent logical pair wait alone is not treated as publication: bottom-right must change255 to213 before all four actual RGBA golds are asserted. Invert similarly waits for an actual0-to255 top-left change, then checks all four channels and alpha. Reset's identity quadrants differ from the inverted prior values, so this Reset observation is discriminating. The local model snapshot is compared around the remote controls, and the unchanged decode list rules out a new sample decode for these redraws. Existing nested browser/context/server cleanup is retained.

These additions do not include a colour fixture, active-cell catalogue repair acceptance, invalid W/L domains or full protocol ownership proof. Those remain covered by source/CPU reviews or future actual-browser obligations, not implied by this draft. The prior successful21d4 browser run on B2 does not execute these added cases.

Read-only source/domain review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
