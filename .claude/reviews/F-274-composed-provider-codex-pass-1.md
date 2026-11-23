# F-274 composed provider independent review, pass1

Full composed-tree verdict: 3 defects, 2 smells, 0 nitpicks, inherited unchanged from the separately reviewed window-link harness. No additional defect, smell or nitpick was identified in the backend/provider/page/documentation/registration delta. The composed feature is not yet source-closed or accepted.

## Exact input and accounting

Reviewed immutable full tree `0e14fb9c8eaabc6bf186e41d815d955c47073228` against reviewed F-202 resolver base `82f0bc5a65388bfc6666b891e397a22d3263b4f8`. Exactly eight paths differ: README, CLI, page.html, preview.rs, auto.mjs, colour.mjs, window-link.mjs and tests/preview.rs. Independently checked that page/auto/colour are byte-identical to the stopped GLM partial89f01131437c95be15431a04165f39b0fcd7c608 and the harness is byte-identical to repair0541be38ac566fac5c9e60a81c5485d4543c69ee. No other base entry changed. Per-path frozen blobs and accounting are in `/private/tmp/F274-provider-independent-accounting.json`.

Read the two composition receipts, all eight diffs, complete harness in its separate review, actual provider row construction/serialization and page row-selection/copy/reset consumers, approved F-274 plan and native test receipts. This is independent review of root/GLM/peer-authored changes. No reviewer-authored production or regression change is being self-approved.

## Unresolved inherited harness findings

The complete findings and CPU evidence are `/private/tmp/F274-window-link-harness-independent-review-pass-2.md`. All remain present in this exact composed tree:

- D1: AC14's faults observation is an unawaited Promise and its checker calls split on it.
- D2: AC9 never judges the required reply VOI function, accepting an otherwise correct observation whose reply function is SIGMOID.
- D3: AC17 does not require prior frame requests to settle before dropping the cache and resetting, weakening the planned cache-miss discrimination.
- S1: AC4 collects but never checks the source corner.
- S2: AC5 never observes the required absent fault on the skipped preset target.

Registration now makes the actual functional harness run, so D1 is an executable integration blocker rather than unused helper code. Backend native tests do not repair these consumer defects. No clean full-feature verdict is implied by the backend observations below.

## Backend function provider

`window_rows` resolves `frame_voi_function(multi, frame)` once for the requested frame, translates the recognized function with the existing function_label and uses empty text on refusal. Pair/explanation reading, position pairing, label fallback, null-slot serialization and LUT explanation collection remain unchanged. Unknown function refusal no longer discards an otherwise readable pair list. Every resulting numeric row receives that same frame-resolved static function and push_window_rows serializes it through the existing escaped-field helper. No second function formula or resolver is introduced.

Scan and inspect share this row provider, so the fn field reaches initial frame0 listing and later requested-frame listing. The existing shared resolver preserves per-frame, shared and permitted top-level lookup, absent-function LINEAR default and unknown-code refusal. The fn addition does not change native draw policy, stored samples, colour conversion or the CPU presentation arithmetic.

New tests use literal expected JSON rows for absent LINEAR, explicit LINEAR_EXACT, SIGMOID and unknown empty fn. They verify both direct scan rows and an actual HTTP inspect response. The per-frame fixture retains the prior enhanced builder's default behavior for existing tests while allowing an independently declared LINEAR_EXACT/SIGMOID pair for the new two-frame control. Each frame's expected center/width/function is literal. Existing complete-row expectations gain the appropriate fn field without dropping previous center/width/explanation/label checks. The test-only fixture producer does not consult the function resolver to derive expected output.

Inspected old-provider RED: both new tests compile and fail semantic exact-row comparisons because actual old JSON lacks fn. Own exit101 is recorded, followed by new-provider two-test green0, complete preview154 green0, value24 green0 and clippy0 in `/private/tmp/F274-provider-native-controls`. These are coordinator-executed observations. The reviewer did not run Cargo or treat setup/compiler failures as semantic controls.

## Page, colour and auto consumers

copyWindow follows the approved priority: existing explicit override, offered preset, colour file-state copy, then monochrome numeric file/auto state, otherwise no target mutation. The same-kind/drawable/active-source guards remain. Every successful target choice increments its window choice, clears its draft and requests its own frame. Invert and geometry are not written. A refused numeric source leaves target state intact. Manual copied windows clear preset/index state and carry the source pair/function rather than a target list position.

fileWindowNumbers reads the effective source row and its fn from windowInfo/effectiveIndex, with the existing pending-list policy. Auto requires the existing series entry and preserves its original center/width text while checking numeric finiteness and positive width. It assigns LINEAR_EXACT to the pooled automatic pair. The function does not derive a new numeric window or read the last drawn function. Empty/missing row fn refuses rather than defaulting through knownFunction. Normal serialized nonempty fn values are limited by the recognized backend enum.

The frame-list detection remains the original center-based windowsPerFrame policy. A partial/malformed Frame VOI macro containing only a changing function but no required center/width can be accepted by tolerant readers yet remain outside that detection. That is not counted as a new standard-conforming macro defect here. Broader tolerant-shape coverage is not established by the current two-frame fixture. The reviewed valid per-frame fixture has complete own center/width/function groups.

colour.mjs changes only the monochrome linked Reset state assertion to null source plus copied40/400/LINEAR/manual target, preserving its exact existing canvas expectations and unchanged colour-state Reset controls. auto.mjs captures the source series pair before Reset, waits for the expected copied full line and compares the final target line with the source pair labelled manual. Its guard still distinguishes the two own series windows and checks the original target display and linked drag. This replaces the old target-own-auto Reset rule expressly superseded by F-274 rather than removing its checks. Those runtime branches remain unexecuted by this reviewer.

Page-contract pins now forbid index copying, require the record helper, empty-fn refusal, series lookup inside the helper and original pair fields. The updated tooltip sentence is explicitly pinned. Reset still calls the common copy path. Existing series-window text ownership checks remain, with only their old target-own-reset comment/error meaning revised to the approved numeric rule.

## Documentation, invocation and limits

README replaces the obsolete list-position and target-own-auto Reset statements with the new numeric source pair/function, unavailable-source, preset/kind and target-invert rules. It preserves ordinary source loading and geometry descriptions. CLI registers both the CPU desired-contract arm and the explicit functional `--browser --viewer` arm. The supplied binary path uses the same CARGO_TARGET_DIR/default release location as the native viewer build convention. A CPU success cannot alone satisfy the functional registration, since commands are chained with && and the functional flag is explicit. No gate is removed or weakened.

No Cargo, browser, guard, security/CSP check, probe, performance, memory or encoding acquisition was executed for this provider review. Own additional work was immutable Git/source and receipt inspection. No tracked source, index, canonical record or artifact was changed. Fresh matched native/browser execution, remaining harness repair/review, feature acceptance and external blockers remain separate. No merge or acceptance approval follows from this report.
