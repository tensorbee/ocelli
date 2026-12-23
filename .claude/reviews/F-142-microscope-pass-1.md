# F-142 microscope review, pass 1

**Reviewed**: staged tree e1434942902dd55d89f59a9d7b67f993c271dbbb on S65 design commit eb1d9429.
**Author / reviewer**: Codex root implementation / independent Codex reviewer f142_review.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 through the public setter and grouped Part 10 output, decoding the
literal (0008,0102) SH records against PS3.16 chapter 8. AC2 and AC3 through
the actual F-094 TypeScript author, Rust grouped Part 10 encoding and decoding,
then the new provenance accessor. The significant leading spaces and
newline in the fixture distinguish a legacy reader from a strict new author.
The grouped Unicode and literal backslash case then uses the unchanged
basic facade to check lossless grouping and the old report-level projection
as separate behaviors.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| node with packages/core/src/sr.ts provenanceItems | F-094 author, synthetic legacy text | Executed now | 0, four context children generated |
| rustc test build with staged ocelli_dicom rlib b8aa6591b2e847c3 and serde_json rlib 1a9c337c82ea3dee | Scratch probe in /private/tmp/ocelli-s65-f142-review-pass1 | Executed now | 0 |
| probe review_ --test-threads=1 | Three independent checks | Executed now | 101, one pass and two failures |

## Defects

### D1, fresh SR uses a nonconforming private scheme identifier

The new setter generates five local OCELLI context fields.
annotation_provenance.rs:5 and text_item propagate that identifier into
new fields. The grouped writer serializes the scheme as supplied.
The fresh assisted Part 10 contains five SH values OCELLI and zero 99OCELLI.
PS3.16 chapter 8 requires local and private scheme designators beginning
with 99. Write a conforming 99OCELLI designator for new fields and keep
the legacy OCELLI alias readable. Treat aliases of the same role as
duplicates and exercise that condition before replacement. The raw
wire probe fails even though the package's own reader accepts the bytes.

### D2, reader refuses valid F-094 text after a lossless grouped round trip

annotation_provenance.rs:79 uses the strict new-writer text rule when
interpreting legacy data. Existing provenanceItems emits a nonempty
tool with leading spaces and an algorithm name containing LF. The
grouped Part 10 tree round trips exactly, but the new accessor returns
MalformedContext. That error also blocks upgrading the group through
the setter. DICOM PS3.5 section 6.2 treats leading UT spaces as significant
and permits LF. Keep the legacy read policy distinct from the stricter
new-author policy. Exercise a legacy fixture against the actual grouped
path, with a valid replacement after reading.

## Verified clean

The test fixture with a literal backslash and a Greek character in the
tool value survived grouped Part 10. The basic one-NUM projection returned
the same ordered measurements and retained only the first operator at
report level. Source inspection confirmed exact scheme and value matching,
validation before mutation, and isolation of unrelated or nested children
for canonical input.

## Limitations and handoff

Only synthetic native document behavior was exercised here. No GPU,
browser, full gates or sprint readiness are claimed. Both defects need
independent review and verified tests on a repaired staged tree.
