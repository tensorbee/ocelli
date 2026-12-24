# F-137 review, pass 1

**Reviewed tree**: `c2fa98c1eb78dc4ca5f18fad7ca9aae930698e89`
**Author / reviewer**: Codex primary and independent Codex reviewer `f137_review`.

## Acceptance challenged

AC1, AC2 and AC4, atomic arrival and successful publication across window
admission, existing modes, draw failure and replacement.

## Defects

1. Entering Four images keeps the cell subscribed. Returning to the stack can
   then publish a stale frame to the surviving reader.
2. A failed incoming draw leaves its window and polarity installed. The next
   ordinary local navigation can publish those unaccepted settings.
3. Placement that completes after the opener takes on an unsupported owner
   can still admit the new window with a stale seed.
4. A popup can paint ordinary defaults before applying its seed. Files waiting
   on structured report or key object parsing expose this at startup.

## Smells and nitpicks

None.

## Evidence and limitations

Static source review traced all four defects. The reviewer did not run the
browser suite or build. The replacement needs a fresh independent review and
repeat runs in Chromium and installed Chrome.
