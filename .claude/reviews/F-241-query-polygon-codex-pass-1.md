# F-241 caller-owned polygon provider, pass 1

Accepted bounded provider component with zero defects, zero smells and two
nonblocking nitpicks. Fulltreee3dcf74c3acbe16f152c3b71db644ef450d0ca2e
changes only geom region/lib and region tests overf3827c35. Plan29108ba7
is unchanged. Root passed all7 scoped checks with source/index stable:
`/private/tmp/S48-F241-root-query-polygon-e3dcf74c/results.json`.
Independent source/arithmetic review:
`/private/tmp/S48-F241-query-polygon-review.md`.

The old allocating entry retains validation/order/policy. The new scratch
entry validates ring and capacity before clear, never grows with sufficient
capacity and shares one edge/intersection implementation. Independent literal
fixtures cover crossing, contact, folds, filtered adjacency and wrapping.
A one-short guard mutation failed the intended semantic refusal assertion,
then restored source passed. No hidden heap allocation was found in callees.

N1. Comments must describe operation-local query storage and only pre-write
validation nonmutation. Later orientation overflow can refuse after workspace
mutation. The query must drop edges before membership rather than retain them
frame after frame. N2. The fixture named exact-capacity must assert actual
capacity equality, not only sufficient capacity. Carry both into the next
bounded GLM provider grant. Neither is a source algorithm defect.

This is not a working native/public query or fallible QueryScratch owner.
Statistics, packed input/readback, Session identity, actual ABI/Chrome and final
combined memory acceptance remain open. No canonical product integration,
measurement, ledger, commit or push.
