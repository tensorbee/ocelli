# F-143 review, pass 2

**Reviewed**: Staged tree `c62b43ee18b5b0227f997528e37fd9f398755775`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 3 defects, 0 smells, 0 nitpicks.

## Defects

1. Individual sparse SOPs enforced grid residue, but separate pieces
   within one concatenation could still disagree on that residue.
2. Two different concatenations derived from one original SOP could
   enter the same result. An original SOP could also be supplied with
   its concatenated representation. These combinations could describe
   the same original frame more than once at different locations.
3. Concatenation members could disagree about the presence of the
   optional In-concatenation Total Number.

## Evidence and limitations

The independent review verified the six earlier repairs on the staged
metadata path. The new findings arise when individually admissible
inputs are composed into one layer or concatenation. Eight primary-run
Part 10 fixtures and crate clippy passed at this tree.
