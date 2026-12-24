# F-150 review, pass 2

**Reviewed tree**: `7dc67c0dccc324dd0b1f501ad1321a573c0ee083`
**Author / reviewer**: Codex primary and independent Codex reviewer `f150_review`.

The native graph hashes the exact WGSL, fragment settings and layout
inputs used by the compiler. Creation and recovery retain the ID from
that same compile. The front-face mutation changes the ID while the
native readback still matches its independent expected pixels.

The native candidate keeps the pre-change dispositions for all 154
rows and produces the same bytes for all 102 written frames. The
pre-existing 26 pixel differences and two upload refusals remain in
the acquisition record.

**Result.** Zero defects and zero smells. One wording nitpick, that the
plan should name the preserved browser interface and size budget. The
review was read-only.
