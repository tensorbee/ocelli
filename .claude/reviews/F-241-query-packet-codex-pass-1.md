# F-241 query input packet parser, pass 1

Zero defects, zero smells, zero nitpicks at fulltree
`216a92d4252b8ae8782d13372a2ebfbee2687d19`.
Independent report: `/private/tmp/S48-F241-query-packet-review.md`.
Root independently passed eight scoped checks with stable source and index,
including160 native video-worker tests, default native tests and strict lint.
Results: `/private/tmp/S48-F241-root-query-packet-216a92d4/results.json`.

A separate root read-only probe imported the exact parser and refused all64
complete-header cases with equally short declared/physical payloads0..31
for point and region, without panic. Results:
`/private/tmp/S48-F241-root-query-short-payload-216a92d4/results.json`.
This directly challenges the earlier common-read-before-bounds defect.

The private input codec preserves its owned allocation, fixed two descriptors,
full identities, exact coordinates and wire order. Shape/count/length/safe-id
checks and tuple equality are correct. The wrong-viewport negative wrongly
accepts its complete valid body when the guard is weakened, then restores
exactly and returns green. No owning input Clone or lint relaxation remains.

Accept only the cfg(test)-declared input parser. Empty input has zero records
under the at-most-two rule. Scratch ownership, numeric evaluation, output
codec, actual Session/export/core/WASM/browser query execution remain open.
No feature completion, canonical integration, ledger, commit or push.
