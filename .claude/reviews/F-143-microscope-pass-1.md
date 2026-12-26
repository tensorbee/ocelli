# F-143 review, pass 1

**Reviewed**: Staged tree `a9ba29f5a79639d908b82156378f675937885099`
against approved plan `dc498adc`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 6 defects, 0 smells, 0 nitpicks.

## Defects

1. Concatenation admission did not require or compare the original
   SOP Instance UID of Concatenation Source.
2. An explicit physical position could contradict full tile order even
   when its matrix address and optical path agreed.
3. Full layers inferred Number of Optical Paths when it was absent.
4. Per-frame-only Pixel Measures could substitute for the mandatory
   shared macro.
5. A sparse SOP could admit conflicting grid residues across its frames.
6. One sparse concatenation could contain pieces with different encoded
   tile dimensions.

## Evidence and limitations

The independent reviewer matched the actual read paths against the
requirements in PS3.3 C.7.6.16, C.7.6.17.3, C.8.12.5 and A.32.8.4.
The initial fixture suite passed, but its coverage could not distinguish
the six conditions above. A primary-run mutation of full addressing was
rejected by the concatenation fixture. The reviewer did not run a competing
browser or GPU process.
