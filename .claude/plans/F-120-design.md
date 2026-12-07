# F-120, Frustum and LOD chunk selection

**Status**: approved
**Epic ref**: E30.2
**Sprint**: S51
**Estimate**: 8w

## Normative source, transcribed

### `docs/hld/26-differentiating-capabilities.md`, section 30, Out-of-core volume streaming

Quoted as table cells so the author's punctuation stays data:

|  |
|----|
| Cornerstone3D loads whole volumes into one WebGL texture and runs out of memory; the shipped mitigation is overlapping partitions swapped on scroll. Neuroglancer solved this properly at petabyte scale a decade ago and nobody brought the design to DICOM. |
| **Residency** is the view frustum intersected with the current level of detail, recomputed per frame against a byte budget. GPU memory becomes a configured number rather than a function of series size. |
| **Level selection** compares projected voxel size against screen pixel size. |
| **Bricks** are 128³, or 64³ for sixteen-bit data, addressed through a 3D indirection texture. The cache is ocelli-cache with a brick key — no second cache. |
| **Prefetch** runs along the scroll axis, which is where the next request almost always is. |
| **Time is another chunk axis.** This is what makes 4D a first-class data model instead of a special case of the memory problem. |

Section 30.1, which this story must not violate and does not implement:

```text
// alpha' = 1 - (1 - alpha) ^ (ds / ds_ref)
fn correct_opacity(alpha: f32, ds: f32, ds_ref: f32) -> f32 {
    1.0 - (1.0 - alpha).powf(ds / ds_ref)
}
```

|  |
|----|
| *Omit this and the volume visibly brightens or dims as the LOD changes under the user's hand — which reads as a rendering bug and is very hard to diagnose after the fact.* |

### `docs/hld/16-volume-representation.md`, section 19

|  |
|----|
| **Bricks and a level axis, from the start.** The volume carries a multiscale level axis and 128³ brick decomposition even when a series fits comfortably. Phase 1 uploads every brick; §30 makes residency selective. Retrofitting a level axis into a volume model that never had one is the rewrite cornerstone3D cannot afford. |

### `docs/hld/11-decision-log.md`, D11

| # | Decision | Rejected | Why |
|---|----------|----------|-----|
| D11 | Chunked residency is the default path | Brick only above a size threshold | Bounded GPU memory becomes a claim, not a fallback |

### `docs/hld/17-cache-and-allocation.md`, section 20

| Rule |
|------|
| No allocation in the render loop. Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter. |

### Backlog, allocation and sprint

| Source | Text |
|--------|------|
| `BACKLOG.md` row | `F-120, E30.2, S51, Frustum and LOD chunk selection, Rust, 8w, depends on F-119, F-276, pending` |
| `allocation.json` notes | `Showcase-first replan, 2026-11-08: shifted four sprints. Any user-facing capability in this story must ship as a real workflow in the single showcase viewer, with its capability matrix and browser acceptance updated before completion.` |
| `CURRENT_SPRINT.md`, defect class | A frustum test in the wrong coordinate system can discard visible bricks, especially near a plane or for an oblique volume. Choosing a level from voxel indices alone can also select the wrong resolution when voxel spacing or screen scale changes. Verify the geometry and the level transition with independently derived expected brick keys. |
| `CURRENT_SPRINT.md`, done means | The supported volume path selects the expected bricks for the current view and changes its selection as the frustum or projected voxel size changes. Verify visible boundary bricks, fully excluded bricks and level transitions against the acceptance plan on the integrated tree. |
| `SPRINT_PLAN.md`, S52 | F-121 adaptive per-LOD sample count with opacity correction. F-122 residency budget, prefetch and eviction policy. Both depend on F-120. |

### What already exists, read from the tree

`crates/ocelli-cache/src/brick.rs`: `BrickKey { volume: VolumeId, level: u32, brick: [u32; 3] }`, `BrickGrid { dims, edge, grid, level }` with `BrickGrid::new(dims, BrickWidth)` choosing edge 128 for `U8` and 64 for `U16`, `I16` and `F32`, and `origin_of`, `extent_of`, `index_of`.

