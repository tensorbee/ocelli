# F-276, Pyramid means across differing rescales and padding

**Status**: approved
**Epic ref**: E30.8
**Sprint**: S50
**Estimate**: 2w

## Normative source, transcribed

`docs/hld/16-volume-representation.md`, section 19:

```text
- **Layout.** One contiguous allocation, x fastest then y then z. Slice n starts at n \* dims\[0\] \* dims\[1\] \* bytes_per_voxel. Do not introduce a per-slice Vec; the whole point is a single upload region.
```

`docs/hld/26-differentiating-capabilities.md`, section 30:

> **Level selection** compares projected voxel size against screen pixel size.

PS3.3 C.11.1 defines `Output units = m*SV + b`. PS3.3 C.7.5.1.1.2
defines Pixel Padding Value and Pixel Padding Range Limit as inclusive
bounds in original stored pixels, before the modality transform.
[Modality LUT Module](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.html)
[Pixel Padding Value](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.5.html#sect_C.7.5.1.1.2)

## What the specification does not cover

F-119 defines exact-overlap box weights. F-222 defines existing floating-point
non-finite behavior. For two slices whose affine coefficients differ, refuse
a coarse box that spans both. This keeps generated children in the source
storage domain and avoids adding per-level GPU sample formats before F-120.
If valid samples exhaust an integer box, refuse that coarse level by name.
A child with no finite F32 samples still becomes the F-222 canonical NaN.

## Problem and reproducer

At `07c01219`, `Volume::downsample_level` averages every stored sample and
`generate_pyramid` calls it without source metadata. With stored samples
10 and 20, intercept 0, and slopes 1 and 2, the two modality values are
10 and 40. Stored mean 15 interpreted through the first transform gives
15, while the actual modality mean is 25. Current code produces 15
and cannot diagnose the disagreement. A padding sample included in the
weight and numerator also changes the output.

## Scope, API and compatibility

Both generated-level entry points take an explicit source input, using an
enum with one raw-data variant and one DICOM variant that borrows a slice of
descriptors. A DICOM descriptor names the modality form, slope, intercept, and optional
stored padding range. Refuse a Modality LUT Sequence by name at this seam. Descriptor order is level 0's sorted z order. The caller
supplies verified stored-space bounds from the existing padding parser.
Raw inputs retain F-119 and F-222 behavior. Reject partial metadata, non-finite
bounds and invalid modality coefficients. Retain both declared padding endpoint
orders, so the range predicate includes the endpoints in either order. The two public Rust signatures change together and return a pyramid error
that preserves existing volume refusals. New metadata and integer empty-box
refusals belong to that pyramid error and require no Wasm error codes.
In-tree raw callers
migrate explicitly, and no published JS binding or production consumer calls
either signature. Generated samples have already excluded their source's
padding, so later consumers do not reapply input padding tags to children.
Existing VoxelKind, layouts,
rounding and spacing stay applicable. Caller-supplied `append_level` remains
a byte operation. No new DICOM decoding or public JS exports.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Single coarse level | `Volume::downsample_level` in `levels.rs` | Provide raw or DICOM source facts before computing | A level of the existing type or a named refusal |
| Full axis rebuild | `Volume::generate_pyramid` | Validate incomplete level first and atomically replace the old coarse axis | Every level generated from level 0, or the old bytes remain usable |
| Existing raw callers | F-119 and F-222 native fixtures | Pass raw data explicitly | Existing bytes and geometry |
| Future F-120 LOD selection | DICOM assembly's ordered frame facts, then `cut_level_brick` | Key the descriptors by `Volume::order`, never retrieval order | Brick bytes use the same units and indexing as level 0 |

No production Rust caller generates a coarse axis at this source identity.
`group_planes` already refuses unequal rescale across its admitted volume.
Maintain its stricter MPR policy. Where it provides facts for later LOD,
preserve each slice's own signed padding range.

## State transitions and invariants

| Entry point / starting state | Input | Result | Refusal and preserved state |
|---|---|---|---|
| Full volume | Compatible source and output shape | Append one level or atomically replace the coarse axis | On any refusal the level 0 bytes, presence and all prior levels remain |
| Incomplete volume | Any source input | No computation | Existing SliceNotPresent |
| Full volume with generated levels | Successful slice placement | Prior coarse axis drops through existing place behavior | Failed place preserves old bytes and levels |

## Ownership, commit and recovery

Borrow source metadata for the operation. For a requested child z slab,
validate affine compatibility over every covered parent slice before reading
samples. Refuse before publishing any generated level. For a full rebuild,
stage the new contiguous coarse suffix and level entries before replacing the
current suffix. A duplicate call still computes from the same level 0
bytes and produces the same suffix. Temporary allocation is outside a frame.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage |
|----|--------------------------------|--------------------|-------------------------------|----------------|
| AC1 | Two contributing slices have slope 1 and 2, then an independent run varies only intercept | Each collapse refuses ModalityDisagreement and keeps prior levels byte-for-byte | Comparing slope alone, transforming all samples with first slice, or publishing a partial coarse level | Native fixture |
| AC2 | [1,1,3] becomes [1,1,2], samples [-2000, 10, 40] and only z0 has padding [-2000,-1999] | First box weights [2,1] produce 10 after exclusion, second [1,2] gives 30. PS3.3 C.7.5.1.1.2 | Retaining padding weight, testing the rescaled value or treating every overlap as unit weight | Native fixture |
| AC3 | Two boxes exercise padding at both endpoints, an adjacent valid value, and the same stored number on another slice with no padding | Inspect resulting bytes and integer ties-away rounding. PS3.3 C.7.5.1.1.2 | Open bound, reversed range rejected, unsigned reinterpretation or one range for the whole volume | Native fixture |
| AC4 | All contributors in a child are padding after a valid prior level exists | Integer child gives named all-padding refusal and valid retry succeeds. F32 empty child retains canonical NaN. A separate [513,1,4] U8 volume has slope 1 for z0 and z1 and 2 for z2 and z3, so the first coarse level stages and the second refuses. Check the previous suffix and old `cut_level_brick` bytes, then retry with compatible facts | Inventing zero or clearing previous levels on a late refusal | Native fixture |
| AC5 | x-only reduction of separate slices with different affine coefficients | Each child covers a single parent z, so the raw-domain result for that slice is independent | Refusing global coefficient differences even when no box mixes them | Native fixture |
| AC6 | Invalid source descriptor count, invalid range and incomplete source | Each malformed case refuses and a subsequent valid generation succeeds | Silently defaulting missing metadata or allowing malformed numeric source data | Native test |
| AC7 | A valid coarse value equals an input padding value, e.g. -1 and 1 merge to 0 with 0 reserved on one parent | The output and brick contain valid stored 0 | Reserving any source padding code for derived samples | Native fixture |
| AC8 | Raw integer and F32 inputs exercise ties, non-finite exclusion, canonical NaN and negative zero | Existing pyramid regression suite | Inadvertently altering F-119 or F-222 behavior | Native regression |

## Approach

Reuse the parent spans and exact-overlap arithmetic in `levels.rs`. Sum both
the product and the included weight for each integer child, then call the
existing nearest, ties-away rounding. The F32 path filters stored padding
and non-finite inputs before its existing narrowing. Keep the padding range
predicate in the shared stored-range provider. F-120 must explicitly choose
DICOM metadata at the consumer boundary when it lands.

## Dependencies, write ownership and resources

F-119 and F-222 are done. Main write set is `levels.rs`, named refusal
declarations or their exhaustive mappings, pyramid fixtures and volume LLD.
Coordinate shared volume error mapping with F-203 before integration.
No GPU or corpus exclusive resource.

## Verification and evidence reuse

Run `bin/ocelli.sh test ocelli-volume --test pyramid` and the full crate
suite. Record a semantic OLD RED using the raw ignored-padding case and a
controlled dropped-exclusion mutation on the new path. Run the cross-target
checks for any affected exhaustive wasm refusal mapping and the feature
profile on the final staged tree.

## Boundary and tier

- wasm-bindgen: unchanged
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): shared Rust construction, no new draw capability
- Tier B (WebGL2): same
- Tier C (CPU): same

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | Correct or named-refused stored means against PS3.3 C.11.1 and C.7.5.1.1.2 | `crates/ocelli-volume/tests/pyramid.rs` |
| Native regression | Prior level structure, integer rounding and F32 behavior | `crates/ocelli-volume/tests/pyramid.rs` |

## Parity surface covered

None directly. F-120 consumes the level axis later.

## Deviations

None.

## LLD impact

Document metadata, refusal atomicity and the raw-domain contract in
`docs/lld/volumes.md`.

## User-facing documentation impact

No viewer control or availability change.

## Open questions

None. The backlog delegates the storage-domain choice to design.
