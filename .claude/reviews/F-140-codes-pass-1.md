# F-140 review, pass 1

**Reviewed**: Working implementation over `b8c398b3d00cd9c73aa5d1c84a28a7dd238f592b`.
The reviewed `measurement_codes.rs` blob is `bf808c01f2272934a38e697b00bb96c427d39a0b`.
The reviewed `documents.rs` blob is `a5f101840092e9d9b39e1c077c6ae7e48ef562e8`.
Also reviewed the public re-exports, README and ingest LLD changes.
**Author / reviewer**: Codex sprint lead / independent Codex subagent f140_review.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 and AC2. Checked the three SNOMED CT identifiers and all ten UCUM
spellings and meanings against the DICOM context tables. A mutation changes
the square millimeter code into a cubic code and fails the production
catalog's literal assertion. The length, area and volume validation matrix
checks the dimension of each unit against all three concepts.
[DICOM PS3.16 CID 7460](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_CID_7460.html),
[CID 7461](https://dicom.nema.org/medical/DICOM/current/output/chtml/part16/sect_CID_7461.html),
[CID 7462](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_CID_7462.html),
[CID 7470](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_CID_7470.html),
[CID 7471](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_CID_7471.html),
[CID 7472](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_CID_7472.html).

AC3 and AC4. The author's basic writer round-trip checks the concept, unit
value and number. An independent grouped writer challenge places a typed
volume at 0.125 cubic micrometers beside an open-code measurement with a
versioned seconds unit. The Rust grouped reader recovers both items. An
independent pydicom traversal reads the nested Concept Name and Measurement
Units code sequences and verifies each scheme, value, meaning and version.
The combination rejects a grouped route that substitutes the basic writer's
unit label or filters noncatalog items.

## Evidence

| Command / selected cases | Source and input identity | Execution | Exit and observation |
|--------------------------|---------------------------|-----------|----------------------|
| `bin/ocelli.sh test ocelli-dicom --lib` | Working implementation, synthetic numbers and UIDs | Sprint lead's current log at `/private/tmp/ocelli-f140-test.log` | 68 passed, including the catalog and basic writer controls |
| Isolated `rustc --edition=2024 --test -A dead_code` catalog variant | Copy of the pinned catalog and extracted SR struct fields, then one code literal changed in the copy | Reviewer on macOS, Rust 1.97.1, logs under `/private/tmp/ocelli-f140-review.BQmfEf` | Control exits 0. Mutation exits 101 on the UCUM code comparison |
| `bin/ocelli.sh cargo build -p ocelli-dicom --lib`, then `rustc --edition=2024` linked against that library | `grouped.rs` under the review evidence path, two synthetic NUMs | Reviewer on macOS, using public grouped writer and reader | Exit 0, both items recovered |
| `.venv/bin/python grouped_read.py grouped.dcm` | The synthetic grouped output and independently specified tag values | Reviewer in the review evidence directory | Exit 0, code triplets, number and version match |

## Defects

None found.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The constructor rejects incompatible dimensions and nonfinite values. It
creates a NUM in the existing tree representation. Unit selection performs
no conversion. The grouped writer preserves descriptive unit meaning and an
existing caller's optional coding scheme version. The basic writer retains
its documented compact label. DICOM code identity is the coding scheme and
code value. [DICOM PS3.3 section 8.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_8.3.html).

## Limitations and handoff

This pass covers native Rust and independent reading of a synthetic grouped
report. The sprint lead owns the planned viewer regression and final
staged-tree verification.