`crates/ocelli-volume/src/levels.rs`, from F-119 and F-276:

```rust
impl Volume {
    pub fn level(&self, index: u32) -> Result<&Level, VolumeError>;
    pub fn brick_grid_at(&self, index: u32) -> Result<BrickGrid, VolumeError>;
    pub fn generate_pyramid(&mut self, source: PyramidSource<'_>) -> Result<u32, PyramidError>;
    pub fn cut_level_brick(&self, index: u32, brick: [u32; 3]) -> Result<Brick, VolumeError>;
    /// `(c + 0.5) * dims_0 / dims_k - 0.5` on each axis.
    pub fn level_voxel_to_level0(&self, index: u32, voxel: [f64; 3]) -> Result<[f64; 3], VolumeError>;
}
```

`Level { dims, spacing, offset }`, with `spacing_k = spacing_0 * dims_0 / dims_k` per axis written only by `append_level`'s `scaled`. Level `k` dims are `max(1, ceil(dims_0 / 2^k))`, and generation stops after the first one-brick level.

`crates/ocelli-volume/src/ortho.rs`: `Volume::voxel_world(index: [f64; 3]) -> Pt<World>`, `origin + sum_i direction.col(i) * spacing[i] * index[i]`.

`crates/ocelli-render/src/ray_camera.rs`: `VolumeRayCamera`, the only 3D camera in the tree. It is **orthographic**. It carries `centre_world`, `patient_axes` (right, down, forward unit vectors in patient space), `millimetres_per_pixel` (per device pixel), `extent` (device pixels) and a private `diameter_mm`. Rays start at `-radius` along forward from the camera plane and travel one diameter.

`crates/ocelli-render/shaders/raycast.wgsl`, `camera_ray`: the ray walks whole voxel cells over `[-0.5, dims - 0.5]` in level 0 index space and samples a cell's own voxel. `voxel_sample` finds the voxel's brick through `slot_for` over the bound coordinate list and returns zero for a brick not in the list. Shading takes the central difference of the six neighbouring voxels, and `neighbour_stored` reads 0 for a neighbour outside the centre sample's own brick, so no sample reads a second brick. The composite step already applies `alpha = 1 - pow(1 - alpha, length_in_min_spacing)`, which is section 30.1 with `ds_ref` the bound volume's minimum spacing.

`crates/ocelli-wasm/src/volume/ray.rs`: `stage_ready_bricks` binds every level 0 ready brick, one texture per brick, keyed `BrickKey { level: 0 }`. `brick_total` refuses `RayCapacity` (code 71, `ray-capacity`) when the level 0 grid exceeds `volume_ray_brick_slots`, which `brick_slot_count` sets to `min(max_sampled_textures_per_shader_stage - 2, max_bindings_per_bind_group - 1)`. On a device reporting the WebGPU default of 16 sampled textures that is 14 bricks.

No production caller of `generate_pyramid` exists. Every volume the worker holds has one level.

## What the specification does not cover

Section 30 gives one sentence for each half of this story and no formula. Every item below is this plan's decision.

