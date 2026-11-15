# F-241 frame and geometry clarification, independent design pass 2

Reviewed 2026-11-15. Author: root Codex coordinator. Reviewer: independent Codex agent review_f265.

Disposition: the bounded clarification is approvable for GLM implementation. Counts: **0 defects, 0 smells, 0 nitpicks**. Pass1 D1 is resolved. No new operator decision is needed. This is not product repair or feature acceptance.

## Exact source and delta

Current worker plan `/private/tmp/ocelli-s48-f241/.claude/plans/F-241-design.md`, SHA-256 `2f27521aa6039eba71719c39b88265ff434a856508fcd2ee6191fdc51e949030`.

Compared its complete bytes against retained `/private/tmp/S48-F241-frame-geometry-design-pass1.md`, whose SHA-256 exactly matches the reviewed pass1 identity `909f02135d5a31edfbbeceeb1dab4b3e55c35434ab4f0c4b8f8bc82408fc78ea`. The complete delta changes only the two request-outcome and changed-extent paragraphs. All orthogonal identity rules, existing scope, held-copy control, stale-ack controls and provider-change qualification are unchanged. Final hashes were checked before this report was written.

## Confirmation

The first corrected paragraph now requires each show to retain its own outcome. It explicitly distinguishes a prior resize refusal from the later show's refusal. A show that itself refuses keeps its named rejection. A later show that successfully publishes after a resize refusal keeps that success and coherent current-source state. Callback filtering remains independent of settling the request's own outcome.

The second corrected paragraph accurately attributes the observed named raster-size refusal to resize's private presented acknowledgement. A later resolved show does not by itself prove that its publication failed. It requires the actual descriptor, target extent and separate acknowledgement to be identified, preserves the canvas geometry observation as qualified evidence and forbids inferring a renderer defect from the resize refusal alone.

These two paragraphs now agree with the actual worker and shell branches inspected in pass1. They allow the legitimate sequence resize refusal then successful show, while requiring named rejection and retry when the show's own publication fails. No successful show must be falsely rejected merely because another operation refused, and no actual show failure may be silently represented as success.

The unchanged orthogonal identities directly address the confirmed pass13 defect. Resize selects no sample and cannot retire a current-source frame choice. A newer actual frame choice, accepted source replacement or terminal state retains its existing ownership effects. Geometry acknowledgements remain unable to restore older presentation over a newer accepted effect. The permanent real held-copy sequence still requires canvas5, shownIndex5 and frame callbacks exactly0 then5, with a shared-counter mutation failing that claim.

Existing failed-resize same-frame recovery, newer-show/replacement/close/death stale-ack controls, source replacement range state and old-cine/new-play controls remain required. Provider changes still require a qualified public reproduction proving necessity. The clarification does not widen the public API, private transport surface, size guard, pixel tolerance, budget, gate or worker policy. No additional security or benchmark scope is introduced.

GLM may implement this clarified scope after coordinator staging. The actual pass13 defect and separately qualified changed-extent observation remain open implementation/review work. Fresh independent consumer review and the complete standing whole-story acceptance inventory remain required. No unimplemented Part10, library control, folder consumer, benchmark, corpus or integration work is accepted by this design approval.

Only read-only delta and hash inspection ran, exit0. No tests, browser, GPU, build, product/plan/index change, staging or delegation occurred. Only this unstaged canonical report was written. The browser slot remains released. No patient data, corpus/data, F-273 plan or prohibited source was accessed.
