# F-241 query codec provider independent review, pass1

Reviewed frozen virtual tree `b0d28f8f50d252b8c6461db47cc6b2f3cb0ca1ba`
against accepted base `327f2d925979ba8f5b2c841bc6c39dc8c495bf7c`.
Reviewer: Codex implement_plane_provider, independent of the query author.
This is a private codec/shared-catalogue review. Worker/main query methods,
actual built wasm and Chrome composition are outside this source slice.

Disposition: **1 defect, 0 smells, 0 nitpicks**.

## D1. Polygon array length must be a finite integer before snapshotting

normalizeVideoQueryRegion reads points.length once but only compares it with
3 and4000. A Proxy over an actual Array passes Array.isArray while reporting
NaN for length. Both comparisons are false and the vertex loop executes zero
times, so the function returns a successful frozen polygon with empty pairs.
A four-element array reporting length3.5 is accepted with four vertices.
These are malformed local shapes that the approved normalization contract
requires to refuse0, before advancing query ordering.

A future main consumer must normalize before superseding an older valid ROI.
The current successful normalization would incorrectly authorize retiring that
older query, only to receive native invalid-query22 afterwards. Native geometry
validation therefore does not substitute for local length validation.

Require Number.isInteger(count) plus the existing range before constructing
coordinate storage or reading any vertex. Add proxy-length NaN and fractional
controls, including an existing valid input/control so an always-refuse change
cannot satisfy them. Snapshot the length once as already intended.

I reproduced both failures against the frozen Git object, transpiled only in
private scratch. Probe process returned1 at its intended refusal predicate.
Evidence: `/private/tmp/S48-F241-plane-agent-query-review/probe.cjs` and
`results.json`. NaN produced0 pairs,3.5 produced8 scalar coordinates. No source,
index, worker state or accepted root evidence was changed by the probe.

## Checked boundaries

The repaired input revision offset24 and ROI pair offset40 match the approved
input common24 layout. Readback revision remains offset32 under its distinct
common32 layout. The decoder now consumes expected IDs, rejects duplicates and
missing rows, requires at most one each kind, validates exact payload lengths,
correlation tuples and echoed point coordinates, and rejects zero or unknown
refusal codes. Mixed52/144 successes and32-byte refusals remain separate walks.
Raw finite negative/above255 RGB is preserved, and nested result arrays/stats
are frozen. Input shape coordinates are captured once and no polygon object
graph is reconstructed by the worker-side header inspector.

The shared catalogue preserves published1..20 and adds21..24 in protocol,
with the main source re-exporting the same object. Main product behavior is
otherwise unchanged. The slice adds no native, dependency, budget, renderer,
worker-runtime, browser or public query-method implementation.

## Evidence limits

No Cargo, full core suite, browser/GPU, timing, RSS/HWM, benchmark or security
suite was run by this reviewer. Root's prior tests/probes are separate author
verification, not this review's executed results. The native plane-provider
implementation owned by this reviewer is in a different isolated worktree and
is not approved by this report. Root's subsequent internal-alias rename is
not part of the reviewed tree and requires an exact bridge identity.
