# F-124, 4D and time-series as a first-class chunked axis

**Status**: approved
**Epic ref**: E30.6
**Sprint**: S55
**Estimate**: 12w

## Normative source, transcribed

HLD [§30](../../docs/hld/26-differentiating-capabilities.md):

> Residency is the view frustum intersected with the current level of detail, recomputed per frame against a byte budget. GPU memory becomes a configured number rather than a function of series size.

> Bricks are 128³, or 64³ for sixteen-bit data, addressed through a 3D indirection texture.

> The cache is ocelli-cache with a brick key - no second cache.

> Prefetch runs along the scroll axis, which is where the next request almost always is.

> Time is another chunk axis. This is what makes 4D a first-class data model instead of a special case of the memory problem.

HLD [§19](../../docs/hld/16-volume-representation.md):

> Bricks and a level axis, from the start. The volume carries a multiscale level axis and 128³ brick decomposition even when a series fits comfortably.

> Layout. One contiguous allocation, x fastest then y then z. Slice n starts at n * dims[0] * dims[1] * bytes_per_voxel.

> Progressive assembly. Clear the 3D texture at creation and upload slices as they land. present drives the loading indicator and tells the oracle which frames are comparable yet.

HLD [§20](../../docs/hld/17-cache-and-allocation.md):

> No allocation in the render loop. Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

> Reuse staging buffers by size class. Texture uploads should draw from a small pool, not allocate.

HLD [§16](../../docs/hld/13-core-types.md):

> Cornerstone represents canvas points, world points and voxel indices all as number[]. Mixing them is a silent, common and expensive bug.

```rust
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
// NOTE: derive(Clone, Copy) would add an S: Clone bound that the marker
// types do not satisfy. Implement by hand.
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
```

HLD §17's 48-byte ring event stride is unchanged. The ray reply grows from 180 to 188 bytes. No ring event kind, pixel data or JS callback is added. HLD §14's decision log D4 still holds: events are polled from a ring per frame.

HLD §17, exact code from lines 25-26 and 78:

