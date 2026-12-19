# F-123, Chunk-cost indicator surface

**Status**: approved
**Epic ref**: E30.5
**Sprint**: S55
**Estimate**: 3w

## Normative source, transcribed

HLD [§30](../../docs/hld/26-differentiating-capabilities.md):

> **Residency** is the view frustum intersected with the current level of detail, recomputed per frame against a byte budget. GPU memory becomes a configured number rather than a function of series size.

> **Level selection** compares projected voxel size against screen pixel size.

> **Bricks** are 128³, or 64³ for sixteen-bit data, addressed through a 3D indirection texture.

> **Time is another chunk axis.** This is what makes 4D a first-class data model instead of a special case of the memory problem.

HLD [§19](../../docs/hld/16-volume-representation.md):

> **Bricks and a level axis, from the start.** The volume carries a multiscale level axis and 128³ brick decomposition even when a series fits comfortably.

HLD [§20](../../docs/hld/17-cache-and-allocation.md):

> **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

HLD [§14](../../docs/hld/11-decision-log.md), D11:

> Chunked residency is the default path

HLD §17 fixes the boundary at three channels and a 48-byte event stride. This story adds no event, channel or stride change. The cost reply is a private volume-worker message.

HLD [§17](../../docs/hld/14-the-boundary-in-code.md), lines 25-26 and 78:

```text
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

| Source | Text |
|--------|------|
| `BACKLOG.md` | `F-123, E30.5, S55, Chunk-cost indicator surface, Rust, 3w, depends on F-122, pending` |
| `allocation.json` | `Show the cost before the user commits to a resolution` and the showcase-first workflow requirement |
| `CURRENT_SPRINT.md` | `F-123 exposes the chunk cost of a proposed resolution.` and `F-123 shows the estimated chunk cost before the user commits to a resolution and exercises the actual folder viewer control.` |
| `SPRINT_PLAN.md` | `Use View or Inspect for chunk cost details if the indicator is exposed in the folder viewer.` |

Settled handoffs: F-120 owns the level rule, `<=`, lower index on a tie, level 0 fallback. F-121 owns the drawn level and level-zero opacity reference. F-122 owns the 256 MiB ray budget, atlas cells, indirection bytes, reserves, and the `rayFacts` trace of `budgetBytes`, `usedBytes` and `peakBytes`.

## What the specification does not cover

Codex review settled these decisions.

1. **Dedicated proposed zoom control in the View sidebar**, separate from normal manipulation. It has Preview, Apply, Cancel and Escape. Wheel zoom, pan, orbit, resize and Depth remain immediate and unchanged. The proposal is the current camera plus the proposed zoom. A synthetic camera is rejected.
2. **Preview before Apply.** Preview computes and shows the summary. Apply alone sends a ray, binds, uploads or charges. The committed image and level chip stay unchanged until Apply.
3. **The HLD level selector is preserved, with a ready completed pyramid.** Preview requires the committed volume to be complete and its pyramid to be ready. It uses a read-only selector over the ready levels and never calls `level_readout`, because that calls `ensure_pyramid` and mutates. It never generates a pyramid. A pending or unavailable pyramid reports `pyramid-pending` or the named reason, shows no price and disables Apply. An incomplete progressive volume is refused for preview by name.
4. **The summary is an estimate, not a fit promise.** It shows level, visible and total bricks, padded cell bytes for the full selected footprint, grid bricks times 4 indirection bytes, estimated footprint, and current budget and used bytes separately. It excludes speculative prefetch. It does not use `max_cells_less`, because that is total packed capacity and ignores pinned and retiring constraints. It reports no incremental or resident count and no `fits` flag. Admission happens only on Apply, which preserves the previous frame on refusal.
5. **Exact selection inputs.** Preview requires a complete volume and a ready completed pyramid, so ready and selected coincide. It uses the same `visible_keys` helper as the ray, with the proposed camera, selected level, the same `Footprint` including F-296 gradient widening, the same F-122 Depth band, and `VolumeId(residency.id)` required by `select_bricks`. An incomplete progressive volume is refused for preview by name.
6. **Invalidation.** Any changed input invalidates the proposal and disables Apply. This includes proposed zoom, pan, orbit, resize, Depth, pending draw, pending pyramid generation, residency or generation change, series or tier change, and time once F-124 lands. A stale reply cannot restore it.
7. **Tier C.** An attempted 3D entry reports `tier-c-unavailable` by name and shows no price.
8. **No collateral interaction changes.** Normal wheel zoom, pan, orbit, resize and Depth keep their current immediacy, state and tests.

## Problem and reproducer

On the S55 base, trace `volumeSendRay`, `volumeRayReply`, `prepare_ray`, `level_readout` and `stage_ready_bricks` in `crates/ocelli-wasm/src/volume/ray.rs` and `examples/folder-viewer/src/page.html`. The page sends a ray with the camera it intends to draw. The worker selects a level, counts visible bricks, tries admission and draws or refuses. The `lod` readout and `rayFacts` arrive after the attempt. There is no place to propose a zoom and read its chunk cost before committing.

Reproducer: open the generated spatial CT volume, enter 3D volume, note the committed level chip, then propose a larger zoom and press Preview. Expected: the View sidebar shows the proposed level, visible and total bricks, padded cell bytes, indirection bytes, estimated footprint, and current budget and used bytes, with the image and level chip unchanged. Apply commits. Cancel or Escape discards. Current behaviour: the frame is attempted at once and the outcome is read afterwards.

## Scope, API and compatibility

**In scope**: a pure Rust footprint surface in `ocelli-cache`, a worker preview path reusing `select_level`, `select_bricks`, `visible_keys`, Depth and the F-122 budget trace, one fixed-size cost reply, one View sidebar control, focused tests.

**Non-goals**: no manual level override or level rule change. No time axis, because F-124 follows and adds time to `BrickKey`, addressing and residency. No budget, eviction, prefetch or refusal vocabulary change. No normal manipulation change. No tier C ray, pixel path or new cache. No fit, latency or throughput promise.

```rust
// ocelli-cache/src/brick.rs
pub struct ChunkFootprint {
    pub cells: u32,
    pub cell_bytes: u64,
    pub grid_bricks: u32,
    pub indirection_bytes: u64,
    pub estimated_bytes: u64,
}
impl AtlasFormat {
    pub fn chunk_footprint(self, cells: u32, grid_bricks: u32) -> ChunkFootprint;
}

