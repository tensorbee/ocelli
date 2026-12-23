# F-141, bulk annotations for very large collections

**Status**: approved
**Epic ref**: E34.3
**Sprint**: S64
**Estimate**: 8w

## Normative source, transcribed

[HLD section 34](../../docs/hld/26-differentiating-capabilities.md#34-standards-native-annotations).

> Concepts coded with **SNOMED CT and UCUM** from a small typed library, which makes every measurement training-data-grade by construction.
>
> **Two tiers**, following SLIM: SR for semantics, a bulk binary representation once object counts pass a few thousand. The moment a model annotates every nucleus or every nodule, SR is the wrong container.

## What the specification does not cover

[F-096](F-096-design.md) establishes the local boundary at 4,000 content nodes.
Use a versioned Rust binary format for Ocelli's SR content trees. DICOM
Microscopy Bulk Simple Annotations is a separate IOD with its own coverage
and coordinate rules. [DICOM PS3.3 C.37](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.37.html).

## Problem and reproducer

The existing JSON measurement persistence refuses a collection at the
4,000-node limit. The Rust document API has no corresponding bulk form.

## Scope, API and compatibility

Add Rust bulk encode and decode entry points for ordered `ContentItem`
roots. Specify a magic identifier, version, root and node counts, bounded
records and checked binary fields. Preserve identity, geometry, concept,
units, provenance children and references through the exact tree schema.
Existing SR and local JSON routes retain their established limits and
semantics. The allocation is a Rust-layer story.

Version 1 starts with the eight bytes `OCABULK\0`, a little-endian u16
version, a zero u16 reserved word, and little-endian u32 root and node
counts. Each node begins with a u32 record length, a u32 child count and
a u16 presence bitmap for its optional fields. The record holds its value
type and concept first, then occupied optional fields in the order
`relationship`, `text`, `number`, `unit`, `unit_meaning`, `unit_version`,
`code`, `uid`, `sop_class`, `sop_instance`, `frame`, `graphic`,
`points`, and `frame_of_reference`. Concept tuples use scheme, value and
meaning. Strings use a u32 byte length and UTF-8. Numeric fields preserve
little-endian f64 or i64 bits. Each points row uses a length and ordered
f64 values. Children follow in order. Record lengths exclude their own
prefix and include subtree bytes.

Admission requires 4,000 to 1,000,000 nodes, at most 64 nested nodes,
and at most 256 MiB of encoded data. Strings have a 1 MiB limit.
The decoder checks claims against both these limits and remaining bytes
before reserving. It rejects unknown optional bits and unexplained
bytes. Repeated tracking identities retain their records and order.
Writing checks the same size, depth and finite-value rules before returning
bytes. Reuse the resolved source and relationship semantics from the
DICOM document module without inheriting the SR transport's 4,000-node cap.

## Consumer and provider map

| Consumer | Provider | Observable result |
|----------|----------|-------------------|
| Rust bulk callers | Existing content-tree model with a bounded binary codec | Ordered collection or typed failure |
| Existing SR consumers | Existing TID 1500 library | Existing standards-native behavior |
| Viewer annotation persistence | Existing JSON and annotation state | Existing measurement workflow |

## State transitions and invariants

Parse and encode a complete collection or refuse. Validate the envelope,
counts, depth, finite numeric fields, framing and truncation. Validate
bounds before allocation and preserve the order of roots and children.

## Ownership, commit and recovery

Inputs are borrowed and results are owned. A parse error returns no partial
collection. The caller chooses publication after successful decoding.

## Numbered acceptance inventory

| ID | Expected behavior | Evidence and wrong implementation rejected |
|----|-------------------|---------------------------------------------|
| AC1 | Exactly 4,000 nodes enter the bulk tier, including nested content | Native boundary tests reject counting roots instead of nodes |
| AC2 | Large mixed trees retain code identity, references, tracking identity, geometry and order | Native exact-value round trip and literal binary controls |
| AC3 | Wrong versions, lengths, counts, depth or trailing bytes refuse before returning partial trees | Native byte mutations and limit tests |
| AC4 | Existing SR and JSON consumers continue to obey their declared limit | Existing writer and measurement persistence suites |

## Approach

Use checked lengths and fixed-endian numeric and string representations.
Use existing content-item validation where its semantics apply. Document the
binary field order, exact distinction between versions and finite-value rules.

## Dependencies, write ownership and resources

F-140 is complete. The Rust DICOM crate, its tests, README, LLD and shared
delivery ledgers are in scope. This story uses no GPU.

## Verification and evidence reuse

Use the public encode and decode path against a large synthetic corpus of
comments, measurements and spatial references. Independently check literal
record values and the malformed-input rejection paths. Apply the feature
profile to the final staged tree.

## Boundary and tier

- wasm-bindgen: untouched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tiers A, B and C: independent of the GPU

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | PS3.3 section 8.8 and PS3.16 context-group code identities survive storage | Native Rust |
| Regression | Threshold, framing, finite coordinates, preservation and stable order | Native Rust |

## Parity surface covered

Annotation data representation. Viewer tool availability is independent
of the Rust storage tier.

## Deviations

None.

## LLD impact

DICOM ingest and the annotation persistence documentation.

## User-facing documentation impact

Document the Rust bulk API in README and the viewer's More page. The
viewer actions and their support status remain the same.

## Open questions

None. The versioned Rust binary representation follows the story's layer
and the threshold already established in F-096.
