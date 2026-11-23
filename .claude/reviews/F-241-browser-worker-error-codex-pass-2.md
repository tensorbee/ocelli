# F-241 uncaught worker error control, pass 2

Accepted bounded worker-error component. Zero defects, zero smells, zero
nitpicks.

Reviewed GLM full tree `d5953242559f53b4329a6258eb93348779c63e51`, browser
SHA256 `608d95762d5889e44a3b43e3b626b2b29f0c6eadb68449f8441f635800715215`.
Root independently passed syntax and all 46 browser checks with stable
source, staged tree and compiled bridge. Evidence is
`/private/tmp/S48-F241-root-browser-worker-error-repair-d5953242/results.json`.
Independent reports by review_f241_identity and review_f265 are
`/private/tmp/S48-F241-worker-error-cleanup-lifecycle-review.md` and
`/private/tmp/S48-F241-worker-error-cleanup-evidence-review.md`, both clean.

D1 is closed. Ping and snapshot message waits now use the row's registered
and immediately observed wait discipline. New worker-error and pending-open
deadlines are canceled and unregistered after either settlement and on row
cleanup. The error listener is also owned. Posting and setup failures retain
the primary error, dispose owned resources and report cleanup problems.
Older accepted rows' handled deadlines remain outside this repair scope.

The temporary first-ping post throw reaches the actual row and its actual
worker/source cleanup. It fails that row for the intended tag, leaves the
other 45 checks passing, and records removal of message and error listeners,
clearance of the timer and no page or Node unhandled rejections. This is a
cleanup control, not a native semantic mutant. Exact authored source was
restored and the final author46 and root46 runs passed.

The real tagged uncaught worker error, public0 gates, late native crop4
acceptance and terminal main-thread non-adoption remain unchanged. Native
selection0/count4 after acceptance are correctly observed as native facts.
Public metadata, range, shown/ring/callback history and physical seed pixels
remain retained, without claiming the old native source is live. All prior
45 assertions and the earlier wording corrections are preserved.

The primary compiled bridge is still the older accepted artifact, with no
new native window code. B3 adoption/source-qualified command combinations,
remaining native browser mutations, the public presentation component and
folder/readout/statistics work remain open. No whole-feature acceptance,
release build, integration, ledger, runtime measurement, commit or push is
claimed.
