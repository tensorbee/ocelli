# F-146 review, pass 1

**Reviewed**: Staged tree `324bdb311637174f2e002e6a432a8168157c5543`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 8 defects, 1 smell, 0 nitpicks.

1. A dense-to-sparse focus match was discarded after accepting rounding.
2. A resolution without a compatible selected path could mask a usable finer level.
3. Sparse matrix origins could disagree with explicit physical placement.
4. Non-identity monochrome declarations were accepted as raw intensity.
5. The optical palette carrier accepted signed descriptors for unsigned values.
6. A malformed POST could report cache success against a warm frame.
7. An unsupported sibling SOP could prevent valid channels from opening.
8. A refused selection left its settings displayed over previously committed pixels.
9. The independent browser fixtures needed a strict low-valued wide palette
   and a disabled-channel fetch control.

The next pass checks the shared canonical focus, explicit X/Y validation,
resolution eligibility, strict palette carrier, validated cache admission,
isolation of unsupported inputs, and committed settings rollback.
