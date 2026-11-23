# F-241 held-copy replacement controls, pass 1

Changes required. Two defects, zero smells, zero nitpicks.

Reviewed GLM tree `fd717376bd97c9d501d54577fa026b16ae731909` against
accepted `ad6318df5f4da4ce51866c9135a5681e4a63fcd4`. The only delta is
browser/video.mjs, SHA256
`9f7bd64a7a7c162b83331d64abdfc038a10e37ea562b3ac2c2694cbad20875ba`.
Codex root and independent reviewers review_f241_identity and review_f279
reviewed the bounded lifecycle, module, pixel and preservation controls.

Root independently passed syntax and all41 functional Chrome checks on
the frozen source and unchanged compiled bridge. This passing execution
does not close the following coverage and cleanup defects.

D1: the helper claims no late shown response and unchanged ring history,
but it does not record all actual shown replies by request identity and
never compares ringAfterShow with the history after release or resize.
Promise then-count cannot detect duplicate worker responses after a
pending-map entry has been removed. The ring recorder also reads kind,
although onEvents supplies named events whose discriminator is name.
It currently records undefined strings. Record actual named event facts
with JSON-safe sequence/payload values and compare complete histories.
Record original shown outcomes by id/index/result and associate them with
their actual issued source epoch. Require exactly A16 and B success before
release, then no additional replies through the close/task barrier and
resize. Do not invent an epoch field on the production shown response.

D2: per-row close and supplied-worker termination run only at the success
tail. check catches an assertion failure and continues, so the next row
can overwrite page globals while the failed row's worker and held frame
remain alive. Capture row-owned resources and close/terminate them in
finally, including partial load and assertion failures. Cleanup must not
replace the original failure or operate on another row's source.

The exact-layout hold, live-frame status, once-only close observation,
same-module selection and zero-decode full-width64x48 prefix comparison
are sound within their source-qualified scope. Earlier39 check bodies
remain, with the accepted pass5 comment nit corrected. Recovery show3
after resize is an operation/publication check, not square marker proof.

GLM retains seven failed diagnostic runs and final run8 passing41. Earlier
failures include load-shape mistakes, missed arm/close notices and use of
the square marker reader after resize. Root supplied both listener-order
diagnoses. These are test setup failures, not native product defects.

GLM and root browser/server resources are closed. No performance,
mutation, whole-feature or integration acceptance is claimed. Repair both
defects, rerun the bounded checks and review the new exact tree.
