# F-122, Residency budget, prefetch and eviction policy

**Status**: approved
**Epic ref**: E30.4
**Sprint**: S54
**Estimate**: 8w

## Normative source, transcribed

HLD [§30](../../docs/hld/26-differentiating-capabilities.md):

> **Residency** is the view frustum intersected with the current level of detail, recomputed per frame against a byte budget. GPU memory becomes a configured number rather than a function of series size.

> **Bricks** are 128³, or 64³ for sixteen-bit data, addressed through a 3D indirection texture.

The cache clause in that same bullet requires ocelli-cache with a brick key and specifies “no second cache.”

> **Prefetch** runs along the scroll axis, which is where the next request almost always is.

HLD [§20](../../docs/hld/17-cache-and-allocation.md):

> **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

> **Reuse staging buffers by size class.** Texture uploads should draw from a small pool, not allocate.

The F-120 handoff supplies the frustum and projected-voxel selector. F-121 supplies the rendered level and fixed level-zero opacity reference. The same geometry and threshold drive residency and rendering.

## What the specification does not cover

Budget ownership, byte charges, explicit refusal when atomic staging needs more headroom, prefetch lookahead, tie order, progressive readiness and retirement rules are implementation policy. Use a default of 256 MiB per render graph/device for GPU ray residency, borrowing the established assembled-volume sizing while accounting for it independently. Count texture payload or atlas capacity by allocated format, extent and physical slots, plus allocated indirection storage. Report this own-resource accounting with its limits. Browser/driver overhead and CPU volume assembly are different resources.

Use combined committed and staged visible pins with deterministic eviction of eligible least-recently-used entries. Queue one adjacent brick-width lookahead along the current signed depth-scroll direction in selected-level coordinates, restricted to ready bricks and current generation. Direction reversal replaces old speculative work. When no directional displacement has been established, skip speculation. If the mandatory union cannot fit safely, refuse the trial with resource pressure and retain the last complete usable image.

## Problem and reproducer

On base `2f9a4f17`, trace `stage_ready_bricks` in `ocelli-wasm/src/volume/ray.rs` and `settle_volume_ray_bricks` in `ocelli-render/src/graph.rs`. The current texture-count bound derives from compiled sampler slots and the union of rows. It has no byte admission, no directional lookahead, and the bound can grow as more rows bind distinct keys. In the folder viewer, move a multi-brick ray across adjacent regions, return to a recently seen region, and repeat in two rows with overlapping volumes. Observe only mandatory uploads and slot-driven retention on the old path. The focused verification varies configured byte capacity and proves actual admission, prefetch hit and eviction choices, pinned-row survival and refusal/retry.

## Scope, API and compatibility

Cover 3D ray residency across viewports sharing the graph. Keep `BrickKey { volume, level, brick }` as the cache identity. Reuse the existing shared ownership/accounting machinery in `ocelli-cache`, with GPU resources held by the graph. Establish an internal configuration in bytes at construction and report budget, allocated bytes, misses, hits, admissions and evictions through existing graph statistics and approved focused evidence. Default the normal product path to 268,435,456 bytes. The test route can instantiate a smaller config. No general user setting, new public JS method, on-disk cache or wire event encoding is needed. F-123 owns the user-visible cost indicator. Preserve existing stack, MPR, slab and temporal behavior and their current resource owners. Replace the direct 3D ray slot cap with byte-admitted atlas capacity and validated device limits.

Add a dedicated keyboard-accessible **Depth** slider in the folder viewer's
3D ray controls. The initial and reset view renders the full volume.
Changing Depth selects and translates a finite band along the current
camera's forward axis in patient millimetres. Use one third of the projected
volume depth as the band width. Map slider endpoints to the first and last
band positions that fit inside that projected interval. The ordinary wheel
continues to zoom. Reuse the existing camera transaction and persist accepted
depth per ray viewport. Use the same clipped interval for brick selection
and ray sampling. No new public library method is needed.

