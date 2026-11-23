# F-202 shared resolver source review, pass2

Verdict: 0 defects, 0 smells, 0 nitpicks in the repaired bounded component. Pass1's1D/2S are addressed in source. Runtime mutation receipts remain separately owned by the coordinator. This is not full F-202 acceptance or permission to merge.

## Exact input

Reviewed final frozen full tree `82f0bc5a65388bfc6666b891e397a22d3263b4f8` against prior reviewed tree `9f57a3707e4e0f4f06727d14a0e249a7c718fab0`. The delta is exactly four paths:

- `crates/ocelli-dicom/src/frame_presentation.rs`
- `crates/ocelli-dicom/tests/frame_presentation.rs`
- `crates/ocelli-dicom/tests/frame_presentation_narrowing.rs`
- `examples/folder-viewer/tests/preview.rs`

The initial repair freeze was `fd0a777872b1acc7b57370eddc3634bbf32a5057`. The final freeze differs only by selecting the existing `block_from` helper for `async function showIndex(`, because `function_body` requires an ordinary function declaration. Independently checked both helper implementations and the exact final delta. The cache assertion remains scoped to the real showIndex body. All were read from immutable Git objects. Reviewed the coordinator's source investigation `/private/tmp/F202-preview-base-contract-investigation.md` and the frozen page consumers used by the repaired assertions. No component implementation outside documentation changed in this repair delta. No coordinator-authored test was approved by proxy from its reported result. The new test source and literal expectations were inspected independently here.

## Prior findings

D1 is repaired. The contradiction fixture now contains actual top-level slope3, intercept0, center40, width400 and SIGMOID. The test explicitly verifies all five top-level attributes from the metadata before invoking the resolver. Frame0 has a conflicting rescale/function, while frame1 has a conflicting rescale, center and function. Existing per-frame expected values are retained. In particular a window reader incorrectly choosing a present top-level center now returns40 instead of frame1's2000. The separate shared/per-frame/top rescale ladder remains intact. This repairs the missing stimulus without claiming that resolver attributes alone prove decoded byte or browser acceptance.

S1 is repaired. The narrow comment now acknowledges finite-f64 DS overflow into f32 and names the resulting Attribute refusal. S2 is repaired. The enum and frame_rescale documentation now distinguish unreadable/unrepresentable numeric attributes from readable half-pair and unknown-function policy refusals. Production error behavior remains unchanged.

## Independent narrowing-test review

The new two-test file reads both compact decimal and position-paired APIs, using independent literal binary32 expectations. Its synthetic metadata uses a valid Number of Frames and a top-level Window Center, deliberately exercising the permitted fallback. Expected values are not generated through the old helper, a product cast or the implementation under test.

Independently checked the expected cells with exact rational arithmetic, not floating-point casting. At2^24, the spacing is2:16777217 ties to16777216 with bits0x4b800000, while16777219 ties to16777220 with bits0x4b800002. The corresponding negative expectation has the sign bit set. The minimum subnormal is2^-149. 1E-46 is below half of it and rounds to zero, while1E-45 lies between half and three halves and rounds to that minimum subnormal. Negative controls retain their zero/subnormal sign. Literal signed-zero expectations match the preserved signed-zero parse/narrow contract.

The largest finite binary32 is2^128-2^104 and its overflow rounding boundary is2^128-2^103. `3.402823466E38` lies inside the maximum-finite rounding cell. `3.402823568E38`, `3.5E38` and its negative exceed that magnitude boundary. They remain finite as f64 and fit the16-byte DS limit, so the explicit Attribute refusal expectations are meaningful and exercise the post-narrowing checks. Exact independent arithmetic receipt: `/private/tmp/F202-independent-narrowing-rational-checks.json`.

These tests cover both public numeric-reader routes and fail if their results differ. They do not alter a tolerance or substitute old/new equality for an independent expected value.

## Preview source-contract repairs

The cine test now permits the existing video dispatch while retaining ordered checks in the actual fileInterval body: slider override first, video dispatch, same-file guard, Frame Time kind, numeric read and positive finite interval. Its original complete stepInterval priority and sameFileNext checks remain. The offered expression retains the ordinary-image condition alongside the video condition, and the actual syncCineLine body must still connect offered/useSlider to the disabled state. Existing ordinary timing status and fallback assertions remain.

The visibility test now distinguishes hidden retirement from visible resume in the actual handler. stopPlay and video release must occur in the hidden half, probeActive in the resume half, and the video show request remains conditional. The other file-identity, cache, copy-before-open, selection/focus probing and changed-file assertions are retained. An occurrence of probeActive solely in the hidden half cannot satisfy the repaired check.

The series-auto test scopes the former page-wide full-range-window prohibition to the actual auto-window eligibility, state and UI functions, while explicitly preserving video's distinct colour-range fact. It still requires original-text transport in askSeriesWindow and seriesHeader. Numeric-conversion exclusions now inspect those transport/storage consumers instead of forbidding unrelated arithmetic elsewhere. The main render fetch still has to follow ensureSeriesWindow and use the exact owner/purpose qualification. The showIndex cache gate still refuses cache reuse for series-window waiting and adds the already existing video exclusion. Existing request identity, per-series job/cache, reset, Auto-row and response-derived-label checks remain. The linked Reset contract was not silently replaced as part of this base repair.

These are scoped static source contracts, not browser observations. Their specific old page literals had already been made stale by the unchanged video page integration. No ordinary-image product behavior was modified here. Additional coordinator mutation execution should target the retained protections, such as removing the same-file guard, moving the resume probe or reversing the ensure-before-fetch order, and require named semantic failures.

## Verification and limits

Own execution was limited to read-only Git/source inspection and the exact-rational expected-value calculation. No Cargo, browser, security/CSP check, guard, probe, fixture encoding, timing, memory or performance acquisition was run. No tracked source, index or canonical record was changed.

Coordinator receipts now record11 resolver tests,2 new narrowing tests and152 preview tests passing. Inspected the two actual semantic negative logs: the precise top-level-window/function preference control compiles and fails the named per-frame expected-function assertion, and removing post-cast finiteness checks compiles and fails the overflow Attribute expectation with actual Ok([inf]). Both return101, followed by restored green0. Receipt: `/private/tmp/F202-root-resolver-repair/mutation-results.json`. These are separately executed coordinator observations, not reviewer runs. Prior compile/fmt setup failures remain diagnostics, not semantic negative evidence. This report closes the identified source/test findings only. Full remote-route acceptance, final reviewed composition, artifact verification and outstanding external acceptance remain required before completion or merging.