```text
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

PS3.6 defines `Temporal Position Identifier (0020,0100)` as IS and `Number of Temporal Positions (0020,0105)` as IS. PS3.3's MR Image Module places them on the classic MR instance. Enhanced multiframe carries `Temporal Position Index (0020,9128)` as UL in the frame-content sequence. Image Position Patient projection is PS3.3 C.7.6.2.1.1.

## What the specification does not cover

- **F-123 lands first.** F-124 extends F-123's chunk-cost preview and invalidation to time. It does not replace that surface.
- **One timepoint per temporal chunk.** A chunk is `(time, brick)` with a 128³ or 64³ spatial brick. A 4D brick is rejected.
- **Rust owns series grouping through `/time-groups`, not `/inspect`.** `/inspect` sees one file and returns its per-frame temporal tags and a bounded geometry descriptor. The enhanced helper takes the frame index. A new local Rust `POST /time-groups` takes a bounded series descriptor list after `groupSeries` in final display order, validates dense 1..N, and returns `timeGroups[time][slice]` as the original display index plus the inverse. It carries no pixels. The worker validates the mapping again at staging. There is no implicit series global. The page does no geometry or grouping math. F-333 consumes the mapping.
- **Only two temporal forms are read.** Classic `(0020,0100)` with `(0020,0105)`, and enhanced frame-indexed `(0020,9128)` with `(0020,0105)`. No other guessing.
- **4D admission is strict.** Positions must be dense `1..N`, the declared count must agree, every `(time, slice)` pair must be unique and complete, and geometry must agree across timepoints. Gaps, partial tags, count disagreements, duplicates and incompatible geometry refuse by name. A series with no temporal tags is a plain stack at time 0.
- **Stage only the selected group.** The worker parses the selected group's staged headers, never all frames. Staged replacement bytes count against the decoded budget. An admission failure keeps the old image.
- **Time-key every cache.** `BrickKey`, `VolumeKey`, the stage table, indirection and per-row identity carry the timepoint. Each viewport pins its own timepoint.
- **Time lookahead is ready data only.** One adjacent ready timepoint after mandatory admission, never a speculative full study. The F-122 spatial lookahead stays. Stale results are cancelled.
- **Stage and committed tables are separate.** Per-row identity clears on invalidation. The stage table becomes committed only after an accepted draw.
- **One shared Time state, with `vp.viewIndex` authoritative.** In the stack route `vp.viewIndex` is the authoritative image index. `mprTime` is derived from it and synchronized only on a successful transition. The 4D stack and volume routes read the same state. F-333 owns the separate Slice and Time rail.
- **Temporal fusion refuses.** `TemporalFusionUnsupported` when either fused volume has `times > 1`.
- **The external study is already generated.** Permanent synthetic tests are generated inside the project at test time. No DICOM is committed.
- **Coordinator decisions.** These are review decisions, not operator attributions.

## Problem and reproducer

Base: `sprint/s55` at design time. The implementer records the exact commit in `.claude/scratch/F-124-progress.md`.

The external study is classic single-frame MR, 8 slices at 3 mm spacing, 12 temporal positions. Every position repeats 12 times. The page lists 96 images and `volumeStagePlan` numbers them 0 to 95. The current route admits one instance per spatial slice and carries no timepoint, so a 96-instance 4D series is not admitted as 12 timepoints of 8 slices. The implementer records the exact observed behavior before the change, whether a named refusal or another path. The inspect reply has no temporal fields, so the page cannot separate 12 timepoints of 8 slices. The ray request has no time, so the worker cannot name a timepoint.

Expected: the 3D view opens at time 0 with slice, camera and window preserved. The Time control changes the marker while the slice stays. A slice change preserves the time. The readout names `time / times`. The worker holds the selected timepoint plus one ready lookahead, and the GPU atlas stays under the F-122 budget.

## Scope, API and compatibility

```rust
// ocelli-cache
pub struct BrickKey { pub volume: VolumeId, pub time: u32, pub level: u32, pub brick: [u32; 3] }

// ocelli-volume
pub struct VolumeKey { pub series: SeriesId, pub time: u32 }
pub struct TemporalVolume { /* shared geometry, times, optional per-timepoint Volume */ }
pub struct TemporalGeometry { pub dims: [u32; 3], pub spacing: [f64; 3],
    pub origin: Pt<World>, pub direction: DMat3, pub voxel: VoxelKind }
impl TemporalVolume {
    pub fn times(&self) -> u32;
    pub fn slices(&self) -> u32;
    pub fn volume_at(&self, time: u32) -> Option<&Volume>;
    pub fn assemble_timepoint(&mut self, time: u32, candidate: PlaneCandidate) -> Result<(), TemporalError>;
    pub fn release_timepoint(&mut self, time: u32) -> Option<Volume>;
    pub fn resident_bytes(&self) -> usize;
}

