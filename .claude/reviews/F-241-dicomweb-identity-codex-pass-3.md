# F-241 shared requested-instance identity provider, pass 3

Zero defects, one smell, zero nitpicks at fulltree
`5610cebf3bdbc60a1e680ddfa32676d85cc49242`.
Independent report: `/private/tmp/S48-F241-dicomweb-native-meta-review.md`.

The new identity fixtures now pair Meta and dataset SOP correctly. Legacy
serialized values are preserved. Root independently passed nine scoped checks
with stable source and index. Results:
`/private/tmp/S48-F241-root-dicomweb-identity-5610cebf/results.json`.

S1: part10_with_syntax now only forwards to part10_with_meta. Remove that
private test wrapper and pass the existing SOP_INSTANCE_UID explicitly in its
three callers. Keep one framing implementation and preserve the old fixture
bytes. No parser or production changes are needed.

The earlier omitted-SOP negative and exact production restoration remain
valid. The full folder serve library closure remains an open F-241 integration
obligation. These checks prove only the shared identity provider and existing
folder consumer, not video response composition or feature completion.
