# F-241 shared requested-instance identity provider, pass 4

Zero defects, zero smells, zero nitpicks at fulltree
`d0f482cc736ee5896b1cc766a949e601762d24ae`.
This closes pass3 S1 by deleting the forwarding-only test helper. Root
checked the exact replacement at all three callers, preserving the same
arguments to the single framing body. The only delta from5610cebf is the
leased native tests file. Production and folder bytes are unchanged.

Root independently passed seven final scoped checks with stable source and
index. Results: `/private/tmp/S48-F241-root-dicomweb-wrapper-d0f482cc/results.json`.
The earlier nine checks at5610cebf retain the unchanged folder consumer
regression evidence. General production-policy review, independent fixture
review and the meaningful omitted-SOP negative remain applicable. No new
negative is needed for an equivalent private test-call simplification.

The shared native identity provider and existing folder caller are accepted
as a component. Native video response composition, owned envelope/Session
wiring, remote HTTP lifecycle, actual WASM/browser controls and the folder
serve library closure remain open. No full-folder green claim, feature
completion, canonical product integration, ledger, commit or push follows.
