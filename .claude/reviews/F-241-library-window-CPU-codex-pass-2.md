# F-241 library window CPU component, pass 2

Changes required. One carried defect, zero smells, zero nitpicks.

Reviewed GLM full tree `28823f3778988c678355c8fe1a06694edf1623cc` over
`fed099b08debaf291401d1d0e86a6b40899be8e9`. The isolated approved plan
SHA88ac is unchanged. Root independently passed all 15 scoped checks with
stable source and index. Evidence is
`/private/tmp/S48-F241-root-library-window-CPU-28823f37/results.json`.
Independent reports are
`/private/tmp/S48-F241-library-window-CPU-repair-policy-review.md`, 1D/0S/0N,
and `/private/tmp/S48-F241-library-window-CPU-repair-consumer-review.md`,
0D/0S/0N. The separate canonical readout proposal is unrelated draft design,
not authority for this component or its current repair.

D1, D3, D4 and the receipt nit close. Preparation/post exceptions settle the
joined batch and retain unrelated pending work. Malformed accepted readback
consumes the known id/effect fences before rejection. The actual worker
tests assert unpainted+1, painted+2 and occupied count0 preservation. Removing
the producer increments makes the intended revision assertions red, followed
by exact restoration and green. Final receipt hashes match this tree.

## D2 remains, late ready still reopens the closed source

The repair captures terminal state, assigns state ready anyway, then gates
only the getter. After close and one held original ready, setPresentation
sees neither closed nor failure and queues/posts rather than rejecting17
locally. A second ready can also overwrite historical state when the
acceptance fence is0. The getter-only tests miss the public terminal gate.

Ignore terminal ready before assigning either state or snapshot. Retain the
legitimate first ready/nondefault data and newer actual-acceptance fence.
Test close, delivery of the original ready, then setPresentation17 with
zero posts through a flush, plus repeated ready retaining history. Keep the
failure0 and newer accepted-readback controls. Preserving ordinary live
open/show/resize semantics does not require preserving a closed-source
reopen bug that directly defeats this new API's lifetime contract.

No broad scheduler or native lifecycle redesign is requested. CPU proof
still does not establish actual matched native publication, pixel bytes,
release sizes or whole-feature acceptance. No product integration, ledger,
runtime measurement, commit or push is claimed.
