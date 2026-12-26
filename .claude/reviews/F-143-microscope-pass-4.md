# F-143 review, pass 4

**Reviewed**: Staged tree `6acb8919aee7d1dc9397dfafa37ef260043f0dfb`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

## Defect

The full interval check proved that every declared trailing member
could still have a representable offset. The same check did not cover
sparse input with an explicit remaining member count. For example,
an admitted piece 4 of 5 could end beyond the largest possible start
offset of piece 5.

## Evidence and limitations

The reviewer confirmed the prior dense interval repair and its
positive and negative fixture rows. The sparse case was independently
derived from an in-range declared offset and a positive local frame
count. The independent pass remained read-only.
