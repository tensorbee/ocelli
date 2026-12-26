# F-143 review, pass 3

**Reviewed**: Staged tree `10296a4219cef49f66c4663b195d8b96b5c92f21`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

## Defect

A full concatenation without the optional member count could describe
an impossible set of intervals. The first piece could exhaust the
matrix even though a concatenation needs multiple pieces. The last
representable piece number could also leave a gap at the tail.

## Evidence and limitations

The reviewer confirmed the three pass 2 repairs in the staged
composition path and verified that the one-based SOP-local lookup is
still available to the future tile retrieval consumer. The remaining
finding was derived from the limits of the full frame interval and the
declared piece number. No competing equipped tests were run.
