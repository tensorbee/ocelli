# F-137 review, pass 3

**Reviewed tree**: `5d898f693428e731c0d4a1f766196f3c21951c41`
**Author / reviewer**: Codex primary and independent Codex reviewer `f137_review`.

## Acceptance challenged

AC2 and AC4, ownership and revision authority when a reader changes layout.

## Defects

1. A hidden cell remains subscribed while unable to paint peer updates.
   Showing it again can broadcast a stale presentation.
2. An incidental repaint during a pending linked preview can promote the
   previous local presentation to a newer room revision. Deduplicate against
   the last local accepted presentation as well as the current revision.

## Smells and nitpicks

None.

## Evidence and limitations

The independent source review confirmed the four pass 2 fixes. It did not
run tests. Add a protocol discriminator for an unchanged repaint while a
different revision is pending and repeat the exact browser verification.
