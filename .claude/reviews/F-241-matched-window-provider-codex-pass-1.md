# F-241 matched window provider, pass 1

One integration defect, zero smells, zero nitpicks. Actual root matched52
replay on fullunione54eb7141da8acbdf48c2244cc338b01bb107316 passed50.
Two unchanged assertions failed, both expecting a failed no-frame resize.
Evidence: `/private/tmp/S48-F241-root-matched-browser-e54eb714/results.json`.
The same browser source previously passed52 on the old bridge.

D1. The native publisher's deliberate no-framefalse return is ignored by
existing show/resize consumers. After Scroll clears Session commitment,
a changed resize physically clears but then advances a successful-publication
revision and sets the selection as presentedIndex, although no blit occurred.
Both publication-order and held-recovery cases catch this. They must retain
their existing assertions. This is a product integration defect, not a new
blank-oracle failure or evidence that the native boolean is wrong.

The confirmed correction follows the existing publication-error path for an
explicitfalse in show and resize. Resize retains only its real clear step,
null index and unsuccessful own acknowledgement. A false show does not
claim a new successful revision/index/ring. True and declared legacy void
behavior for these two consumers remain compatible. Presentation's strict
boolean, no-frame acceptance and accepted native owner are unchanged.
No physical rollback after arbitrary post-write failure is promised.

The existing F241 plan records this bounded worker/worker-test repair and
fresh core build with unchanged native WASM. Independent lifecycle and
held-recovery diagnoses agree on the shared cause and preserved policy.
This run is neither LW-specific nor whole-feature acceptance. No native
query acceptance, runtime measurement, ledger, canonical product integration,
commit or push.
