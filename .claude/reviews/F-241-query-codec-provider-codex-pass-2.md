# F-241 query codec provider independent closure, pass2

Reviewed frozen virtual tree `1dffce3774f49929408ef09e409ca224d084c5a7`
against pass1 tree `b0d28f8f50d252b8c6461db47cc6b2f3cb0ca1ba` and
accepted provider base `327f2d925979ba8f5b2c841bc6c39dc8c495bf7c`.
Reviewer: Codex implement_plane_provider, independent of the query author.

Disposition: **0 defects, 0 smells, 0 nitpicks** within the private codec and
shared-catalogue source slice. This is not worker/main query integration,
actual wasm/browser acceptance or whole-feature approval.

## D1 closure and independent consumer challenge

Polygon count now requires Number.isInteger before its range checks and
before any vertex access or coordinate allocation. Both former failures,
ArrayProxy lengthNaN and length3.5, refuse static local0 with zero vertex
reads. A valid count3 control reads the length once and each of three vertex
references once, then produces the expected six owned coordinates. Thus an
always-refuse repair would fail the independent positive control.

I ran six private actual-frozen-source controls through the public normalizer
boundary, transpiled from Git objects. The two count controls, valid snapshot,
unknown symbol, hidden unknown property and throwing coordinate getter all
passed. The process returned0. Evidence is
`/private/tmp/S48-F241-plane-agent-query-review/closure.cjs` and
`closure-1dff/results.json`. No product or root-owned probe was modified.
The malformed counts now fail before a main consumer could treat them as new
valid ROI intents and supersede an older valid observation.

Reflect.ownKeys now enforces the exact named shape fields, including symbols
and nonenumerable properties. Public point/region normalization catches
arbitrary getter or Proxy exceptions and replaces them with static typed0,
while retaining existing typed normalization errors. These wrappers do not
read caller fields a second time or alter geometry authority.

## Exact source bridge and retained boundaries

Only video-query.ts and its focused test changed from the reviewed pass1
tree. The internal alias rename from NormalizedVideoQueryRequest to
NormalizedVideoQuery changes no wire format or public options guard. The
refusal-code upper bound now comes from the shared protocol catalogue's
QueryAllocation member, avoiding a second numeric definition. No gate,
options key list, dependency or budget was changed to satisfy discovery.

The corrected input revision24, ROI pair40, distinct output common32,
expected-ID consumption, exact payload walks, immutable unclipped scalar
results and shared catalogue identity reviewed in pass1 remain. Decode and
inspection behavior are unchanged apart from using the same catalogue bound.
Root's focused/core/type/lint results remain separate executed verification,
not evidence supplied merely by this source review.

## Limits

This reviewer ran no Cargo, full core suite, browser/GPU, benchmark, timing,
RSS/HWM or security suite. Native plane-provider code in another worktree is
this reviewer's implementation and is not self-approved here. The accepted
query slice still requires worker transport, main query ordering and final
matched wasm/Chrome composition before F-241 can be completed.

## Coordinator acceptance

Accepted bounded provider tree `1dffce3774f49929408ef09e409ca224d084c5a7`.
All seven exact-tree checks returned0 with stable hashes, including890 scoped
core tests, types, lint and the four authorized normal guards. Root independent
eight-case probe passed. Mutating the legal point payload expectation52 to53
failed exactly both mixed52/144 controls. Exact restoration passed all eight.
The provider includes51 focused regression tests and one shared error catalogue.
No worker/public query methods, new wasm runtime, browser or feature completion
is claimed. GLM supplied the initial draft, Codex completed code and tests
during the operator-requested thermal pause, with an independent Codex reviewer.