Register a distinct resource-pressure refusal through the established ray failure surface. A selected level must render a complete visible set or preserve the previous visible result on refusal. Do not change the projected-voxel threshold to fit the budget. Preserve existing separate progressive rules for source bricks whose data have yet to arrive.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Folder viewer 3D frame and directional camera input | Existing ray transaction and F-120 selection via `ocelli-wasm/src/volume/ray.rs` | Current camera and signed Depth slider displacement, sampled once per frame | Accepted image plus resource facts, or existing refusal class with specific reason |
| Native renderer and product volume worker | `RenderGraph` and `ocelli-cache` brick-key bookkeeping | Graph owns allocation and all consumer pins. Device generation scopes handles | Budgeted allocation and identical visible sampling |
| Progressive stage/reset, view close and worker/device recovery | Existing release and rollback routes | Brick generation, frame nonce and device generation guard admission and publication | Predictable release, no stale writes, no missing backing for retained output |
| F-123 and F-124 | Later stories consume resource and key semantics | F-123 owns visible display and F-124 owns identity extension for time | No UI-cost or time-axis implementation in F-122 |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| Frame begins with zero or several active rows | Select same, overlapping or disjoint keys | Calculate mandatory union once. Reuse a key on matching format, extent and generation. Pin each consumer until its trial settles | If admission fails, preserve committed bindings, rows and image. Roll back only staged pins |
| Mandatory frame admitted | User moves the Depth control along the camera axis | Use available headroom for one adjacent brick-width lookahead, oldest eligible prefetch first in eviction | Speculative refusal consumes no committed capacity or generation |
| Worker accepts reversed motion, new volume, new level, reset or closes row | Previous lookahead becomes stale | Drop stale queued requests. Release its unused pins and reclaim storage after queue safety | A stale result cannot enter or publish to the new frame |
| Identical request after settlement or device recovery | Valid layout and geometry hit | No redundant upload or byte charge. Replay committed row state through new allocation after device loss | Stale device completions cannot affect new budget or clear current dirt |

After each admission, payload plus metadata physically allocated for committed, staging and retiring storage stays at or below budget. Every referenced resource stays pinned through the last queue use. Logical cache removal must not create false free capacity before old GPU storage can be reused. Evict only entries without current or in-flight references. Speculation may use spare capacity and displace other unused speculation. Mandatory demand can displace any eligible speculative or old unpinned entry. When use order ties, use `BrickKey` ordering for a stable choice.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| Capacity, GPU storage and address mapping | Render graph reserves first through cache admission | Key, sample type, extent, current content stamp and device generation | Mapping becomes valid to a committed row after a successful draw | Release trial reservation once. Existing view remains pinned through last queue use and every rollback. Same valid key reuses storage |
| Per-frame row bindings, including the visible and F-296 gradient-neighbour sets | Ray worker and render graph | Volume, viewport, frame, level, camera and binding generation | Existing rendering transaction accepts and blits complete row | Restore held row on refusal. Clear staging/prefetch state only for affected trial. Combined rows cannot invalidate each other |
| Prefetch queue and pooled upload scratch | Worker records selection and graph admits | Direction, frame generation, volume, level and destination device | Speculation creates only a reusable admitted resource. It does not publish a frame | Cancel pending stale work. Submitted transfers retire normally. Duplicates share charge and flight |