1. **The frustum is the orthographic ray hull.** `VolumeRayCamera` is the only 3D camera, and it is orthographic. Rays exist only at device pixel centres, so the exact convex hull of every ray segment is a box in patient space: centre `centre_world`, axes right, down and forward, half extents `(width - 1) * mmpp / 2`, `(height - 1) * mmpp / 2` and `diameter / 2`. The pixel-edge box `width * mmpp / 2` is rejected because it keeps bricks no ray reaches. There is no perspective camera in the tree, so this story builds no general six-plane frustum (AGENTS.md structural rule, no generality without two instances today).
2. **The visibility test is in patient millimetres, never in voxel index.** A brick's region is mapped through `level_voxel_to_level0` and then `voxel_world`. An index-space bounding box against a world-space view is the sprint's named defect and is rejected by AC3 and AC4.
3. **A brick's region is exactly its cells.** Level `k` brick with origin `o` and extent `e` on an axis occupies level `k` index `[o - 0.5, o + e - 0.5]`. Mapped to level 0 index this is the affine image of the interval under `u = (c + 0.5) * D0 / Dk - 0.5`. No margin is added, because the shader reads no voxel outside the centre sample's brick (`neighbour_stored`). The selector's rustdoc and `docs/lld/volumes.md` state that coupling. A shader change that reads a neighbouring brick must widen the region by one cell in the same change, and AC3's margin row is the test that turns red.
4. **The test is exact for two boxes.** `Volume.direction` is orthonormal for a `Volume` (sheared stacks are `TiltedVolume`), so a brick region is an oriented box in patient space. The test is the separating-axis test over the fifteen candidate axes of two oriented boxes. A brick is excluded only when a separating axis shows a strictly positive gap. Touching counts as visible, so a boundary brick is never discarded. A near-parallel cross-product axis whose length is below `1e-12` is skipped, which can only keep a brick.
5. **Projected voxel size is the longest projected voxel edge.** For level `k` and axis `i`, the edge vector is `a_i = direction.col(i) * spacing_k[i]` in millimetres. Its projection onto the screen plane has length `sqrt((a_i . right)^2 + (a_i . down)^2)`. The projected voxel size is the maximum over the three axes. Screen pixel size is `millimetres_per_pixel`, per device pixel, as the camera already defines it. A voxel edge parallel to forward projects to zero and does not drive the level. See Q2 for the comparator.
6. **The level rule is a pure function of the view and the levels present.** No hysteresis. Stability under jitter at a boundary belongs to F-122's residency policy, which owns the per-frame recompute. A volume with one level always selects level 0.
7. **Selection writes into a caller-owned `Vec<BrickKey>`.** It clears and refills it in brick index order (`BrickGrid::index_of`, x fastest), so a caller that pre-sizes it to the level 0 grid count allocates nothing per call. F-122 calls it per frame. This story calls it on camera change.
8. **The ray stays at level 0 and binds only the visible level 0 bricks.** Drawing a coarser level is F-121, which owns opacity correction against a fixed reference step. The level selected for the view is reported, not drawn. Level 0 culling changes which textures are bound and never a pixel, because a culled brick lies outside every ray (Q1, answered B).
10. **The bound set is the visible ready set, and its capacity is the visible count.** `RayCapacity` is refused when the visible ready level 0 count exceeds `volume_ray_brick_slots`, no longer when the whole grid does. The progressive prefix keeps its rule over the visible list in brick index order: a camera change binds the complete new visible set when the held binding was complete, and otherwise keeps the held prefix count clamped to the new total.
11. **Culled textures are released after commit.** Once a candidate presents and `finish_ray` commits it, `release_unused_volume_ray_bricks` drops every texture of the residency no row binds. GPU brick memory is then bounded by the bound set, which is at most the slot count. Before commit nothing is released, so a refused candidate restores the held binding from textures still present. Returning to a released region re-uploads, and retention under a byte budget with prefetch is F-122.
12. **The worker generates the pyramid once per residency, on the first ray.** The descriptors are one `PyramidSlice` per level 0 slice from the residency's modality transform and padding. A `PyramidError` reports level selection unavailable by name and the ray still draws, because culling needs only level 0.
9. **MPR and stack views are out of scope.** They reslice on the host from `Volume::voxel_world` samples and bind no GPU brick, so there is no residency for a selection to drive.

## Problem and reproducer

Trigger: a complete `U16` volume `[512, 512, 300]` at `0.7 x 0.7 x 1.0` mm with its pyramid generated, and a `VolumeRayCamera` at default fit on a `[800, 600]` target. Expected: a level `k` whose projected voxel size satisfies the Q2 rule, and the brick keys of that level whose regions meet the view box. Current behaviour: nothing in the workspace maps a camera to a level or to a brick set. `BrickKey.level` is always 0 in production, every level 0 brick is bound regardless of view, and the worker refuses `ray-capacity` because the level 0 grid is `8 x 8 x 5 = 320` against 14 slots. After this story a view zoomed in until at most 14 level 0 bricks are visible renders. The fitted view still refuses `ray-capacity` until F-121 draws a coarser level, and the showcase says so with the selected level beside the refusal.

