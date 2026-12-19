# F-122 review, pass 3

**Reviewed**: DeepSeek through OpenCode by Codex, staged tree `04c5e5c8fbc5776de2e478f19ebd426a29267224`.
**Result**: 0 defects, 0 smells, 0 nitpicks

D1 closed. The first rounding change could fit five keys but chose 32
cells for 25 when 27 suffice. An independent caller observed the refusal
at 28 cells including staging. The final search examines each feasible
first and second axis and computes the least sufficient third axis by
ceiling division. It keeps the smallest product. At 27 cells including
staging my repeat refused, at 28 and above it succeeded.

The combined checkout passed all 23 residency tests. Two independent
enumerations check the largest usable capacity and the smallest initial
allocation on a four-cell-per-axis device. Every initial union from 1 to
64 succeeds at the first sufficient budget and refuses one cell below
it. The existing retirement charge and generation tests still pass.
