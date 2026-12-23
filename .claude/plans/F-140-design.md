# F-140, SNOMED CT and UCUM coded concept library

**Status**: approved
**Epic ref**: E34.2
**Sprint**: S63
**Estimate**: 6w

## Normative source, transcribed

From `docs/hld/26-differentiating-capabilities.md` section 34:

```text
The in-memory type **is** a DICOM SR content-item tree. The drawing layer renders from it; it does not own it.
```
>
> Concepts coded with **SNOMED CT and UCUM** from a small typed library, which makes every measurement training-data-grade by construction.

## What the specification does not cover

The initial catalog covers length, area and volume, and the corresponding
linear, square and cubic metric units from PS3.16 CIDs 7460 to 7462 and
7470 to 7472. Expose the finite set as Rust enums and preserve the existing
general-purpose SR tree and writer for data outside the catalog.

## Problem and reproducer

At the S62 tag a Rust caller of `write_tid1500` has to fill a free-form concept
and unit by hand. Two otherwise identical NUMs can carry millimeters and
square millimeters for an area. The existing tree and wire format can
represent both, so authoring needs a typed entry point in Rust.

## Scope, API and compatibility

Add `MeasurementConcept`, `MeasurementUnit` and `measurement_item` to
`ocelli-dicom`. The constructor takes the two enums and an f64 and returns a
NUM `ContentItem` or refuses incompatible dimensions or a nonfinite value.
Use the DICOM code/scheme/meaning triplets and case-sensitive UCUM spelling.
A typed item goes through the existing numeric writer. Preserve existing SR
JSON fields and open-code parsing and writing. Preserve the established viewer
measurement and import behavior, including local record items and aliases
at the viewer entry point.

## Consumer and provider map

| Consumer / entry point | Provider | Caller context | Observable output |
|---|---|---|---|
| Rust author constructing a physical NUM | Typed measurement catalog and constructor | Explicit dimension and numeric value | Valid NUM or refusal |
| Basic SR writer | Existing NUM serializer and shared UCUM scheme identifier | Existing typed or free-form SR tree | DICOM concept and unit sequences |
| SR reader and Folder viewer | Existing document APIs | Imported SR and existing annotations | Existing code identity and behavior |

## State transitions and invariants

Pure construction and serialization. Refusal produces no NUM. Unit selection
does not convert the supplied value or guess a unit from a label.

## Ownership, commit and recovery

The caller owns the returned tree. Construction has no external side effects.
Document serialization remains owned by the existing writer.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|---|---|---|---|---|
| AC1 | Each enum entry returns exact PS3.16 code and meaning | Literal reference table test | Wrong dimension, code or uppercase UCUM prefix | Rust |
| AC2 | Finite compatible length, area and volume form typed NUMs, incompatible or nonfinite inputs refuse | Constructor controls across dimensions | Arbitrary strings or silent normalization | Rust |
| AC3 | Typed NUM serializes and reads back expected concept, number and UCUM value | Existing TID 1500 Rust paths, inspect the encoded scheme as well | Code fields transposed or substituted | Rust |
| AC4 | A separately supplied noncatalog concept remains round-trippable | Existing free-form and Folder viewer SR tests | Catalog applied to imports or general-purpose writer | Integration |

## Approach

Keep the catalog near `documents.rs`, use the existing `Concept` and
`ContentItem` and share the UCUM scheme where it is written. Verify entries
against the named PS3.16 context groups and cite them next to the catalog.

## Dependencies, write ownership and resources

F-095 is done. Rust documents, tests and the DICOM ingest LLD are the product
write set. Sprint ledgers are reserved for serial completion.

## Verification and evidence reuse

Run ocelli-dicom check, tests and clippy and the Folder viewer document
regressions. Bind completion and consolidated receipts to the final staged
tree. Existing behavior in the showcase viewer is the compatibility control.

## Boundary and tier

- wasm-bindgen: untouched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tiers A, B and C: no GPU dependency

## Parity surface

Section B's annotation tool classes retain their current behavior. The Rust
authoring catalog adds code construction for those SR APIs. There is no new
tool class or viewport behavior.

## Tests

| Kind | Required control |
|------|------------------|
| Regression | Literal PS3.16 catalog values, typed dimension refusals and SR writer/readback. |

## LLD impact

`docs/lld/dicom-ingest.md` describes the new Rust authoring entry point.

## User-facing documentation impact

Document the Rust authoring API in the DICOM ingest LLD and README. Existing
viewer instructions and supported tools retain their current meaning.

## Open questions

None.