## Scope, API and compatibility

In `ocelli-volume`, new module `select.rs`:

```rust
/// An orthographic view box in patient millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    /// Box centre.
    pub centre: Pt<World>,
    /// Right, down and forward unit vectors.
    pub axes: [[f64; 3]; 3],
    /// Half widths along `axes`, in millimetres.
    pub half_extent_mm: [f64; 3],
    /// Device pixel size on the view plane.
    pub millimetres_per_pixel: f64,
}

/// Why a view could not select bricks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    /// A non-finite field, a non-positive extent or pixel size, or axes that
    /// are not orthonormal within `DIRECTION_COSINE_TOLERANCE`.
    View,
    /// The level is absent or the volume geometry is unusable.
    Volume(VolumeError),
}

impl Volume {
    /// The level for this view under F-120 decision 5 and Q2.
    pub fn select_level(&self, view: &ViewBox) -> Result<u32, SelectError>;

    /// Replace `out` with the keys of `level`'s bricks that meet `view`,
    /// in brick index order.
    pub fn select_bricks(
        &self,
        view: &ViewBox,
        level: u32,
        volume: VolumeId,
        out: &mut Vec<BrickKey>,
    ) -> Result<(), SelectError>;
}
```

A refused call leaves `out` unchanged. In `ocelli-render`:

```rust
impl VolumeRayCamera {
    /// The box every ray of this camera lies in.
    pub fn view_box(&self) -> ocelli_volume::ViewBox;
}
```

Unchanged: `BrickKey`, `BrickGrid`, `Brick`, `BrickCache`, every level function, `generate_pyramid`, `sync_ready_bricks`, the shader, and the level 0 ray binding unless Q1 chooses option B. No new dependency.

Showcase scope, Q1 answered B. The volume worker generates the pyramid once per residency (decision 12), binds the visible ready level 0 bricks (decisions 10 and 11), and adds four `u32` fields to the ray reply: the selected level, that level's visible and total brick counts, and a level-selection state of available or a named unavailable reason. The existing `resident` and `total` fields now count the visible level 0 set. `ray-capacity` also reports the selected level so the page can say what F-121 will draw. The 3D viewport shows a read-only status line: level, visible of total bricks at that level, and bound of visible level 0 bricks. A pyramid refusal, for example an all-padding integer box under F-276, shows level selection unavailable by name and leaves the ray drawing.

Non-goals: rendering a coarser level (F-121), the byte budget, prefetch, eviction and hysteresis (F-122), the indirection texture (unowned, raised by F-036 and F-043), perspective frusta, MPR and stack residency, `TiltedVolume`, and the time axis (F-124).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `Volume::select_level` | `Level.spacing`, `direction`, `ViewBox` | Owns decision 5 and the Q2 comparator | A level index, or `SelectError::View` |
| `Volume::select_bricks` | `brick_grid_at`, `level_voxel_to_level0`, `voxel_world` | Owns decisions 2 to 4 and 7 | Keys in `out`, or refusal with `out` unchanged |
| `VolumeRayCamera::view_box` | The fitted camera fields | Owns the camera to box mapping, decision 1 | A `ViewBox` containing every ray segment |
| Volume worker `prepare_ray`, `stage_ray`, `restore_binding` | `generate_pyramid`, `view_box`, both selectors | First ray and each applied camera, resize or refusal restore | Visible level 0 binding, level and counts in the ray reply |
| `stage_ready_bricks` | `select_bricks` at level 0 intersected with `ready_bricks` | Owns decision 10 | Bound textures, or `RayCapacity` with the held binding restored |
| `finish_ray` | `release_unused_volume_ray_bricks` | Owns decision 11, only after commit | Culled textures dropped |
| `bind_volume_ray`, shader | Unchanged | Bound coordinate list | Byte-identical image for every camera |
| Showcase 3D viewport | Worker reply fields | Read only | Status text, a named unavailable state, or `ray-capacity` with the level |
| F-121, F-122 | This story's selectors | S52 | Not consumers in S51 |

## State transitions and invariants