Before reuse, validate layout, level dimensions, texture format and sampling mode. Use the existing device/queue ownership. Retain enough state to demonstrate valid draw, late invalid attempt, valid retry, before and after settle. Release on volume teardown, device drop, empty last view and compatible buffer retirement without double debit.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|---|---|---|---|---|
| AC1 | Zero, exact allowance and first-byte-over admission; unequal tile payloads, allocated tiers and indirection bytes are charged correctly | `ocelli-cache` admission fixtures and `ocelli-render` receipt with true `64×64×64×2=524288` bytes for a 16-bit brick and an `8×64×64×2=65536` edge in direct storage. Atlas tests charge actual allocated backing and edge padding | Capping counts, charging nominal source bytes for allocated padded storage, forgetting lookup capacity | Implementation and GPU observer |
| AC2 | Two rows share a key then diverge. A failed late trial cannot evict either accepted row. A later sufficient trial works | Existing ray peer/rollback checks extended with budget refusal, live byte trace, stable draw and released capacity. Test before and after settle | Counting overlap twice, freeing queue-live backing, committing one row and invalidating the other | Implementation and integrated GPU observer |
| AC3 | The Depth control moves the visible band. A forward or backward step produces bounded lookahead along camera depth, the next adjacent request hits, and reversal cancels stale work | Focused key-sequence case and product browser slider and keyboard drive with hit, upload and generation observations. Verify unchanged plain-wheel zoom and full-volume reset | Pan-triggered speculation, wrong sign after an orbit, mismatched draw and request intervals, upload on every use, eviction of live bricks | Implementation and integrated GPU observer |
| AC4 | Repeated views during long pan and zoom compare smaller and larger eligible series at the same viewport/config and never exceed budget | Release folder viewer volume-ray suite reads allocated/peak counts across motion, overlaps, close and reentry. Native GPU readback checks retained rows | A cap claimed from logical keys, process RSS or steady state only, unconstrained lookup, resource leak after close | Equipped integrated observer |
| AC5 | Cross-brick, edge and empty-cell samples preserve composite color, clip and seam behavior on A/B. Tier C has named unavailability | Existing ray shader readings extended for format and address coverage, product tiers with same fixture and resolved tier recorded | Missing bricks sampled as zero-valued real voxels, slot or level mixups, changed signed trilinear or gradient results | Implementation and equipped integrated observer |
| AC6 | A visible set larger than former direct slots can render when byte and texture limits admit it | GPU draw beyond actual adapter's previous slot cap, reference sampling and indirection entry removal check | Merely changing the cap or delivering a table that the shader never reads | Equipped integrated observer |

## Approach

Reuse F-120's ordered selectors and F-121's chosen level. Evaluate visible keys and required gradient neighbours at frame start. Intersect the view hull with the Depth band. Translate that clipped hull one selected-level brick interval in the signed camera-forward direction and request the adjacent keys. Use the selected level's voxel geometry to compute the interval and transform the displacement. Pan, zoom and orbit recompute the hull without triggering depth lookahead. Invalidate the old direction on orbit, reset, level or source change. Filter by readiness and budget and prepare speculative work after mandatory admission. Use pre-sized key, reference and staging scratch from configured bounded capacity. Replace per-brick temporary cuts in the hot ray path with successful reads into the existing upload size classes. Track their actual allocations under their respective owners.

Keep `ocelli-cache` as the policy owner using the current `Lru` and `Budgeted` machinery and brick identity. Extend the existing storage path so render-owned handles and admission state agree on one charge and victim list. Retain existing host-brick transition semantics so a refused GPU upload returns its bytes safely. Avoid maintaining two authoritative maps or inserting duplicate cache entries for live GPU uploads.

Add one bounded 3D indirection mapping for each active volume level/row view and a reusable bank of render-owned 3D brick storage packed into atlas cells. Map each visible logical coordinate to a validated atlas coordinate and format bank. An invalid entry means absent, using existing visibility/readiness behavior. Keep supported sample classes (`R8Uint`, `R16Uint`, `R16Sint`, `R32Float`) and integer-load semantics, with cross-brick neighbour requests resolved by the same indirection. Grow or recycle atlas banks under the aggregate bound. Charge their full allocated extents including padding/capacity and metadata, release only after queue safety, and validate required 3D formats, dimensions and binding limits before allocation. If the device cannot admit a complete source, return its named unavailable or pressure result through the existing transaction.

## Dependencies, write ownership and resources

