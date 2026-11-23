# F-202 native aspect transaction independent review, pass 1

Result: 1 defect, 0 smells, 0 nitpicks. The coordinator found the test compile defect below. No production defect found in this bounded slice.

Reviewed immutable tree `f9f54f3e93bca0fac78e4e91964df4ba0921f088` over `3a31e6cf63157614c42a92952be09fd1b91a5a81`, exactly four Rust paths. Product blobs: View `43d051098f72cb9882a3e711c91df9e89ece77ed`, commands `dbbeb6b884b6e9789f28b885baae08aa1c1e4986`, Session `46e698e3a203fca0575d61dc3004806ebaa4d19d`. Read canonical final native transaction/ownership, private wire and publication-eligibility clarifications. Prior design authorship is not implementation acceptance.

## D1. Negative literal's bit assertion does not compile

At viewport/tests/commands.rs:671, `-20.0_f64.to_bits()` negates the u64 result of to_bits rather than taking the bits of negative20. Use `(-20.0_f64).to_bits()`. The literal coordinate expectation is unchanged. Root's first viewport-commands receipt reports own_exit101 on this exact frozen tree and identified this compile error. It is fixture setup failure, not semantic evidence against production or a justification to change a gold or tolerance. Root is preparing a test-only frozen correction.

## Native identity and owner transitions

Session initializes the fixed adopted-payload Option empty and clears it with actual selected-source clearing. Qualified cached commit sets it only after selected commit succeeds. Legacy commits pass through commit_current_frame, which retires old content authority before installing new samples. Real resident adoption records its own epoch/index/content/extent after an actual hit. Configure changes epoch and clears ownership. A selection index change clears payload and identity, so scrolling away and back cannot resurrect it without adoption. Cache eviction/budget/release alone does not clear independently held current samples, correctly allowing their identity to remain usable.

The specialized entry requires the exact saved tuple, current nonzero epoch and selection, actual last_meta viewport/extent, nonempty samples and owned bulk length. It does not use cache residency as authority. Foreign tickets preserve the outstanding slot, while own invalid requests consume it without changing viewport/runtime state. Empty or refused transactions never invoke interaction bookkeeping. Successful nonempty application invokes it once. These checks cover the actual payload-changing seams inspected, not merely a cache flag.

## Candidate transaction and arithmetic

The new viewport path uses parse_all and existing byte/count bounds, copies View and scalar Presentation only after excluding LUT sequences, and applies aspect to that candidate in explicit column/row order with zero index shift. apply_one remains the single native semantic owner. Legacy commands pass their existing scroll candidate, while the specialized path passes None and rejects every Scroll, including0. No stack Vec or complete viewport is cloned on the new path.

Every actual Fit verifies the exact admitted source extent, positive finite CSS dimensions and representable positive physical bounds/fit scale under the candidate's then-current rotation. Thus actual Rotate0 then Fit does not validate against the old source's angle. No-Fit gestures use retained fitted dimensions. Final extent/CSS/map validation and count conversion all precede the assignments of View, Presentation and fitted fields. Failed window/geometry/selection operations therefore discard the candidate without partial mutation. Normal mixed-command parsing/semantics remain the existing path.

View's checked camera reuses the same internal coefficient construction as defensive camera_matrix. It excludes rank-one/centre fallback, checks finite narrowing and tests the widened narrowed-f32 determinant for exact zero. Finite f32 products fit f64, so this introduces no epsilon or conditioning tolerance. The ordinary camera_matrix path retains its full/scaled/rank-one/centre behavior and f32 fallback. validate_fit reuses the existing physical_bounds/axis_scale providers rather than duplicating geometry in Session or JavaScript.

The single scoped too_many_arguments expectation is on the root-authorized private flat wasm ABI only. The internal Session method takes a concrete identity, and no dependency, parser, public command or broader suppression was added. Its actual target compilation remains a separate root check.

## Controls and scope

Source fixtures contain independent exact200x400 and400x200 corner golds, actual reset order, retained Fit-basis pan, extent/domain/narrowing/map/Scroll refusals, empty batch and unchanged viewport state. Session fixtures use actual stack/sample/cache adoption and CPU-seeded buffers, all wrong tuple components, cache eviction, selection retirement, legacy commit retirement, real resident restoration, new epoch, own/foreign ticket behavior and unchanged generation/refining/canvas on refusal. These are source controls awaiting successful compilation/execution after D1's correction.

No worker frame discriminator, publication eligibility, page or physical-browser behavior is implemented by this four-path slice. Sample adoption is not rolled back on presentation failure, and the next worker slice must prevent settle from publishing an ineligible adopted record. No actual canvas or whole-F202 acceptance follows from this source review.

Read-only source/receipt review. No product/worktree/index edits, tests, native/compiler/browser/security/measurement/GLM execution or nested agents. Root's recorded compile failure remains a failure. A new exact test-only bridge and scoped check receipts are required for clean closure.

Compiler D1 history addendum: subsequent coordinator compilation also found that Session's top cfg(test) module did not import FramePayloadIdentity, causing nine unresolved test references. This is a second fixture setup symptom under D1, requiring a test-module import without any production-body change. The original f9 tree must not be described as compiled. The coordinator preserved both failures and supplied frozen test-only repair8ad90 for separate pass2 review.