The two selectors are stateless functions of the volume and the view. The worker holds the pyramid and the bound set:

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Complete residency, ray bound, one level | First applied camera | Pyramid generated once, selection reported | Pyramid refusal: level selection reported unavailable by name, ray unchanged |
| Pyramid present | Orbit, pan, zoom or resize | Selection recomputed, new visible bricks uploaded and bound, culled ones released after commit | Camera, upload or capacity refusal: held camera, binding and selection restored, nothing released |
| Bound set complete | Identical repeated camera | Same selection, no upload, no release, the existing repeat path presents nothing new | Not applicable |
| Device lost | Recovery | Existing recovery rebinds from the held camera, so the visible set is recomputed | Not applicable |
| Pyramid present | Residency replaced or a later `place` | Levels above 0 dropped by F-119 decision 10, regenerated on the next applied camera | Not applicable |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Pyramid levels | `generate_pyramid` in the worker | Residency id | Successful return, atomic under F-119 | Refusal leaves level 0 only and reports unavailable. Not retried for that residency |
| Level 0 brick textures | `upload_brick` in `stage_ready_bricks` | `BrickKey` | `finish_ray` commit | Refused candidate keeps them until the held binding is restored, then releases only unbound ones |
| Ray binding | `bind_volume_ray` | Viewport row | Presented tick | Refusal restores the held camera's selection |

Pyramid bytes count toward the existing `Budgeted for Volume` size. An identical repeated camera recomputes the same selection, uploads nothing and releases nothing.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Axis-aligned 1 mm isotropic `[256, 256, 256]` U16, levels 1, 2, 4 and 8 mm. `mmpp` of 0.5, 1.0, 1.999, 2.0, 3.0 and 9.0 select the hand-computed levels under Q2 | `select::tests` fixture table | Comparing index dims instead of millimetres. `<` where the rule says `<=` at exactly 2.0 | Implementation |
| AC2 | Anisotropic `[512, 512, 100]` at `0.5 x 0.5 x 3.0` mm. Looking down z the 3 mm edge projects to zero and the level follows the in-plane spacing. Orbiting 90 degrees to look along x selects a finer level for the same `mmpp` | Fixture with hand-computed projected sizes | Max spacing regardless of view. Ignoring direction cosines | Implementation |
| AC3 | Axis-aligned grid, view box covering a hand-chosen rectangle. Expected keys hand-listed, including a brick whose cell boundary exactly touches the box (included), and a brick 0.25 voxel beyond it (excluded), which a one-voxel margin would wrongly keep | Fixture with listed keys | A margin that spends slots. Strict `<` on touch. Off by half a voxel at a level above 0 | Implementation |
| AC4 | Oblique volume, direction rotated 30 degrees about z with negative x cosine, spacing `0.8 x 0.8 x 2.5`. Selection contains every brick an independent dense point sample of the view box hits, and excludes hand-placed bricks a world-space hand calculation shows are separated | Property test plus listed exclusions | Index-space AABB test. Ignoring a negative cosine | Implementation |
| AC5 | Level 2 of a volume with odd dims, selection uses `level_voxel_to_level0` geometry. A key set computed with `origin + c * spacing_k` differs and is rejected | Fixture | Level geometry without the half-voxel convention of F-119 decision 12 | Implementation |
| AC6 | Panning the view one brick width changes the key set by exactly the hand-listed entering and leaving bricks. Zooming across a Q2 boundary changes the level | Fixture sequence | A cached selection that ignores the new view | Implementation |
| AC7 | Non-finite field, zero half extent, zero `mmpp`, non-orthonormal axes and an absent level each refuse by name with `out` unchanged. A one-level volume selects level 0 | Unit | Panic, or a partial `out` | Implementation |
| AC8 | `view_box` of a fitted camera is the hull of its rays: the start and end points of the four corner pixel rays lie on the box faces within `1e-9` mm and the centre ray passes through `centre`, over several orbits, pans, zooms and odd and even extents | `ocelli-render` test | Pixel-edge half extent. Depth half extent of zero. A pan applied twice | Implementation |
| AC9 | Repeated calls with a pre-sized `out` do not reallocate it | Capacity and pointer check across calls | Building a fresh `Vec` per call | Implementation |
| AC10 | A volume whose full grid fits the slots, drawn with every brick bound and with only the selected bricks bound, gives byte-identical frames for a fitted view, a zoomed view that culls bricks, an oblique orbit, and a pan that puts a brick boundary on the hull edge | `ocelli-render` GPU test in the `gpu` gate | A culled brick some ray still reads. Pixel-edge versus lattice error. Rendering a coarse level | Implementation, equipped adapter |
| AC11 | A `[512, 512, 300]` U16 synthetic volume refuses `ray-capacity` at fit and draws when zoomed in until the visible set fits. Panning uploads entering bricks, and after commit the culled textures are released, so the texture count equals the bound count | Worker test plus browser case in `volume-ray.mjs` | Capacity still checked against the whole grid. Releasing before commit. Never releasing | Integrated, equipped Mac |
| AC12 | A camera refused after staging restores the held binding and camera, releases nothing the held binding uses, and the next valid camera draws | Worker test | Releasing the held set before the candidate commits | Implementation |
| AC13 | The showcase status line shows level, visible of total bricks at that level and bound level 0 bricks, and it changes under zoom across a Q2 boundary. `ray-capacity` shows the selected level | Browser case, page unit test | Showing level 0 when no pyramid exists as if selected | Integrated, equipped Mac |
| AC14 | A pyramid refusal shows level selection unavailable by name, and the ray still draws with culling | Worker unit plus browser case | A silent level 0 report presented as a selection | Integrated |
| AC15 | Tier C shows the 3D viewport's existing tier C refusal and no level readout | Page unit test | A readout claiming a selection no tier C draw uses | Integrated |

