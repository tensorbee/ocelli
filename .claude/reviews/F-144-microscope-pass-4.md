# F-144 review, pass 4

**Reviewed**: Staged tree `9b6764576fe9cc662c66f2cf8db01c35387ad549`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

The native start and finish phases require the same live reservation.
Closing or expiring a reservation causes any older parse to refuse
publication, even if the nonce was reused. A browser case invalidates a
live source, navigates and checks that the failed camera plan clears
pixels and the level marker.

Focused native and Chromium tests passed. The equipped inventory
preflight matched the staged browser command and workflow leaf. The
reviewer performed the independent inspection without starting a
second equipped browser or GPU run.
