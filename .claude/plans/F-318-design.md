# F-318, A header-refused request closes cleanly instead of resetting the connection

**Status**: approved
**Epic ref**: E38.86, filed by the lead with the backlog row
**Sprint**: S52
**Estimate**: 1w (provisional, about half a day of work)

## Normative source, transcribed

### The operator's rule while away

Relayed on 2026-12-09: take the recommended path that keeps every planned
feature, and log the decision. The decision is logged in
`.claude/scratch/S52-morning-questions.md` under "Decided while away".

### The server's own precedent

`discard_busy_body` in `examples/folder-viewer/src/serve.rs` was documented as
"Discard an over-cap body so close does not reset the socket". The busy 503
path drained, and the header-time refusal arm did not.

## Problem and reproducer

When `read_request_charged` refuses a request from its headers alone, the
refusal arm of `connection_session` wrote the 4xx and returned with the request
body still unread. On Linux, closing a socket with unread bytes sends RST, so a
client can read `ECONNRESET` (os error 104) in place of the reply, and a client
still writing its body sees `EPIPE`. It surfaced as a Rust test flake,
`segmentation::tests::acquired_overlay_wire_blends_only_the_accepted_revision_after_the_presentation_mask`,
38 failures in 460 runs, on a clean HEAD as well. It predates S52.

## What the specification does not cover

Nothing DICOM. RFC 9112 section 9.6 describes the same hazard: a server closing
with unread request data may lose its response to a reset.

## Scope, API and compatibility

A new `close_refused` writes nothing itself. After a refusal is written it
flushes, shuts the write half, and drains a declared body through
`discard_busy_body` up to the existing `BUSY_DRAIN_CAP` (64 KiB) or
`BUSY_DRAIN_WAIT` (200 ms) without bytes. A header that never ended drains to
end of stream, the cap or the wait. The busy 503 path goes through the same
function. Success and keep-alive paths are unchanged.

The equipped Mac test still observed resets after the existing bounded drain. The
handler now shuts the read half after that drain and before dropping the
socket. The existing cap, wait and half-close order apply to both refusals.

## Numbered acceptance inventory

1. A header refusal sent with its body in one write reaches the client whole,
   with a clean end of stream, for a body under and over the drain cap.
2. A client that reads the refusal and then finishes its body can complete both
   writes.
3. A busy 503 with a body over the drain cap reaches the client whole.
4. Removing the shutdown turns 1 and 3 red, and removing the drain turns 2 red,
   each deterministically.
5. The flaking segmentation test passes 460 of 460.

## Boundary and tier

Native server only. Tier independent.

## Tests

`mod refused_close_tests` in `serve.rs`, three tests driving a raw socket
against `handle_connection_with`, with busy forced by a connection cap of 0.

## Deviations

None.

## LLD impact

None. The refusal codes and statuses are unchanged.

## User-facing documentation impact

None. A browser now receives the refusal it was already documented to get.

## Open questions

None.
