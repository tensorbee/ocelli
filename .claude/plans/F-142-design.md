# F-142, annotation provenance

**Status**: approved
**Epic ref**: E34.4
**Sprint**: S65
**Estimate**: 5w

## Normative source, transcribed

[HLD section 34](../../docs/hld/26-differentiating-capabilities.md#34-standards-native-annotations).

> **Provenance on every annotation**: tool, engine version, algorithm and version where one was involved, and operator.

## What the specification does not cover

F-094 defines the existing Ocelli observation-context convention. Use its
local concept values tool, engine, algorithm and operator, and add
algorithmVersion. Read historical OCELLI codes and write 99OCELLI, following
the private designator rule in [DICOM PS3.16 chapter 8](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/chapter_8.html). Use direct TEXT children with HAS OBS CONTEXT on the
measurement group. This is an extension of the extensible measurement
group, using local code semantics. Document-level observers and the DICOM
algorithm template retain their separate meanings. See
[DICOM PS3.3 A.35.13.3.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.35.13.3.html)
and [PS3.16 TID 1501](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/chapter_A.html#sect_TID_1501).

## Problem and reproducer

At the S64 base, F-094's TypeScript helper can create local context children
but has no algorithm version. A Rust caller must build and interpret those
nodes directly. The basic SR writer produces a flat one-NUM-per-group
view and derives a report-level observer from the first operator, which
cannot convey different operators for different annotations.

## Scope, API and compatibility

Expose borrowed Rust types AnnotationProvenance and AnnotationAlgorithm,
and read_annotation_provenance and set_annotation_provenance for DCM
125007 Measurement Group content items. A manual annotation needs the
tool, engine version and operator. An algorithm-assisted annotation also
needs an algorithm name and version. New text must be nonempty, free of control
characters and have no outer whitespace so it survives DICOM padding.
Return a typed error for a wrong target, invalid proposed values or
malformed existing fields. An unannotated legacy group reads as absent.
A valid legacy algorithm name without a version reads with an absent
version. Read existing significant leading spaces and UT formatting per
[PS3.5 section 6.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_6.2.html).
New writes require the version when an algorithm is supplied.

Use the grouped TID 1500 API for SR round trips and the existing bulk API
for large collections. Preserve byte-layout compatibility with existing
JSON and bulk schemas. The legacy basic SR facade retains its report-level,
one-NUM projection. The Folder viewer has no operator capture or properties
display for these fields in S65.

## Consumer and provider map

| Consumer | Provider | Observable result |
|----------|----------|-------------------|
| Rust annotation author | Setter on the chosen content item | One set of direct provenance children |
| Rust annotation reader | Borrowed accessor on the chosen item | Complete, legacy partial, absent or typed malformed result |
| Grouped Part 10 and bulk | Existing ordered ContentItem codecs | Each group retains its provenance and unrelated children |
| Existing basic SR and viewer consumers | Existing projection and mark authoring | Existing behavior |

## State transitions and invariants

Validate the new input and existing fields before mutation. An update
replaces recognized direct fields as a set. Their canonical order is
tool, engine, algorithm, algorithmVersion, operator, appended after
unrelated children. A manual update removes the previous algorithm pair.
Treat current and legacy scheme identifiers as aliases for these values, and require the expected relationship, leaf value
type and payload. Duplicate or malformed local fields refuse without
changing the group. Unrelated codes and nested content retain order.
An identical repeated set yields the same tree.

## Ownership, commit and recovery

The caller selects and mutably borrows one group. Validation is read-only
until the setter accepts the replacement. Readers borrow from the same
group. Nothing resolves provenance through report order, siblings or a
document-level operator.

## Numbered acceptance inventory

| ID | Expected observation | Evidence and wrong behavior rejected | Stage |
|----|----------------------|--------------------------------------|-------|
| AC1 | Manual and assisted values produce the literal local code identities and typed values | Rust test checks direct child scheme, relationship, type, values and algorithm version | Implementation |
| AC2 | Two groups with distinct tracking identities, values and sources survive grouped Part 10, editing one group and a second round trip | Native consumer test checks by tracking UID and includes an old group without metadata. Rejects report-wide or order-based attribution | Implementation |
| AC3 | New provenance and a legacy algorithm name without version survive JSON and the exact 4,000-node bulk tier | Native codec tests reject lost versions, upgraded legacy values or incorrect ordering | Implementation |
| AC4 | Invalid updates, duplicates and misplaced fields refuse atomically. An identical retry is stable and a manual update removes the algorithm pair | Native control compares whole groups and confirms unrelated children and sibling groups remain distinct | Implementation |

## Approach

Keep the schema beside the Rust DICOM content model in
annotation_provenance.rs. Reuse ContentItem and its encoders without new
serialized fields or a duplicate annotation representation.

## Dependencies, write ownership and resources

F-094 is complete. S64's F-141 supplies bulk persistence. One serial
writer owns the Rust module, its synthetic tests and delivery records.
The grouped writer and viewer routes keep their current schemas. The
focused proof uses no GPU or corpus.

## Verification and evidence reuse

Run the dedicated Rust integration test, independent microscope review,
and the feature profile over the staged tree. Run an acceptance mutation
that omits algorithmVersion and confirm the public authoring proof fails
before restoring the implementation. Metadata changes require a fresh
receipt. Consolidated sprint acceptance follows story completion.

## Boundary and tier

- wasm-bindgen: untouched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): n/a
- Tier B (WebGL2): n/a
- Tier C (CPU): n/a

## Tests

Native synthetic fixtures exercise typed values, identity, previous
records, repeated writes and both content-preserving storage paths.

## Parity surface covered

Appendix B names TID 1500 under adapters. F-142 covers local per-group
provenance in the Rust content-preserving TID 1500 path and Ocelli binary
storage.

## Deviations

None.

## LLD impact

Document the public Rust accessor and setter, local context convention
and choice of persistence path in the public API and DICOM ingest LLDs.

## User-facing documentation impact

Mention the Rust API in README and the Folder viewer capability table.

## Open questions

None. The Rust allocation and F-094's existing local-code convention
determine the public surface. The intake makes a viewer display optional.
