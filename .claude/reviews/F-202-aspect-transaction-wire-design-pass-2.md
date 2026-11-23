# F202 aspect transaction and wire design review, pass 2

Disposition: 0 defects, 0 smells, 0 nitpicks. Pass1 D1 is closed by the bounded publication-eligibility addendum. This approves the design clarification only, not its unimplemented native/worker/wire consumers or any runtime acceptance.

Reviewed draft SHA256 `ff01666e4a2648282381d60a91a23ab4debcfcb61a99ec2b027c8b19ad39d676`. Exact content preceding the new Worker publication eligibility section, with its original final newline, hashes to pass1 `cc80be011e45a75db5d2cf51526204953ed4acdc87c8c65724c7d4f71c59027a`. The original transaction, fixed32 wire, ownership/map/bounds and acceptance obligations are therefore byte-identical.

The new rule starts every actual cold/resident publication disarmed, arms only after its own successful specialized native transaction, and disarms before an admitted current operation can fail. Selection admission also retires the arm. Crucially, envelope-invalid/stale/unowned packets cannot clear a newer publication. runSettle must check this arm and every prior qualifier before any publisher. A successful settle retains the arm for normal repeated refine/final use, while new show/source/release retires the complete record.

One boolean on the existing immutable publication is sufficient because the worker serializes these synchronous native operations. A refused same-frame transaction cannot reuse an earlier arm. No new revision counter, ACK, public command or scheduler is needed. Page exact-status/choice fences remain independent requirements, not substitutes for the worker check. The five direct consumer controls discriminate pre-transaction and failed-transaction settle, valid recovery, repeated successful publication and an obsolete failure that must preserve the newer arm. They do not claim spontaneous FIFO transport reordering.

No further material issue was found in the bounded delta. Actual implementation must still prove adopted-payload identity independent of cache residency, atomic command/map refusal, unchanged fixed76 facts, exact32 wire readiness and source/frame matching, fresh memory views, no new proportional command-path allocation, and real nonsquare canvas behavior at matched artifacts.

Own work: read-only text/hash review. No product/index changes, feature execution, native/browser/build/test, GLM, measurements/security checks or subagents.