// ocelli-dicom. Classic reads the instance tag, enhanced takes the frame index.
pub fn classic_temporal_position(metadata: &MetadataSet) -> Result<Option<u32>, TemporalError>;
pub fn enhanced_temporal_position(metadata: &MetadataSet, frame: u32) -> Result<Option<u32>, TemporalError>;
pub fn temporal_count(metadata: &MetadataSet) -> Result<Option<u32>, TemporalError>;
```

`PlaneRecord` gains `temporal_position` and `temporal_count`. `VolumeRaySource` gains `time`. `/inspect` gains per-frame `temporalPosition`, `temporalCount` and a bounded geometry descriptor. A new local Rust `POST /time-groups` takes a bounded series descriptor list after `groupSeries` in final display order and returns `timeGroups[time][slice]` as the original display index plus the inverse. It carries no pixels. Construct carries `time` and returns `times`, `time` and `slices`.

Wire: ray request byte 60 is `time` as u32. Ray reply bytes 180 and 184 are applied `time` and `times`, so `REPLY_BYTES` is 188. The page `DataView`, recovery path and appearance consumers move together. Appearance request and reply keep their sizes and are invalidated on a time change. The 48-byte ring stride is unchanged.

Defaults: no temporal tags means one timepoint at time 0. A construct without `time` uses 0. A ray request without byte 60 reads 0. Existing 3D behavior is unchanged. `BrickKey` and `VolumeKey` are workspace source breaks, not public JS breaks.

Refusals: `TemporalPositionMissing`, `TemporalCountDisagreement`, `TemporalGap`, `TemporalDuplicate`, `TemporalGeometryMismatch`, `TemporalResidencyExceeded`, `TemporalFusionUnsupported`, plus existing `StackPositions` and `DuplicatePosition`. A refusal keeps the last usable image, time, slice, camera and window.

## Consumer and provider map

| Consumer | Provider | Policy | Output |
|---|---|---|---|
| Folder viewer 3D ray | `volume_draw_rays`, `bind_volume_ray` | Camera, Depth and shared `mprTime`, once per frame | Image, applied time and times, budget trace |
| Folder viewer stack | `vp.viewIndex` | Authoritative image index in the stack route | Image at the slice and time, rail counters |
| Folder viewer MPR and slab | `volume_construct`, `show_ortho`, `show_slab` | `mprTime` derived from `vp.viewIndex` and synchronized only on a successful transition | Plane or slab at the current time, or refusal |
| Native `/inspect` | `ocelli-dicom` temporal helpers | One file, per-frame tags and bounded geometry | `temporalPosition`, `temporalCount`, geometry descriptor |
| Native `POST /time-groups` | Rust grouping route | Bounded series descriptors after `groupSeries`, dense 1..N, no pixels | `timeGroups[time][slice]` original index and inverse |
| Volume worker | `crates/ocelli-wasm/src/volume.rs` | Selected group only, staged replacement charged | One assembled timepoint, `times`, `time`, `slices` |
| F-123 cost preview | `Residency::pressure`, `TemporalVolume::times` | Extends preview and invalidation to time | Cost includes the time axis |
| F-333 rail | Inspect mapping, construct and ray replies, `mprTime` | Separate Slice and Time controls | Counters preserve the other axis |

Units: `time` is a zero-based temporal position index in DICOM order, not milliseconds. The page owns `mprTime` and `mprTimeCount`. The worker owns the assembled timepoint. The renderer owns the atlas and indirection.

## State transitions and invariants

| Start | Event | Result | Refusal |
|---|---|---|---|
| No residency, selected group staged | Construct time 0 | Headers validate, time 0 assembles, staged bodies drop | Missing, gap, duplicate, count or geometry refusal keeps the staged set |
| Time 0, slice 4, camera and window set | Time moves to 1 | Group 1 stages and assembles under budget, row rebinds. Slice, camera and window stay | `TemporalResidencyExceeded` keeps time 0's image |
| Time 1, slice 4 | Slice moves to 5 | Same timepoint reslices. `mprTime` stays 1 | Slice out of range keeps the plane |
| Time 1, forward then backward | Reversal before time 2 binds | Time 2 speculation releases, time 0 becomes lookahead | Stale speculation cannot enter the mandatory union |
| Device loss | Recovery | Rebuild current timepoint and indirection | Stale completion cannot charge the new budget |
| Same request after settlement | Same series, time, camera | Hit reuses cells and table, no redundant charge | Duplicate does not double-count pins or time |

Invariants: every key names a timepoint. Spatial coordinates never alias across time. Slice, camera and window survive a time change. Time survives a slice change. `vp.viewIndex` is authoritative in the stack route and `mprTime` changes only on a successful transition. The current timepoint stays pinned through its last queue use. The stage table is not committed until a draw. The decoded tier holds the selected timepoint and one ready lookahead.

## Ownership, commit and recovery

| Resource | Owner | Identity | Commit | Failure |
|---|---|---|---|---|
| Assembled timepoint | Worker and decoded cache | `VolumeKey { series, time }` | Construct reply | Previous timepoint kept, duplicate adopts |
| GPU cells | `Residency::begin`, `RenderGraph` | `BrickKey` with time, format, generation | Accepted bind and draw | Rollback pins, pinned cells survive |
| Per-row indirection | `create_indirection`, `write_indirection` | Row, time, generation | Bind that writes the table | Stale write discarded, previous table kept |
| Staged replacement | Page and worker stage table | Series, time, instance | Construct consumes and drops | Old image kept, stale stage dropped |
| Page time state | Construct and inspect replies | Generation and series key | Accepted reply and next draw | Refused change restores held time, series change resets to 0 |

Validate series, time, geometry, format and generation before reuse. A failed timepoint keeps the last usable image. An identical repeated request does not double-charge atlas, decoded budget or pins.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Stage |
|---|---|---|---|---|
| AC1 | Classic `(0020,0100)` 1..12 and `(0020,0105)` 12 read 12 timepoints. Enhanced `(0020,9128)` reads the same. Partial tags, gaps, count disagreement, duplicate and incompatible geometry refuse | Rust fixture with generated metadata for both forms, citing PS3.6 and PS3.3 C.7.6.2.1.1 | Reading one form, guessing a missing position, accepting a gap | Implementation, fixture |
| AC2 | 96 frames group into 12 timepoints of 8 slices with a validated mapping to original image indexes. Duplicate across time is accepted, within time refuses. Disagreeing geometry refuses | `ocelli-dicom` and `ocelli-volume` fixtures over generated synthetic bytes | Grouping by position alone, 96-slice candidate, JS grouping | Implementation, fixture |
| AC3 | Bricks at the same spatial coordinate and different time are distinct. A time 1 lookup never returns time 0's brick. Release and eviction span time | `ocelli-cache` fixture with two timepoints | Time folded into volume id, time ignored | Implementation, fixture |
| AC4 | Two viewports at different times pin separate timepoints. A time step promotes ready speculative cells. Slice change preserves time, time change preserves slice, camera and window | Multirow residency fixture and real-worker browser case | Shared pin, wrong-time cell, reset slice on time | Implementation, browser |
| AC5 | Per-row indirection maps only the displayed timepoint. A time change rewrites the same table. One atlas and one budget | GPU readback and real-worker browser case on A and B | Shared table across time, second cache | Implementation, equipped GPU |
| AC6 | Only the selected group is staged and parsed. Staged replacement counts against the decoded budget. Previous timepoint evicts on admission. Re-request reassembles | Worker counters, `resident_bytes`, real-worker sequence over 12 times | Parsing all frames from one group, whole-study retention | Implementation, browser |
| AC7 | `POST /time-groups` returns the mapping. The 3D Time control changes the marker and is keyboard accessible. Ordinary stacks have no Time control. 4D stack and volume share one time | Real-worker browser case on approved Chrome and adapter | Instance-number time, Time on a 3D stack, duplicate JS geometry | Integrated browser |
| AC8 | Every refusal keeps the previous image, time, slice, camera and window. A stale time result cannot publish | Negative real-worker cases with valid receipts | Silent mismatch, clearing on refusal, stale publish | Implementation, browser |
| AC9 | A is full, B is full within limits and names an unsupported limit, C keeps the model and CPU MPR at the current time and names the GPU ray unavailable | Tier A, B and C real-worker runs | Tier drawing a different time | Integrated, equipped host |
| AC10 | `/time-groups` returns `timeGroups[time][slice]` original display index and inverse for a bounded descriptor list. It rejects gaps, partial tags, count disagreement, duplicates and incompatible geometry. F-333 later observes the rail from the same mapping | Rust route test with generated descriptors and an inverse round trip. The rail observation is later | Mapping from a different order, JS grouping, an implicit series global | Implementation, fixture. Rail observation F-333 |
| AC11 | Each timepoint's marker differs. A time change changes the marker pixel. A wrong-time reuse is detectable | Pixel probe at marker columns for time 0 and 11, slice preserved | Identical timepoints, screenshot-only claim | External, equipped host |
| AC12 | After 12 timepoints the decoded bytes stay bounded, including staged replacement. Only selected and ready lookahead assemble | Worker counters and real-worker sequence | Dataset-proportional memory, never evict | Integrated, browser |
| AC13 | Recovery rebuilds the current time and 188-byte consumers read it. Appearance is invalidated on a time change | Real-worker recovery and appearance cases | Stale 180-byte reader, appearance carrying old time | Implementation, browser |

## Approach

1. **F-123 first.** Consume its preview and invalidation surface. Extend it to `times`, per-timepoint cost and the time-axis invalidation path. No second cost function.
2. **DICOM temporal helpers.** Add `crates/ocelli-dicom/src/temporal.rs`. Project `(0020,0100)` and `(0020,0105)` and keep `(0020,9128)` in the frame-content resolution. Extend `series_open` with the count and each place's position.
3. **Rust series grouping.** `/inspect` returns one file's per-frame temporal tags and a bounded geometry descriptor. The enhanced helper takes the frame index. A new local Rust `POST /time-groups` takes the bounded series descriptor list after `groupSeries` in final display order, validates dense 1..N and returns `timeGroups[time][slice]` plus the inverse. It carries no pixels. The worker validates again at staging. The page stages from that mapping only. F-333 reads it.
4. **Temporal volume.** Add `TemporalVolume` and `TemporalError` in `crates/ocelli-volume/src/temporal.rs`. Assemble one timepoint through `Volume::assemble_planes`, so duplicate, spacing, shear and modality checks stay in place. Compare geometry across timepoints after assembly.
5. **Keys and residency.** Add `time` to `BrickKey`, `BrickCache`, `Residency`, `release_volume`, `keys_of_volume`, the LRU tie and `VolumeKey`. Stamp selected keys in the worker. Extend F-122's spatial lookahead with one ready adjacent timepoint. Cancel stale results.
6. **Render and worker.** Add `VolumeRaySource.time`. `bind_volume_ray` validates every key. `write_indirection` writes only the displayed time. A time change rewrites the same pre-sized texture. Stage and construct take `time` and parse only the selected group. `Residency` gains `times`, `time` and the decoded budget including staged replacement.
7. **Page and rail.** `inspect_json` adds the per-frame fields and the bounded geometry descriptor. `vp.viewIndex` stays authoritative in the stack route. `mprTime` is derived from it and synchronized only on a successful transition. Add the keyboard Time slider beside Depth with a `time / times` readout. `volumeConstructCell` and `volumeSendRay` carry time. `volumeRayReply` updates the readout. F-333 owns the separate rail.
8. **Evidence.** Extend the real-worker browser suite, update `more.html` and the LLD in the same change.

Rejected: 4D bricks, a second per-timepoint cache, a separate `VolumeId` per timepoint, whole-study assembly, a shader time dimension, JS geometry.

## Dependencies, write ownership and resources

F-122 is done. F-123 lands first and owns preview and invalidation. F-124 extends it to time. F-333 consumes F-124. F-332 is independent.

Serial writers: `ocelli-cache/src/brick.rs`, `ocelli-volume/src/lib.rs` and `temporal.rs`, `ocelli-dicom/src/series_open.rs` and `temporal.rs`, `ocelli-render/src/graph.rs` and `brick_upload.rs`, `ocelli-wasm/src/volume.rs`, `volume/ray.rs` and `volume/lod.rs`, `examples/folder-viewer/src/preview.rs`, `page.html` and `more.html`.

F-123 must not edit these while F-124 does. Its cost surface consumes `TemporalVolume::times` and `Residency::pressure` after the extension. The GPU adapter is exclusive, one workload at a time. The external study is already generated. No study bytes are staged.

## Verification and evidence reuse

Focused checks: `bin/ocelli.sh test ocelli-dicom`, `ocelli-volume`, `ocelli-cache`, `ocelli-render`, `ocelli-wasm`, and `bin/ocelli.sh check ocelli-wasm`.

```bash
OCELLI_F262_EQUIPPED=1 OCELLI_F262_CHROME_VERSION=159.0.8154.108 \
  node examples/folder-viewer/tests/browser/volume-ray-4d.mjs
