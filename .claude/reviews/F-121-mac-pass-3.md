# F-121 half-chord opacity review, pass 3

**Author / reviewer**: Codex coordinator / independent Codex reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

The exact rotated patient clip fixture keeps a quarter-millimetre chord
against a half-millimetre reference. The Mac GPU's general power operation
at exponent 0.5 produced a red sample three ULP below the hand-computed
reference. Evaluating that exact exponent with the square root preserves
the opacity formula. The original test and its two-ULP budget are intact.

The focused physical test reproduced the original failure and passed with
the square root. All 28 physical raycast tests passed after the repair.
