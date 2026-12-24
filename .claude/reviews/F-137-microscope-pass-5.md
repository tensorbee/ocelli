# F-137 review, pass 5

**Reviewed tree**: `cb8351d83801f8d5a2fd48f18ea39eb6650a4462`
**Author / reviewer**: Codex primary and independent Codex reviewer `f137_review`.

## Acceptance challenged

AC2 and AC3, visible layout changes and malformed presentation revisions.

## Defects

1. A JavaScript width that rounds to zero in the native preview's floating
   point representation can advance the room revision even though the
   native route rejects it. Test the rounded width against the window
   function's domain.

## Smells and nitpicks

None.

## Evidence and limitations

Read-only review confirmed the semantic guards keep a current peer draw
through an incidental local layout repaint. Add an underflow width to the
existing protocol test. The browser runs belong to the implementation wave.
