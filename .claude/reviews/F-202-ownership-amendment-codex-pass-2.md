# F-202 ownership amendment independent review, pass 2

Result: 0 defects, 0 smells, 0 nitpicks. The final canonical section is suitable for the bounded implementation repair. This is design review only.

Reviewed `.claude/plans/F-202-design.md`, final section `Coordinator implementation amendment, command and response ownership`, beginning line 2795. Whole-file SHA-256: `65355bf4d5f2a38cd2a81c697b2ee03850dcd19f1fa1af6667cb6b071c268802`. This supersedes the one open wording defect in `/private/tmp/F202-ownership-amendment-independent-review-pass-1.md`.

The new direct decode-channel paragraph closes D1. It associates each frame-decode id with its page show id, render intent, render generation and source/load token. Only a current association can deliver a refusal. Source or show supersession, release and paired-worker restart retire the association. Direct facts do not authorize painting and stale direct responses do not update the UI.

The odd frame-decode mapping `2 * intent + 1` and unique even ids for other decode RPCs also prevent a frame refusal from colliding with a stage/status request on the same channel. Both allocators are bounded safe integers and never wrap. The renderer matches the derived id to its immutable current miss, rather than comparing independent decode/render generation counters or applying numeric correlation-id ordering. The unchanged decoder merely echoes arbitrary valid ids, so this adds no decoder schema or export requirement. Current and superseded direct refusal routes should be exercised when the page implementation is reviewed.

The previous clean conclusions remain: packed command transfer and native layout retain HLD 24, initial stage intent permits bootstrap batching, cold-miss/resident alternatives remain valid, publication authority persists through repeated view/refine/final interactions, newer show/source ownership retires it, and F-280 window choice commits at send time without a new acknowledgement. Page load/request checks remain necessary after awaits. Pre-stack replay text correctly acknowledges idempotent absolute setters rather than claiming doubled zoom or universal absence of early effects.

Evidence is read-only canonical wording plus the already reviewed frozen decode provider and lifecycle controls. No executions, tracked edits, native/browser acquisitions, security checks, measurements or subagents. The next worker repair and page integration still require independent source review and actual scoped checks. No feature acceptance or merge approval is claimed.
