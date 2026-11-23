# F-274 composed provider independent review, pass2

Verdict at exact `2d92a9a712d9092a88c23d883dc76be0b54437c3`: 0 defects, 1 smell, 0 nitpicks. All prior harness3D/2S are repaired. The sole remaining smell is the new LLD paragraph's unqualified no-pair statement, not a production or harness failure.

Input delta against `0e14fb9c8eaabc6bf186e41d815d955c47073228` is exactly `docs/lld/viewport.md` and `examples/folder-viewer/tests/browser/window-link.mjs`. Production page and native preview bytes are unchanged from the separately reviewed provider. This pass reuses that source review by exact identity and does not qualify its artifact by inheritance alone.

## S1: Qualify the no-pair LLD sentence for monochrome numeric copying

The added viewport paragraph says: "If the source's record names no usable pair, the other viewports keep their window." The approved colour file-state branch deliberately has no numeric pair and copies its state, clearing a copied override on a colour Reset. The general sentence therefore promises unchanged target windows for a case that intentionally changes them.

Qualify the sentence as a monochrome source or the numeric file-window branch. Preserve the colour-state exception already accurately documented in README. No product change is requested.

## Prior harness repairs

D1: cross-kind observation now awaits Promise.all over four actual cellFault calls. The checker requires an actual array of length4 containing only empty strings, explicitly rejecting a Promise, absence or missing/nonempty observations. It no longer throws split on an unsettled property.

D2: the real reset observation checker now requires the reply's x-ocelli-window-function to equal LINEAR_EXACT, independently of request function and center/width. Its new wrong-reply-function control is semantic, with a valid baseline.

D3: the actual per-frame-source wait now requires frame1, its own frameWindows, no source mainBusy and inflight.size0 before cache invalidation. The next Reset still records the source's own request and the copied target request. This restores the planned idle-cache-miss setup rather than adding a delay.

S1/S2 from the previous harness pass: the drag checker now validates sourceCorner against the same actual override pair as the target corner, and preset availability now observes and rejects a skipped-target fault. Their new baseline and stale-corner/nonempty-fault controls target the corresponding actual CASES.problems functions.

The two unused identifier removals are appropriately local and do not change cleanup or fixture semantics. Existing ownership, explicit CLI mode, navigation, source activation, synthetic SOP consistency and pure page-logic controls remain unchanged. Progress logging does not affect verdict aggregation. No tolerance, baseline or gate change is present.

## Independent CPU review and evidence

Independently executed the frozen actual CASES source and the new browserConsumerControls in one VM realm with explicitly labelled fake page dependencies. The actual AC14 run now returns four settled empty faults and its actual checker is green. All new valid-baseline/wrong-reply-function, unsettled/missing/nonempty-fault, stale-source-corner and skipped-target-fault controls pass as intended. Script `/private/tmp/F274-harness-independent-repair-check.mjs`, own0. This proves bounded harness-consumer behavior, not browser/product rendering.

An initial reviewer diagnostic incorrectly placed CASES and its assertions in distinct VM realms. Strict array prototype identity made its baseline assertion fail before the intended control. That diagnostic setup was corrected by executing source and assertions together in one realm. The initial own1 is not counted as a product defect or semantic negative. The restored own0 executes the actual unchanged authored control body.

Coordinator receipts separately record node syntax, full default CPU selftest and scoped ESLint own0 at `/private/tmp/F274-composed-functional/harness-repair-results.json`. The reported first actual-browser failure from the prior unawaited-Promise tree is retained separately. Neither that runtime failure nor a later in-progress rerun is represented as full acceptance in this source verdict.

No Cargo, browser, guard, security/CSP check, probe, fixture encoding, performance or memory acquisition was executed by this reviewer. No tracked file/index/canonical record was edited. The partial malformed function-only Frame VOI macro boundary from pass1 remains explicit, without a new standard-conforming input claim. Final matched runtime receipts, remaining feature acceptance and external blockers remain separate from this bounded source/test review.