// ocelli-wasm/src/volume/ray.rs
#[wasm_bindgen(js_name = volume_ray_cost)]
pub fn volume_ray_cost(request: &DataView, reply: &DataView) -> bool;
```

`chunk_footprint` is used by the worker and fixtures. There is no test-only public method. `volume_ray_cost` takes one proposed record and writes one fixed reply. It does not call `prepare_ray`, `stage_ready_bricks`, `begin` or `pin`.

**Request, 64 bytes**: viewport u32 at 0, residency handle u32 at 4, proposal sequence u32 at 8, generation u32 at 12, five f64 camera controls at 16, Depth f64 at 56 where NaN means the whole volume.

**Reply, 80 bytes**: refusal code u32 at 0, state u32 at 4, level u32 at 8, visible u32 at 12, total u32 at 16, format u32 at 20, padded cell bytes u64 at 24, indirection bytes u64 at 32, estimated footprint u64 at 40, budget u64 at 48, used u64 at 56, proposal sequence u32 at 64, reason u32 at 68, grid bricks u32 at 72, reserved u32 at 76.

Every offset conversion uses `usize::try_from`. Every byte product uses `checked_mul` and `checked_add` and refuses on overflow. No saturation and no `as` cast is added. The worker JS uses independent preallocated request and reply buffers for the cost message, so an in-flight ray request or reply `DataView` is never mutated. The buffers are allocated once per worker and reused. No new memory view is created per call.

**Defaults and refusal**: budget 256 MiB unchanged. Preview changes no residency, cache, camera or image. Apply uses the existing `ray-pressure` or `ray-capacity` refusal and keeps the previous frame. A pending or unavailable pyramid reports `pyramid-descriptors`, `pyramid-refused`, `pyramid-budget`, `pyramid-pending` or `no-view` by name, shows no price and disables Apply. An incomplete progressive volume is refused for preview by name. Tier C reports `tier-c-unavailable` and no price.

**Compatibility**: `BrickKey` stays the cache identity. The reply is additive. Existing `lod` and `rayFacts` fields are unchanged. The control is additive.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| View sidebar proposed zoom control | Page proposal record and `volume_ray_cost` | Current camera plus proposed zoom. Preview is explicit. Apply sends the exact proposal | Summary before Apply, committed image unchanged |
| Volume worker preview | `visible_keys`, a read-only level selector over ready levels, `AtlasFormat::chunk_footprint`, `RenderGraph::ray_residency_pressure` | Complete volume and ready completed pyramid required. Same level rule, `Footprint`, Depth and `VolumeId` as the ray. Never calls `level_readout` | Fixed reply, no bind, upload, pin or charge |
| Apply | Existing `volumeSendRay` and `stage_ready_bricks` | Exact proposed camera and generation | Accepted frame and `rayFacts`, or refusal with the previous frame |
| Committed level chip and normal paths | Existing `lod` and manipulation paths | Drawn frame, not the proposal. Normal paths unchanged | Unchanged |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| Committed 3D frame with a ready completed pyramid | Proposed zoom changes and Preview is pressed | Proposal held. Summary shown. Frame, camera and level chip unchanged | Pending or unavailable pyramid reports by name, shows no price and disables Apply. An incomplete progressive volume is refused for preview |
| Committed frame without a ready pyramid or an incomplete progressive volume | Preview is pressed | No proposal and no price | Named pending, unavailable or incomplete refusal. Apply disabled |
| Held proposal | Proposed zoom, pan, orbit, resize, Depth, time, pending draw or generation changes | Proposal invalidated. Apply disabled. Stale reply discarded by sequence and generation | Committed frame stays |
| Held proposal | Apply | Exact proposal sent. Existing admission decides. On success frame and chip commit | Failure restores the previous frame and leaves the proposal for retry |
| Held proposal | Cancel or Escape | Proposal discarded | Frame and camera stay |
| Tier C or device loss | 3D entry or recovery | Tier C reports `tier-c-unavailable` and no price. Device loss invalidates the proposal and rebuilds the committed frame | Stale generation cannot apply |

Invariants: preview and Apply use the same camera, level, `Footprint`, Depth band, `VolumeId` and ready selection. The visible count is the key count `visible_keys` returns for the proposal. The estimated footprint is full padded cells plus grid times 4. The committed frame never changes because a proposal was priced.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate behavior |
|---|---|---|---|---|
| Proposed camera and summary | Page | Proposal sequence plus cell generation | Apply sends the exact proposal | Cancel, Escape or invalidation discards it. Stale replies are ignored |
| Atlas cells and indirection | Existing `Residency::begin`, `commit`, `rollback`, `settle` | `BrickKey`, format, generation and row | Accepted draw and blit | Preview acquires nothing. Apply follows the existing transaction |
| Cost reply | Worker | Proposal sequence, generation, viewport | Page reads the fixed record | Refused reply names its reason and never clears the frame |

The preview creates no texture, charges no byte, pins no key and changes no counter. A repeated identical preview is a no-op.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|---|---|---|---|---|
| AC1 | The View sidebar control has Preview, Apply, Cancel and Escape. Preview shows the summary before Apply only when the volume is complete and its pyramid is ready. A pending or unavailable pyramid shows no price and disables Apply. Normal wheel zoom, pan, orbit, resize and Depth remain immediate and unchanged | Browser case drives the actual control with pointer and keyboard, then the normal paths. Worker test checks Preview leaves counters unchanged and pending or unavailable states show no price | Intercepting normal manipulation, applying without Preview, pricing a different camera, pricing a pending pyramid, a hidden or unreachable control | Implementation and integrated observer |
| AC2 | Summary shows level, visible and total bricks, padded cell bytes for the full selected footprint, grid times 4 indirection bytes, estimated footprint, and current budget and used separately. It excludes speculation and reports no fit or incremental claim. An incomplete progressive volume shows no preview and no price | `ocelli-cache` fixture with hand-computed `U16` edge 64 cell bytes `64^3 * 2 = 524288` and `8 * 64 * 64 * 2 = 65536`. Worker test reads the exact 80-byte record | `max_cells_less` as a fit promise, nominal source bytes, speculation included, incremental or resident cells, pricing an incomplete progressive volume, an `as` cast | Implementation |
| AC3 | Apply sends the exact proposal and admission happens only on Apply. A refusal keeps the previous frame. Any changed input invalidates the proposal and disables Apply. Pending or unavailable also disables Apply | Browser case applies, refuses over budget, then changes zoom, pan, orbit, resize, Depth and generation. Worker test checks stale sequence rejection and disabled pending or unavailable Apply | Binding on Preview, stale apply, a different camera, ignored invalidation, Apply on a pending pyramid, refusal clearing the frame | Implementation and integrated observer |
| AC4 | Complete volume only. Ready versus selected, gradient, camera and Depth match the real ray. Preview and Apply share `visible_keys`. An incomplete progressive volume is refused for preview by name | Rust worker fixture with a complete volume, gradient footprint, Depth band and `VolumeId`. A negative case with an incomplete volume. Browser case with a spatial volume | Pricing an incomplete progressive volume, calling `level_readout` or `ensure_pyramid`, ignoring gradient margin, wrong Depth band, wrong `VolumeId`, a second selection path | Implementation |
| AC5 | Tier A and tier B report the same estimate for the same proposal. Tier B names a format or device-limit refusal on Apply. Tier C reports `tier-c-unavailable` on attempted 3D and shows no price | Equipped run on tier A and with `OCELLI_F255_TIER=B`. Tier C fallback case | Tier C pricing, tier B different arithmetic, unnamed refusal, a price for a path that cannot draw | Equipped integrated observer |
| AC6 | The real folder viewer control is exercised with pointer and keyboard. Summary appears before Apply only for a complete volume with a ready pyramid. A pending or unavailable pyramid shows no price and no Apply. Apply commits, Cancel or Escape discards, and the image and level chip are unchanged before Apply. Mutation checks turn named rows red | Browser case `chunkCostProposal` in `volume-ray.mjs`. Mutations: cell bytes to true extent, indirection to zero, Apply to the committed camera, Preview to bind, level to 0 | A panel that changes the image, a control that commits without Apply, pricing a pending pyramid, collateral changes to normal manipulation | Integrated, equipped Linux |

## Approach

1. **Cache footprint.** Add `AtlasFormat::chunk_footprint` to `crates/ocelli-cache/src/brick.rs`. `cells * cell_bytes()` plus `grid_bricks * 4`, with checked arithmetic. It reads no residency state and makes no admission decision.
2. **Worker preview.** Add `volume_ray_cost` beside `volume_draw_rays` in `crates/ocelli-wasm/src/volume/ray.rs`. Resolve the residency. Require a complete volume and a ready completed pyramid. Use a read-only selector over the ready levels, not `level_readout`, because `level_readout` calls `ensure_pyramid` and mutates. Fit the proposed camera and call the same `visible_keys` helper with the same `Footprint`, Depth band and `VolumeId`. Read `RenderGraph::ray_residency_budget` and `ray_residency_pressure().used`. Write the fixed reply. Do not call `prepare_ray`, `stage_ready_bricks` or any admission method.
3. **Worker JS and sidebar.** Add one cost message to `examples/folder-viewer/src/volume-worker.js`, using independent preallocated request and reply buffers so no in-flight ray `DataView` is mutated. In `examples/folder-viewer/src/page.html`, add the proposed zoom field, Preview, Apply and Cancel in `#sidebar-panel-view`, with Escape discarding. Invalidate on every listed input. Apply sends the exact proposal through `volumeSendRay`. Leave normal manipulation untouched.
4. **Rejected alternatives.** Manual level picker, apply on zoom release, incremental or fit report, synthetic camera, preview generating a pyramid, second cache, new public core method, per-pointer cost request.

