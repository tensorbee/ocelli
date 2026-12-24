# F-151 review, pass 1

**Reviewed tree**: `84e2d6db55cf9720ed861ce8d951d9d7567dbf13`
**Author / reviewer**: Codex primary and independent Codex reviewer `f151_review`.

## Acceptance challenged

AC1 and AC2, exact pre-display pixels and replay of the recorded presentation.

## Evidence

Independently derived the fixture pixels and confirmed the three F-015
digest constants. Traced the separate photometric declaration and
resolved chain through the public presentation constructor, encoding,
draw and restore.

## Defects

### D1, Contradictory polarity can be attested

A monochrome identity chain can be paired with MONOCHROME1 metadata and
absent Presentation LUT evidence through the public constructor. The live
raster draws black then white, while snapshot restoration builds an
inverting stage and draws white then black from the same stored samples.
Reject a snapshot whose declaration would rebuild a different polarity.
Exercise the public construction path along with both matching controls.
[DICOM PS3.3 C.11.6](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.6.html)

## Smells

None.

## Nitpicks

None.

## Limitations and handoff

The reviewer traced the pinned source and did not run a Rust build.
Prove the conflicting input fails against the replacement candidate.
