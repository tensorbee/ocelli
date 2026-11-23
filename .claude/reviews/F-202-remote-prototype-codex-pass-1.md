# F-202 remote prototype early source review, pass1

Input: complete source snapshot f0afb56c23fc581165c1828d48ccd8f309fdf036,
root independent caller added at f7c97e0bf41b0780d5f2535af8646997b3fb7c1e.
GLM had not handed this slice back. This is early feedback on the frozen
prototype, not a verdict on its later native repair or whole F202 acceptance.
Reviewer: Codex root, not the author of the remote implementation.

Counts:4 defects,1 smell,0 nitpicks. D1 is already assigned to GLM using
actual compiler output. D2 throughD4 need reconciliation against the final
handoff, discriminating controls and repair before acceptance.

## D1, the native decode-only graph does not compile

The actual scoped check at f7c97 failed own101 with21 compiler errors.
Imports name providers in the wrong crates, undeclared direct crates are
used, several actual APIs differ and a derived equality is called in const
code. Full command and output are under
`/private/tmp/F202-provisional-preflight/results.json` and
`decode-only-check.log`. This is compiler evidence, not semantic RED. The
producer now has the sole native lease and an immutable independent caller.
No dependency edge may be added merely to mask the incorrect import map.

## D2, the facts pointer is cached before its inline array moves

Staged contains an inline `[u8;76]`. stage_body derives facts_address from
the local staged.facts, then moves staged into self.staged. The wasm address
therefore describes the pre-move location, not the array subsequently written
by decode_staged. A movable inline array does not supply a stable allocation.
The Vec sample allocation has different ownership and is not the same issue.
Native fake addresses and slice accessors cannot establish wasm pointer
validity. Compute the pointer at its final stable location or give the record
a stable owned allocation. Keep the76byte bytewise wire representation and
existing bulk copy-out adapter. Actual generated-module execution is required.
Root prepared `/private/tmp/F202-root-independent-route-controls/actual-wasm-route.mjs`
with independent masked facts and the existing bulk adapter. It has only a
syntax check so far, no wasm execution or claimed failure.

## D3, the frame-step success path allocates despite its contract

The stage retains raw projected metadata, but each decode calls shared
frame_window_slots and frame_rescale, which return owned Vecs and text slots
into the route. It also calls frame_voi_function's owned slot reader. The
proposed encapsulated path rebuilds an owned fragment index per decode. The
approved staged attribute table and reusable route-owned selection state are
not present. Stable sample/facts addresses alone do not detect those other
allocations. Pre-resolve each frame's presentation policy and cache encoded
frame selection at stage time, preserving the current shared resolver policy.

The additional auto_window call creates an AutoWindowPool internally. That
provider allocation must be distinguished from the route-owned returned
buffers: the approved plan limits its final promise to the route's own
buffers and lists auto_window.rs as read-only. Do not silently add a new
pixel scratch API, change F277's deferred optimization or promise that helper
internals allocate nothing. Resolve any broader allocation claim in the plan
before changing that provider. These are explicit source allocation sites,
not measured latency or RSS. The prototype does not compile yet, so no
runtime allocation count is claimed.

## D4, content identity hashes decoded rather than encoded frame bytes

After decode_frame fills frame_bytes through Registry::decode, decode_staged
passes that output to ContentId::of. The approved record field at offset52 is the
hash of SOP Instance UID, transfer syntax and encoded frame bytes. Compressed
streams can differ while decoding to identical output. The current hash then
aliases those inputs and does not meet the stated identity contract. Hash the
actual selected encoded bytes and their exact length, before decoding, or
precompute that identity during staging. Keep the content and series fields
separate. Root's current independent caller deliberately masks those two
identities, so its later GREEN cannot close this finding. Add an encoded-input
identity discriminator, including a compressed case.

## S1, monochrome staging reserves an unused colour scratch

Staged unconditionally allocates rgb_scratch for every pixel, although its
only reader is the colour branch. Allocate it only for the resolved kind
that uses it. Count all stage buffers when assessing the declared admission
limits. No total memory budget or performance result is inferred here.

## Additional consumer gap to pin before acceptance

The prototype resolves numeric window slots and LUT presence before branching
on sample kind. Test a supported RGB frame carrying irrelevant malformed
monochrome VOI metadata against the local colour consumer. PS3.3 C.11.2.1.2.2
limits those window attributes to monochrome images, and D29 refuses remote
colour window controls. The source also invents a zero-window/automatic flag
form for colour that the plan table does not state. Reconcile that record's
meaning and status wording with the existing colour policy, then pin it. This
is an uncovered caller combination, not a counted observed runtime failure.

## Scope and next ownership

No source was changed by this review. No security/CSP/full/floor/probe,
browser, GPU, performance or memory acquisition ran. Only D1 has actual
execution evidence. GLM owns the current bounded native compile repair. Root
will compare its final tree with these frozen findings and assign the next
focused fixes. Full wasm/browser, colour/palette/ICC fixtures, graph/size
qualification and required upstream acceptance remain open. No merge or
completion is authorized by this component review.
