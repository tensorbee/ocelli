# F-143, Runtime discovery of whole-slide pyramids

**Status**: approved
**Epic ref**: E35.1
**Sprint**: S76
**Estimate**: 10w

## Normative source, transcribed

From [HLD section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> **Pyramids are discovered, not assumed.** DICOM VL Whole Slide Microscopy objects carry no pyramid awareness [ … ] it is reconstructed at runtime from instance metadata, and must tolerate variable downsampling factors between levels, inconsistent tile sizes, missing frames and mixed compression within one slide. Radiology's regular-grid assumption does not hold here.

The current DICOM standard supplies an optional Pyramid UID for grouping.
It does not enumerate levels or the tile locations from that UID. Read
the VOLUME flavor and the spatial constraints in [PS3.3 A.32.8](https://dicom.nema.org/medical/dicom/2024b/output/chtml/part03/sect_A.32.8.html).
Use [PS3.3 C.8.12.14](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.14.html)
for the total matrix, origin and orientation and
[PS3.3 10.7](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_10.7.html)
for row then column spacing in mm. Per-frame positions and optical
paths use [PS3.3 C.8.12.6](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.6.html).
Sparse or absent organization uses explicit positions. Full order
varies column first, then row, focal plane, and optical path, in the
sequence's order. [PS3.3 C.7.6.17.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_c.7.6.17.3.html)
Logical concatenation offsets are zero-based, and the original SOP Instance
UID must agree across pieces. SOP-local frame numbers for consumers are
one-based. [PS3.3 C.7.6.16](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.16.html)

## What the specification does not cover

One call discovers one selected Study, Series and Frame of Reference.
Require any declared Pyramid UID to agree across the admitted inputs.
For a legacy series without Pyramid UID the caller supplies a coherent
set from that series. Refuse mixed declared and undeclared identities
rather than guessing their membership. Treat LABEL, THUMBNAIL, OVERVIEW
and retired LOCALIZER as auxiliary objects. Use positive row and
column spacing as level identity. Levels must be ordered nondecreasingly
in both axes. Refuse incompatible geometry at one spacing, duplicate
instance identities and ambiguous exact sparse tile origins for the
same optical path and focal position. Preserve overlapping sparse tiles
with distinct origins. Accept different tile sizes across levels and
across sparse instances within a level.

## Problem and reproducer

A collection of local VL Whole Slide Microscopy instances with reversed
input order, non-power-of-two anisotropic scales, compressed and native
transfer syntaxes, and gaps cannot currently produce a shared tile
index for a later consumer. The CT volume pyramid generates levels from
voxels already in memory. It cannot describe acquisition metadata.

## Scope, API and compatibility

Provide `ocelli_dicom::discover_slide_pyramid(&[&[u8]]) ->
Result<SlidePyramid, SlidePyramidError>`, using the current borrowed
Part 10 source index. The output owns a set of `SlideLevel` records, their
SOP and transfer-syntax references, local frame counts and geometry.
`SlideInstance::tile(frame_number)` returns the tile's zero-based
column/row origin, edge-clipped extent, optical path and focal position.
Sparse z positions retain the encoded numeric coordinate. Each SOP uses
its own aligned sparse grid under PS3.3 A.32.8.4. Full focal
planes preserve their implicit zero-based ordinal. Expose an iterator
over discovered levels and instances through their record fields.
Bounds apply to instance count, metadata parser workspace per instance
and retained explicit sparse tiles. Full frame intervals stay compact. Validate supplied physical positions
using slide orientation, pixel spacing, and focal spacing, with the existing
DICOM geometry tolerance. Require Number of Optical Paths for TILED_FULL.
Tile retrieval, rendering, colour and the unified scene remain their
scheduled consumers. Neither the folder viewer nor existing readers
gain a new path in this story.

## Consumer and provider map

| Consumer | Provider | Policy | Observable result |
|----------|----------|--------|-------------------|
| Rust caller with selected Part 10 instances | Borrowed source index and slide pyramid discovery | Honor per-instance transfer syntax and instance identity | Sorted resolutions and retained tile metadata |
| S77 frame retrieval | SOP, syntax, local frame count and tile geometry on the discovered instance | One-based SOP-local frame numbers | Addressable frame without inventing tiles in a missing interval |
| Existing stack and volume routes | Existing metadata and render paths | Preserve their current admission | No new viewer control or render mode |

## State transitions and invariants

Discovery produces a complete result or a structural refusal. It publishes
no partially admitted level. Full layers come from one complete standalone
instance or one concatenation whose supplied intervals do not overlap.
A missing concatenation member leaves a hole. Concatenation pieces
must share the original SOP UID and common grid. One result admits a
single representation of each original SOP. Within a layer, full instances
must agree on their implicit frame layout and cannot be combined with
sparse groups. Explicit full positions and optical paths, when supplied,
must agree with the implicit address.

## Ownership, commit and recovery

Encoded bytes belong to the caller. The existing index borrows native
and encapsulated source metadata and retires after projecting the instance.
The result owns only data needed for the next consumer. A failed call leaves
the prior result available to its caller, and a corrected call can succeed.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage |
|----|-------------------------------|--------------------|------------------------------|----------------|
| AC1 | Reversed mixed-encoding VOLUME instances and an auxiliary thumbnail | Metadata fixtures prove physical spacing order and independent scale ratios | File ordering, assumed 2x scaling or promotion of preview image | Feature |
| AC2 | Non-square TILED_FULL grid with paths, focal planes, and a missing middle concatenation member | Compare observed local frame addresses, edge extents, and omitted interval against hand-derived coordinates | Tile/frame transposition, one-based offset mistake or address shifting across a gap | Feature |
| AC3 | Sparse frames in non-spatial order, across differently sized instances | Check only encoded positions and their exact SOP-local frames, including a hole and another z plane | Dense inference, single tile-size assumption, or optical/focal channel collapse | Feature |
| AC4 | Ambiguous or malformed geometry, duplicate source, invalid framing, incompatible identities, and conflicting full intervals | Require named refusals, verify a corrected adjacent input | Accepted but wrong frame association | Feature |
| AC5 | Large implicit counts and an oversized explicit request | Check implicit lookup with no dense allocation and verify capacity refusal | Memory proportional to total full tile matrix or unchecked multiplication | Feature |
| AC6 | Existing package, viewer and oracle entry points | Full equipped sprint gate and candidate comparison | Regression in unrelated delivery surfaces | Integrated |

## Approach

Add the story to `ocelli-dicom`. Reuse the existing Part 10 `Envelope`,
`DataSet`, byte order and decimal parser. Keep full ranges and a vector of
sparse frame positions in the instance model. Resolve sparse macros from
per-frame or shared groups, with a structural refusal for both at once.
Read Pixel Measures only from its mandatory shared group.
Build levels using exact numeric spacing and validate structural identity
before granting frame lookup. DICOMweb frame selection, pixel decoding
and scene composition are deferred to their assigned stories.

## Dependencies, write ownership and resources

F-119 establishes handling of multi-resolution data and is complete.
F-143 runs serially in the canonical worktree. The expected write set
is the DICOM crate, synthetic tests and sprint records. The equipped GPU
and browser remain exclusive during the consolidated gate.

## Verification and evidence reuse

Run focused tests and clippy for `ocelli-dicom`, the feature floor and
corpus, and then the equipped sprint gate and comparison against the
final exact tree. The fixture bytes are generated by the tests. No
external slide dataset or renderer forms the acceptance oracle.

## Boundary and tier

- wasm-bindgen: unchanged.
- Pixels across the boundary: none.
- Render-loop allocation: none.
- unsafe: none.
- Tier A (WebGPU): not applicable.
- Tier B (WebGL2): not applicable.
- Tier C (CPU): not applicable to rendering.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | PS3.3 C.7.6.17.3 full ordering, C.7.6.16 offsets, C.8.12.6 sparse tile positions and 10.7 physical spacing | DICOM crate synthetic Part 10 tests |
| Unit | Refusal, no fabricated coordinates, and compact large full ranges | DICOM crate |
| Integration | Existing viewer, package, and oracle gates stay green | Equipped sprint profile |

## Parity surface covered

The discovered metadata is groundwork for WHOLE_SLIDE. Appendix B has
no viewport observation from metadata discovery alone.

## Deviations

None proposed.

## LLD impact

Update `docs/lld/dicom-ingest.md` with admission and addressing.

## User-facing documentation impact

The changelog describes the Rust metadata API. The viewer help and
capability matrix continue to describe whole-slide viewing as planned.

## Open questions

None. The sprint allocation assigns retrieval and viewer delivery to
later stories.
