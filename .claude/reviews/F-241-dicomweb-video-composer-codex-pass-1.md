# F-241 native DICOMweb video composition, pass 1

One defect, one smell, one nitpick at fulltree
`2b3d69606dd64fb6fa98d2a9fdddfe560bab753f`.
Independent report: `/private/tmp/S48-F241-dicomweb-video-composer-review.md`.
Root independently passed nine scoped checks with stable source and index.
Results: `/private/tmp/S48-F241-root-dicomweb-composer-2b3d6960/results.json`.
No additional production composer defect was found.

D1: the claimed valid still image uses video attributes and an arbitrary
twelve-byte stream under a JPEG transfer syntax. It proves recognition of a
still syntax, not preservation of valid still input. Build a genuine native
still fixture with matching Meta/dataset/request identities. Independently
open it through existing open_frame and assert its real dimensions/samples,
then require the composer to return Prepare(NotVideoTransferSyntax). Keep
the JPEG case only as a correctly labelled classification control if useful.

S1: rs_multipart only forwards to rs_multipart_parts. Remove the wrapper and
call the existing framing implementation explicitly at its callers. No new
helper or production changes are needed.

N1: the receipt inventories four new tests and29 old. The immutable tree has
five new and28 old, totaling33. Correct the inventory and its claim that no
forwarding helper exists. Report actual final inventory after repair.

The encoded cap and two-part framing fixes are valid. The identical two-part
body independently parses as two instances under the existing consumer. The
File Meta contradiction negative wrongly accepts through actual preparation
when its guard is disabled, then restores exactly before format-only reflow
and green final checks. These proofs remain separate from the required test
repairs. Envelope/kind2/Session/core/HTTP/WASM/browser and the full folder
serve closure remain open. No feature completion, canonical integration,
ledger, commit or push follows this component review.