OCELLI_F262_EQUIPPED=1 OCELLI_F262_CHROME_VERSION=159.0.8154.108 \
  OCELLI_F255_TIER=B node examples/folder-viewer/tests/browser/volume-ray-4d.mjs
```

The browser case drives the real wasm volume worker, not a mock. Tier C names the GPU ray unavailable and keeps CPU MPR at the current time.

Final: `bin/ocelli.sh gate --floor`, then `gate --sprint`. Stage before gating, gate before recording, set `OCELLI_AGENT`. Evidence identities: external study digest, adapter, Chrome version, code and shader hashes, selector, tier. RED is the absent temporal fields in `/inspect` and the absent time in the ray request, observed by the implementer. The current 4D admission failure is recorded only if observed. GREEN is the same study opening at time 0, marker change, and slice and time independence. A change to the study, code, shader, page, metadata or host invalidates evidence. No new latency threshold. The claim is the own-resource and decoded-tier ceiling.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only.
- Pixels across the boundary: no.
- Render-loop allocation: none. Indirection is pre-sized per row. A time change rewrites it. Atlas cells are admitted through `Residency::begin`.
- unsafe: none.
- Tier A: full.
- Tier B: full within verified limits, unsupported limit named.
- Tier C: 4D model and CPU MPR at the current time, GPU ray unavailable by name.

## Tests

| Category | Proves | Where |
|---|---|---|
| unit | Temporal helpers, grouping, keys, residency, page time and slice plans | `ocelli-dicom`, `ocelli-volume`, `ocelli-cache`, `ocelli-wasm` |
| fixture | Classic and enhanced parsing, dense 1..N, gaps, duplicates, geometry, per-timepoint assembly. Generated synthetic bytes, no committed DICOM | `ocelli-dicom/tests`, `ocelli-volume/tests` |
| property | Time change preserves slice, camera and window. Slice change preserves time. 96 images map to 12 by 8 | `ocelli-volume/tests`, page tests |
| golden | None. Cornerstone3D has no 4D volume parity row | Not applicable |
| conformance | None. No new transfer syntax | Not applicable |
| browser | 4D open, Time control, markers, multirow, recovery, appearance, classic and enhanced, A, B and C, real worker | `examples/folder-viewer/tests/browser/volume-ray-4d.mjs` |

The fixture is mandatory for geometry and grouping arithmetic. Each value cites PS3.6 for the tag VR and PS3.3 C.7.6.2.1.1 for the position projection. The browser case uses the external study's independent markers.

## Parity surface covered

None directly. `docs/hld/B-parity-surface.md` names `VOLUME_3D` but has no 4D time-axis row. This story establishes the 3D volume view on a 4D series, the time change, and slice and time independence. A cornerstone3D 4D volume comparison remains unavailable.

## Deviations

None. Tier C's named unavailability is D-07. No tolerance changes.

## LLD impact

`docs/lld/volumes.md`, `series-open.md`, `cache.md`, `render-graph.md`, `events.md`, `public-api.md`, `feature-availability.md`, `dicom-ingest.md`, and `key-object.md` only if the inspect reply is listed there.

## User-facing documentation impact

`examples/folder-viewer/src/more.html`: the `volume-rendering` row and `volume-ray` leaf gain the Time control, the 4D source and the A, B and C rows. `use.html` gains the Time control if its 3D section documents the ray controls, otherwise no change with the reason recorded. `README.md` gains 4D time if its capability list names volume capabilities, otherwise no change with the reason recorded.

## Open questions

None material. The review settled the order, the Rust-owned mapping, strict 4D admission, the staged-group policy, the shared Time state, the 188-byte reply and the fusion refusal. Remaining choices are routine. If F-123's cost API cannot carry a time factor without a second function, raise it to the coordinator before code.
