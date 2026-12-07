# F-262 integration review, pass 1

Reviewed lifecycle test tree `f6ed1abc3c8bb69ac538a588cc7e6a97afd8185f`
and the composed sibling boundary test tree
`8b9bca5fe2797c0ec4b4effa06b326233a7f9244` against the hosted
`8b1ae792e0663005769420917c4d14663d348ce4` baseline. Codex
`f264_review` authored the repairs. Codex `qual_review` reviewed
them independently. Result is 0 defects, 0 smells and 0 nitpicks in the
two test-only changes. Complete hosted and equipped runs remain due.

## Lifecycle AC21

The hosted baseline failed its 51st command, `waveform-lifecycle/default`.
The assertion at the old line 206 included a `checks-part10` message in
the decode sequence. The local conformance check starts and terminates its
own `/decode-worker.js` instance. The remote owner uses the distinct decode
and render objects created by `remotePairEnsure`. The old path-based trace
merged these workers.

The repair takes stable observer IDs from the actual pair under
`remoteOwner.spawn` while the render WASM request is held. It verifies the
same two objects after the second display publishes. On that pair the
ordered stage, release, show and ECG requests are unchanged. The cancelled
attempt cannot publish, and the second attempt produces one readiness
event, one draw and three painted lanes. Duplicate Show local sends no
message to the retained pair and leaves the panel idle. Remote reopen,
local abort and two local reopens retain their physical assertions.

The three focused lifecycle replays each exited zero. Their exact product
bookends are byte-identical. Each run observed one live pair, no dead pair,
one held request of each kind and the local abort. Source and receipt
evidence are in `F-262-hosted-8b1ae792e066.log` under sprint scratch and
`/private/tmp/ocelli-f262-waveform-lifecycle-control.jMmlqI7h`.

## Boundary AC23

The sibling boundary observer had the same path ambiguity. The archived
hosted failure was in lifecycle. Boundary now binds both real worker
instances from the actually published remote owner and rechecks their
identity on redisplay. The exact sequences and transfer assertions remain.

- Across both displays, stage messages transfer two ArrayBuffers, two
  MessagePorts and one OffscreenCanvas. The second decode stage transfers
  only its body and the second render stage transfers nothing.
- The page sends no port messages and receives no binary or port payload.
  The existing recursive detector control remains.
- Both displays paint all three lanes. The plain readout, same-frame
  batching, resize, release and redisplay assertions remain.
- The single actual render worker's counters remain zero during ECG.
  The subsequent armed stage exercises its real adapter observation.
  All three runs exposed `navigator.gpu`, installed the wrapper before
  any render reply and passed the exact one-attempt positive control.

The three focused boundary replays each exited zero with byte-identical
product bookends for the composed tree. Their raw evidence is in
`/private/tmp/ocelli-f262-waveform-boundary-control.6zgMweM5`.
The diff changes only the two browser tests, leaving the production
viewer, standing registrations and expected payload inventories intact.