F-120 is the declared dependency. Implement the shared-path changes serially after F-121 completes its write to ray dispatch, the Rust/WGSL uniform contract and the ray bind groups and pipelines. Coordinate read/write ownership of `ocelli-cache/src/brick.rs`, `ocelli-render/src/{graph,brick_upload}.rs`, `ocelli-render/shaders/raycast.wgsl`, `ocelli-wasm/src/volume/ray.rs`, and common browser volume-ray checks. Observe the actual equipped device tiers and enforce one active GPU workload. Future F-123 and F-124 consume the result when the policy is accepted.

## Verification and evidence reuse

Capture semantic RED on the base through observed mandatory-only behavior and absent byte-based refusal. Target `bin/ocelli.sh test ocelli-cache`, `bin/ocelli.sh test ocelli-render` and `bin/ocelli.sh test ocelli-wasm` with named admission, pinning, sampler and recovery cases. Run the release viewer with `node examples/folder-viewer/tests/browser/volume-ray.mjs` on equipped tier A and with `OCELLI_F255_TIER=B` on equipped tier B. Observe tier C refusal through the suite’s fallback case. Run the workflow's staged feature and sprint gates with configured production release modules, applicable corpus and browser manifest. Compare allocations, byte ceiling and upload counts by frame. Record adapter limits, effective budgets and format, code/fixture hashes and complete test selector. Discard data from missing outputs, dropped trials or changed tier. Recheck touched paths if configuration, code, shader, dataset selection or final metadata changes. Consult the benchmark registry before timing or optimizing. This story's threshold is the own-resource ceiling and reusable lookahead evidence. It adds no latency or process-RSS threshold.

## Boundary and tier

- wasm-bindgen stays in `ocelli-wasm`. Carry the optional depth position on the private folder-viewer ray request and validate it in the existing WASM call path.
- No new pixel data crosses the language boundary.
- Allocate bounded scratch when configuring device/atlas/relevant row capacity. Reuse staging buffers by size class. No allocation in the draw loop.
- No new unsafe.
- Tier A (WebGPU) runs supported budgeted residency, with named pressure and device-limit refusal.
- Tier B (WebGL2) observes the same byte and visibility semantics within verified limits. An unsupported 3D format/limit reports unavailable explicitly.
- Tier C (CPU) continues established GPU ray unavailability, with CPU stack and MPR paths held separately.

## Tests

| Category | What it proves | Where |
|---|---|---|
| Unit | Edge-format byte arithmetic, exact cap, recency, pin union, stale generation and queue retirement | `ocelli-cache` policy and render-owned backing fixtures |
| Fixture | PS3.3 C.7.6.2.1.1 geometry and hand-computed boundary transforms. Patterned sample spans confirm transfer and gradient inputs across records | Native product WGSL fixture with registered volume and existing gradient seam cases |
| Integration | Release browser directional depth scrolling, upload reuse, double-view pressure, recovery and real A/B/C resolution | Folder viewer's existing volume-ray cases and gated receipt selector |

Use the approved manifest-verified anonymised corpus for study-driven evidence. Protocol and analytical fixtures contain hand-computed non-patient values only. Record no DICOM bytes in receipts.

## Parity surface covered

Appendix B `Viewport types` row, `VOLUME_3D`, and `Blend modes` row, `Composite`. Evidence covers the Ocelli product's output and residency behavior. No external parity is claimed.

## Deviations

D-07 and D-14 govern relevant tier behavior. No new deviation proposed.

## LLD impact

Update render graph and cache LLD for GPU capacity sizing, storage and byte charges, frame and device lifetimes, directional lookahead and atlas addressing. Update tier resolution for any named supported/unsupported result.

## User-facing documentation impact

Document the Depth control, full-volume reset, bounded residency and the applicable refusal in the folder viewer usage and capability matrix. F-123 owns the cost display.

## Open questions

None. The operator chose a dedicated 3D depth-scroll control and prefetch
along its axis. The 3D wheel retains its zoom behavior.
