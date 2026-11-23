# F-241 uncaught worker error control, pass 1

Changes required. One defect, zero smells, zero nitpicks.

Reviewed GLM full tree `900683eba0b08e1618d1fa818237820aa94e3b26`, browser
SHA256 `3578023ba5820934789aedb0ec897f02b819904e000a1392aaa94dd9d2b882d0`.
Root independently passed syntax and all 46 browser checks with stable
source, staged tree and compiled bridge. Evidence is
`/private/tmp/S48-F241-root-browser-worker-error-900683eb/results.json`.
Independent reports are
`/private/tmp/S48-F241-worker-error-lifecycle-review.md` by review_f241_identity
and `/private/tmp/S48-F241-worker-error-physical-review.md` by review_f265.

D1: the new row's ping and retainedSnapshot helpers create message listeners
and correctness timers outside the row's pending-disposal registry. A
synchronous postMessage throw rejects the awaited Promise but leaves its
listener and timer alive. The new worker-error60s and pending-open90s
deadlines also remain scheduled after successful completion. Own and dispose
all new row waits and deadlines on either settlement, failed posting and row
cleanup. Existing rejection observation prevents an unhandled-rejection
claim. Older accepted rows are outside this repair scope.

The lifecycle and physical assertions are otherwise coherent. The error is
an actual tagged uncaught worker throw, observed by the browser Worker error
event and public callback. Pending open and later local methods refuse0,
with resize using its state-control error. The worker remains responsive and
the held candidate later accepts natively, as permitted because public
terminal failure is not native release. Native selection0 and count4 are
valid after that acceptance. Public metadata, range, shown and callback/ring
histories remain retained, with full physical bitmap equality and no late
main-thread adoption. No timeout is described as proof of VM destruction.

The three support-close wording corrections are resolved. The final summary
uses post-seed baselines, and the record explicitly corrects the harmless
extra newline and 4096 opaque pixels versus 16384 RGBA bytes. Its original
version remains archived. No tolerance or behavior was changed for these
corrections. One author diagnostic wrongly demanded old native selection3
after the legitimate acceptance. Correcting that assertion is appropriate
and is not a product repair or semantic mutant.

GLM is assigned only the cleanup repair. Preserve this green but unapproved
checkpoint and rerun/review the exact repaired source. No whole-feature
acceptance, release build, integration, ledger, measurement, commit or push
is claimed. The native window source component remains separate from the
unchanged browser bridge used here.
