# F-149 review, pass 3

**Reviewed**: Staged tree `d782abffd1a9d49402a0387f3f15ce563cac28f0`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

A change of canvas size or slide placement retires its ANN camera. A
response is eligible only for the displayed source and its matching
canvas extent. The reviewer checked the placement hook in source and
read the delayed-resize browser test. Browser execution exposed a test
interception cleanup race, which requires a separate bounded review.
