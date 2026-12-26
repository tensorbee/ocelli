# F-157 review, pass 1

**Reviewed**: Working transport and viewer changes on approved design
commit `2a977a0d`, before the repairs from this review.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 6 defects, 1 smell, 0 nitpicks.

## Defects

1. The full folder supplied the remote fingerprint. A private document or
   ignored sidecar could make byte-identical image inputs incompatible.
2. Series identity depended on the viewer's first slice after sorting by
   filename for tied instance numbers. Renaming the same files could
   pass source authentication but prevent presentation admission.
3. Navigation while a create request was outstanding could leave the
   host at its later frame while the room stayed seeded to the old frame.
4. The reconnect observation could pass on the guest's retained frame.
   It did not verify marks from a surviving reader or a dropped guest
   connection.
5. The relay queued every cursor snapshot and the client drained slowly.
   Normal cursor traffic could retire a passive owner. Immediate replay
   of many marks could also exhaust the sender outbox.
6. A retired local file could still advance the presentation replica,
   even though the paint then refused it.

## Smell

The optional service's lifecycle tests were outside routine verification.

## Evidence and limitations

The reviewer traced the actual room and linked-viewer entry points and
the receipt to the displayed frame. The preliminary browser run passed
but did not discriminate all identified cases. The independent reviewer
did not run a competing browser or gate.
