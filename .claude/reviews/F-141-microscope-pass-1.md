# F-141 microscope review, pass 1

**Reviewed:** Base commit `72570ae1fc63c54df7634034c9b2ff5fcf8d6b23` and working changes to the DICOM crate, its bulk tests, README, DICOM ingest and public API LLD, and sprint records. The bulk codec blob was `85941ea19e801be30d028147b28907d5d0a1c0a4`, the test blob was `60cc67ebd6dfa48db4ecc0d5349822b673dc1160`, and the shared SR document blob was `f9783dea632e054d0d79c9371ee70783ff95a8f2`.

**Author and reviewer:** Codex implementation agent `f141_impl` and independent Codex reviewer `f134_groundwork`.

**Result:** 3 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC1 and AC2 exercised literal version 1 records, a threshold crossed through descendants, ordered mixed content, repeated tracking identity, and exact finite numeric bits. An independent probe checked a spatial coordinate representable in the bulk encoding and outside the Part 10 FL range.
- AC3 audited limits and record slices. The probe placed an impossible child count ahead of a nonfinite measurement to distinguish immediate count rejection from parsing later fields first.
- AC4 exercised the existing Part 10 writer at the handover and the existing TypeScript JSON suite. Reviewed the More disclosure against the backlog and approved F-141 scope.

## Evidence

Executed on macOS 27.0.1 arm64 with Rust 1.97.1 and Node 24.13.0.

| Command or control | Source and input | Evidence stage | Exit and observation |
|--------------------|------------------|----------------|----------------------|
| `bin/ocelli.sh test ocelli-dicom --test bulk_annotations` | Working codec and five native cases | Executed | 0. Five passed. |
| `npx vitest run packages/core/src/measurement-persist.test.ts` | Existing JSON persistence suite | Executed | 0. Five passed. |
| Standalone Rust probe linked to the built `ocelli_dicom` artifact | Synthetic 4,000-root document and a finite SCOORD3D point | Executed | 0. Both public probes returned `Item`. See D1 and D2. |
| Literal boundary with bulk threshold changed from 4,000 to 4,001, then restored | Isolated implementation copy | Author's prior receipt | 101 with `Limit`, then 0 after restoration. |

## Defects

### D1, Impossible child count is checked after allocating record fields

**Where:** `crates/ocelli-dicom/src/bulk_annotations.rs:374` and the check at line 402.

**What:** The decoder reads the child count, then parses and allocates owned strings and coordinate rows. It checks whether any claimed children could fit only after parsing those fields. In a 4,000-root document with the first node's child count changed to `u32::MAX` and its measurement changed to infinity, `read_bulk_annotations` returns `Item` from the later measurement. The impossible count should return `Format` before those fields are read.

**Contract:** The approved F-141 plan and ingest LLD require that the decoder check counts against bounds and remaining bytes before reserving.

**Scope and regression:** Applies to the public binary reader. Check the child claim against the remaining node budget and minimum record bytes immediately after reading the count. Retain the tighter check after parsing the fields. The combined impossible child count and later numeric refusal distinguishes the order.

### D2, Bulk coordinates inherit the Part 10 FL range limit

**Where:** `crates/ocelli-dicom/src/documents.rs:1987` and `crates/ocelli-dicom/src/bulk_annotations.rs:192`, with the same validation on read.

**What:** The shared coordinate validator requires the value to remain finite after narrowing to f32. A SCOORD3D POINT with `[1e40, 1.5, 2.5]` has valid cardinality and finite f64 components. `write_bulk_annotations` returns `Item` even though version 1 encodes f64 and the existing TypeScript content validator accepts finite f64 coordinates.

**Contract:** The approved bulk layout and ingest LLD preserve finite f64 coordinates. The established Part 10 writer uses FL and retains its existing validation.

**Scope and regression:** Applies to both public bulk entry points. Round-trip the coordinate exactly through bulk storage and show that writing the same valid-shaped content through the Part 10 SR writer still refuses it.

### D3, The More row gives a stale account of the Rust annotation foundations

**Where:** `examples/folder-viewer/src/more.html:1225`.

**What:** The row lists F-140 and F-141 but describes coded concepts as planned and omits bulk storage. The F-140 backlog entry is done, and README documents the Rust measurement and bulk APIs.

**Contract:** The microscope requires affected More claims to match the tree. F-141 adds a Rust storage capability, and its approved plan leaves existing viewer actions intact.

**Scope and regression:** Update the existing capability text to name the Rust typed concepts and bulk storage, with the still-pending provenance work named separately. Keep the observed GSPS workflow leaves tied to their existing actions.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The version, reserved field and known bitmap mask are checked. Checked slice extraction constrains each node to its declared subtree. The reader checks header counts, the final node budget and unexplained bytes. The literal fixture confirms writing and reading the v1 layout. The nested case confirms ordered children, repeated tracking identities, UTF-8 and exact bits for admitted geometry. The checked depth boundary distinguishes levels 64 and 65. The focused Part 10 and JSON cases preserved their existing 4,000-node behavior.

## Limitations and handoff

The independent run did not materialize a physical 256 MiB or one-million-node collection, simulate allocator failure or execute the staged feature profile. The implementation agent owns remediation. A new independent pass is required for the repaired product.