## Dependencies, write ownership and resources

- Declared dependency F-122, completed. F-120 and F-121 supply the level rule and reference step.
- Files: `crates/ocelli-cache/src/brick.rs`, `crates/ocelli-wasm/src/volume/ray.rs`, `examples/folder-viewer/src/volume-worker.js`, `examples/folder-viewer/src/page.html`, `examples/folder-viewer/tests/browser/volume-ray.mjs`.
- F-124 follows and adds time to `BrickKey`, `BrickGrid`, assembly and residency. F-123 must not hardcode a three-component key. One writer owns the shared cache and viewer paths at a time. F-123 lands first on those paths.
- One GPU adapter and one browser session for the equipped case. Browser suites run serially.
- Fixture: the generated spatial synthetic CT volume in `examples/folder-viewer/src/synthetic.rs`, no patient data. No 4D study is used.
- No sprint totals are edited. `/complete-feature` updates backlog and LLD after review. This draft writes only this plan.

## Verification and evidence reuse

```bash
bin/ocelli.sh test ocelli-cache
bin/ocelli.sh test ocelli-wasm
bin/ocelli.sh clippy
bin/ocelli.sh wasm
npm run test
```

Browser: `node examples/folder-viewer/tests/browser/volume-ray.mjs` with `chunkCostProposal` on equipped Linux Chrome Stable 159.0.8154.112 with the NVIDIA Quadro P400. Run tier A, then tier B with `OCELLI_F255_TIER=B`, then the tier C fallback case.

