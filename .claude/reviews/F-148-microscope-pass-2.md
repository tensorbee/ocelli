# F-148 review, pass 2

**Reviewed**: Staged correlation implementation and its browser contract.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 2 defects, 0 smells, 0 nitpicks.

1. An off-center volume marker could keep its old screen position when a planar turn reused the drawn image.
2. A canceled marker lookup could suppress the selected marker after the reader returned to its plane or the provider recovered.

The reviewer confirmed the preceding source, registration, and lifecycle
repairs. The next revision challenges live display rotation and marker
recovery after a worker reset. The review was read-only.