## Approach

1. `crates/ocelli-volume/src/select.rs`: `ViewBox`, `SelectError`, the projected voxel size, `select_level`, the brick region builder (decision 3, through `level_voxel_to_level0` and `voxel_world`), and the fifteen-axis separating test. All `f64`, no `as` cast, `u32` to `f64` through `f64::from`.
2. `crates/ocelli-render/src/ray_camera.rs`: `view_box`.
3. `crates/ocelli-wasm/src/volume/ray.rs` and `volume.rs`: the residency gains its pyramid state, generated on the first ray. `stage_ray` computes the level 0 selection from the candidate camera into a pre-sized `Vec` held by the cell, intersects it with `ready_bricks`, checks capacity against that count, and stages it. `restore_binding` recomputes from the held camera. `finish_ray` releases unbound textures after commit. The reply grows by the four fields of the scope section.
4. `examples/folder-viewer`: `volume-worker.js` parses the fields, the page shows the status line and the level beside `ray-capacity`, and the capability matrix gains the row.

Rejected: a six-plane frustum type (one camera kind today), plane-versus-corner culling (keeps bricks that only a separating edge axis excludes, and gives AC3 no sharp boundary), selection in `ocelli-render` (the selector needs only volume geometry and the view, and F-122 runs it without a device), keeping culled textures until F-122 (GPU memory would grow with every pan, which is the opposite of D11's claim), and drawing the selected level now (section 30.1 is F-121's).

## Dependencies, write ownership and resources

F-119 and F-276 are done. One story, serial, canonical worktree. Writes `ocelli-volume` (new `select.rs`, `lib.rs` exports, `tests/select.rs`), `ocelli-render/src/ray_camera.rs` and its GPU test, `ocelli-wasm/src/volume/ray.rs` and `volume.rs`, `examples/folder-viewer/src/volume-worker.js`, the page module, unit tests and `tests/browser/volume-ray.mjs`. The GPU and browser cases run alone. The S50 hosted CI fix (Q3) is a separate non-story commit touching only the build order and its workflow file.

## Verification and evidence reuse

