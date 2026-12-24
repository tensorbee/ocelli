# F-137 review, pass 2

**Reviewed tree**: `5e658340b418965c7d2bb5c2b3f233bb90df5db0`
**Author / reviewer**: Codex primary and independent Codex reviewer `f137_review`.

## Acceptance challenged

AC1 through AC4, startup, ownership, preview failure, and causal ordering
through an asynchronous draw.

## Defects

1. A series switch can retire a valid binding while the old index addresses
   the new series. Check the destination only once its index is committed.
2. An older incoming preview can paint after a newer local publication.
   Confirm the transport still owns the revision when adopting its pixels.
3. A popup can accept a new frame before its seed draw settles, then join
   with a ticket that describes a different frame. Publish the accepted
   local result when it differs from the ticket.
4. Admission can still use a supported prior raster while the opener is
   already navigating to an unsupported frame. Check both the current
   destination and the painted seed.

## Smells and nitpicks

None.

## Evidence and limitations

Read-only source review confirmed the first draw is seeded and a failed
linked preview does not install its presentation fields. Browser execution
and repeat verification remain with the implementation run.
