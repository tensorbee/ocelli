# F-241 library video presentation design, pass 1

Approved bounded design. Zero defects, zero smells, zero nitpicks after
the independently reviewed clarifications.

Root authored the appended library presentation contract in the existing
F-241 plan. Initial proposal tree378f495ddb9ffb47c9901298a74c2a0a4a02a1fc,
plan SHA6ebf5e5ae2320f9f15cf049d399f526e5b9aee5648a9012c9f9a94926ab558b7,
had zero defects, zero smells and three clarity/fixture nits. Root corrected
the command replay distinction, f32 reference intermediates and exact canvas
geometry. Independent delta reviews by review_f241_identity and review_f265
both found zero defects, smells and nitpicks at tree
`1c47555902128770a8055d76cc9c83a0d7a636ff`, plan SHA
`5a4a1b3f777e29f26a8ca6c507f1179a818d3c3244b1242230b89f8d946eb0e7`.
Reports are
`/private/tmp/S48-F241-library-window-design-policy-review-2.md` and
`/private/tmp/S48-F241-library-window-design-consumer-review-2.md`.

The approval sentence alone then changed. Approved tree is
`16573833996413659b7d4bb0e66786f07effb913`, plan SHA
`88ac1e04b9203b4bcf935d9a847e03f44fc12aae68e9dfe0658c2be21b65a412`.
Native source remains accepted29fbee, with no product change in this design.

The contract adds an observed native presentation snapshot and one batched
setPresentation method. Pending patches are request data, with no second
permanent window owner. Choice acceptance, canvas publication, source epoch
and request order remain separate. Numeric LINEAR/invert commands reuse the
existing packer and owned sink. The video publisher reports actual completed
publication, with an explicit no-frame result and existing other publisher
ABIs retained. A valid choice is not rolled back by a drawing failure.

Independent review challenged callback ordering, stale commands versus late
original replies, no-frame/failed presentation associations, source adoption,
terminal producer retirement and the native-versus-browser evidence split.
The fixture uses existing synthetic identity data, fixed CSS64/DPR1 identity
geometry and exact selected bytes85/131/124. Intermediate reference floats
are distinguished from bit-exact converted cache claims. No tolerance moved.

The implementation grant is initially source and CPU only in the existing
native component worktree. Primary Chrome and its older compiled bridge are
owned by the separate browser test author. Full-tree reconciliation, fresh
wasm/core artifacts, actual Chrome controls and ordinary size verification
remain later work. This is not acceptance of public API implementation,
readout/statistics, the folder viewer or the whole feature. No benchmark,
quiet-host observation, integration, commit or push is claimed.