Focused: `bin/ocelli.sh test ocelli-volume`, `bin/ocelli.sh test ocelli-render`, the `gpu` gate selection for AC10, `bin/ocelli.sh clippy`, `bin/ocelli.sh wasm` with its size budget, the folder-viewer vitest and `volume-ray.mjs`. Final: the sprint profile under equipped viewer verification. The mutation checks for 27.3: `<=` to `<` in the level rule (AC1), a one-cell margin (AC3), an index-space box instead of `voxel_world` (AC4), the pixel-edge half extent (AC3, AC8), capacity against the whole grid (AC11), and release before commit (AC12). Each must turn its named AC red.

## Boundary and tier

- wasm-bindgen: only the existing ray reply in `ocelli-wasm` grows.
- Pixels across the boundary: no
- Render-loop allocation: none in the frame. The cell's selection `Vec` is pre-sized to the level 0 grid count when the ray row opens, and selection runs on camera change, not per tick.
- unsafe: none
- Tier A (WebGPU): full. Culling binds fewer textures and the image is byte-identical (AC10).
- Tier B (WebGL2): full, for the same reason. The slot count comes from the same `brick_slot_count`.
- Tier C (CPU): the selectors run, since they need no device. The showcase keeps the 3D viewport's existing tier C refusal and shows no level readout, because no tier C draw consumes a selection (AC15).

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Level choice from hand-computed projected sizes, AC1, AC2. Brick keys from hand-computed world boxes, AC3, AC5, AC6 | `crates/ocelli-volume/tests/select.rs` |
| property | No visible brick discarded for oblique views against a dense independent point sample, AC4. View box contains every ray, AC8 | `crates/ocelli-volume/tests/select.rs`, `crates/ocelli-render/tests/raycast.rs` |
| unit | Refusals and allocation, AC7, AC9 | `select.rs` |
| golden | Culled and full binding give byte-identical frames, AC10 | `crates/ocelli-render/tests/raycast.rs`, `gpu` gate |
| browser | Large volume draws when zoomed, release after commit, readout, AC11, AC13, AC14 | `examples/folder-viewer/tests/browser/volume-ray.mjs` |
| unit | Worker restore and tier C, AC12, AC15 | `ocelli-wasm` tests, page unit tests |

No DICOM section specifies a frustum or a level rule. The fixtures cite PS3.3 C.7.6.2.1.1 for the patient basis that `direction` and spacing come from, and F-119 decision 12 for the level geometry.

## Parity surface covered

None. Appendix B lists no streaming or LOD row, and section 30 is a Part III capability cornerstone3D 5.8.2 does not have.

## Deviations

None.

## LLD impact

`docs/lld/volumes.md` gains a selection section with the brick-local gradient coupling of decision 3. `docs/lld/render-graph.md` replaces its sentence that frustum selection and LOD are not built and records release after commit. `docs/lld/cache.md` changes its matching sentence.

## User-facing documentation impact

README feature list, `use.html` 3D viewport section and `more.html` capability matrix: large volumes draw in 3D once zoomed until the visible bricks fit, the fitted view of a large volume still refuses `ray-capacity` until F-121, and the level readout with its unavailable states.

## Open questions

None open. The operator answered the consolidated round on 2026-12-07.

- **Q1, showcase scope: B, readout plus level 0 culling.** The plan adds release after commit (decision 11), so GPU memory is bounded by the bound set rather than growing with each pan, after the operator asked on 2026-12-07 for best in class with no compromise.
- **Q2, level comparator: the coarsest level whose projected voxel size is at most one device pixel.** Diagnostic detail never drops below display resolution.
- **Q3, the S50 hosted CPU viewer job: fixed in this sprint** as a separate non-story commit, reproduced from a fresh clone.

## Notes for later stories

- **F-121.** The composite step already corrects opacity by `length_in_min_spacing` against the bound volume's own minimum spacing. Drawing level `k` must pin `ds_ref` to level 0's minimum spacing, or the correction cancels itself and section 30.1's brightness change returns.
- **Brick seam gradient, found while designing this story.** `neighbour_stored` returns 0 for a neighbour in another brick, so with diffuse shading enabled every brick seam gets a false gradient. That is a quietly wrong pixel in today's 3D view and is not this story's scope. It is raised to the operator as a new backlog story. Fixing it makes the shader read neighbouring bricks, and decision 3 then requires the one-cell margin in the same change.