Evidence records tree, Chrome version, adapter, tier, fixture, selector, proposed controls, proposal sequence, level, counts, padded cell and indirection bytes, budget and used, Apply outcome, refusal name and preserved image. A preview without Apply is not evidence of a commit. A panel read alone is not evidence that Apply sends the exact proposal. A native-only test does not establish the browser control or reply layout.

Final profile: the feature profile over the final staged tree. The sprint profile runs once after every S55 story is completed or carried. Any change to proposal state, cost record, level rule, budget default, control or final metadata invalidates the evidence. No throughput claim. One cost request per frame, not per pointer event. Key buffer pre-sized at row registration.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, beside `volume_draw_rays`.
- Pixels across the boundary: no. Counts and bytes only.
- Render-loop allocation: none. Pre-sized key buffer, one request per frame, fixed 80-byte reply on independent preallocated request and reply buffers.
- unsafe: none.
- Tier A (WebGPU): full. Estimate uses the resolved format and limits. Apply draws through the existing ray.
- Tier B (WebGL2): full for the same host-side estimate. The resolved adapter decides admission. Unsupported format or limit reports unavailable by name and keeps the committed frame.
- Tier C (CPU): n/a for the volume ray. Attempted 3D reports `tier-c-unavailable` and shows no price. Existing CPU stack and MPR paths are unchanged.

