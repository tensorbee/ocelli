# F-149 review, pass 1

**Reviewed**: Staged tree `9005a635c667f6cd3247a7d37050bc7a4914fc44`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 5 defects, 0 smells, 0 nitpicks.

1. A refused slide draw can leave ANN visible over a cleared canvas.
2. A Cobb SR renders an extra line between its two measurement axes.
3. ANN references a concatenation by the logical image UID. The implementation accepted individual member UIDs.
4. A refused presentation command hides results even while the last remote image remains visible.
5. The standing browser test needs a pan and a wrong ANN reference to show that only the matching image retains the overlay.

The review was read-only. The sprint operator owns the verification runs.
