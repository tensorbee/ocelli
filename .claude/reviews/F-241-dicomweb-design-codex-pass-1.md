# F-241 DICOMweb design, pass 1

One defect, zero smells, zero nitpicks at canonical plan SHA256
`c88686f0563f870a4e80041f933d7bb9b4ae15f5ce946ec5ff42f07e3422e338`.
The native/general intent review is clean. Reports are
`/private/tmp/S48-F241-dicomweb-design-review-1.md` and
`/private/tmp/S48-F241-dicomweb-design-consumer-review-1.md`.
No DICOMweb implementation is granted or claimed.

D1. Initial load transfers its canvas and awaits ready before issuing open.
The draft did not explicitly put that startup wait under pre-post abort
ownership. Aborting while ready is held could strand the load and its owned
worker. Reserve the pre-post entry before this wait, own/dispose startup
subscriptions and losing continuations, settle abort without native open and
apply the existing loader cleanup/worker ownership policy. Every supplied
worker factory is caller-owned. Canvas transfer cannot roll back.

The revised design also clarifies method versus loader local error classes
and transport-promise versus native/playback callback policy. These preserve
existing consumer boundaries, not a new operator question. The concrete
ready/abort/terminal and ownership delta needs bounded confirmation before
approval. Current GLM leases remain bound to their unchanged private plans.