## Tests

| Category | What it proves | Where |
|---|---|---|
| `unit` | Reply encoding, invalidation, no mutation on Preview, exact export signature | `crates/ocelli-wasm/src/volume.rs` tests |
| `fixture` | Hand-computed padded cell bytes and indirection bytes. `U16` edge 64 is `64^3 * 2 = 524288`, an `8 x 64 x 64` edge is `8 * 64 * 64 * 2 = 65536`, one indirection texel is 4 bytes. Cites PS3.3 C.7.6.2.1.1 and the atlas cell rule | `crates/ocelli-cache/tests/brick.rs` |
| `property` | Proposed camera to summary to Apply to `rayFacts` round-trip. Level, visible count and applied camera agree. Repeated Preview is a no-op | `crates/ocelli-wasm/src/volume.rs` tests |
| `browser` | Real View sidebar control, Preview before Apply, Apply, Cancel and Escape, tier A and B, tier C unavailability, unchanged normal manipulation | `examples/folder-viewer/tests/browser/volume-ray.mjs` |

`fixture` is mandatory because this is byte arithmetic. It derives from the specification and atlas rule, never from reading the implementation. Mutations: cell bytes to true extent, indirection to zero, Apply to the committed camera, Preview to bind, level to 0. Each must turn its named row red.

## Parity surface covered

Appendix B `Viewport types` row, `VOLUME_3D`, and `Blend modes` row, `Composite`. These are Ocelli product observations for the proposed and committed 3D frame. No external parity is claimed.

## Deviations

D-07 governs tier C. D-14 governs tier B. No new deviation. The cost surface adds no device path.

## LLD impact

- `docs/lld/volumes.md`: proposed zoom control, preview, invalidation, level rule reuse and the F-124 time boundary.
- `docs/lld/cache.md`: `ChunkFootprint`, padded cell bytes, indirection bytes and the estimate-not-fit rule.
- `docs/lld/render-graph.md`: preview reads budget and used, and Apply alone runs admission.
- `docs/lld/feature-availability.md`: tier A, B and C rows and tier C unavailability.
- `docs/lld/public-api.md`: only if the folder viewer workflow is described there. No new core package method.

## User-facing documentation impact

- `examples/folder-viewer/src/use.html`: proposed zoom control, Preview, Apply, Cancel, Escape and summary meaning.
- `examples/folder-viewer/src/more.html`: capability matrix row for the estimate, tiers A, B and C.
- `README.md`: no new claim unless the showcase summary names the workflow.

## Open questions

None material. Codex review settled the dedicated proposed zoom control, Preview before Apply, the estimate-not-fit summary, full selected footprint, exclusion of speculation, no pyramid generation on Preview, the invalidation list and the tier C answer. Control type, summary wording and sidebar spacing are routine and decided locally during implementation. F-124 follows this story and adds time to the chunk identity. F-123 uses the spatial synthetic fixture and makes no 4D claim.
