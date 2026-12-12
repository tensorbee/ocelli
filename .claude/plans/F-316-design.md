# F-316, The volume ray compiles at most the brick slots the residency budget can fill

**Status**: approved
**Epic ref**: E38.84
**Sprint**: S52
**Estimate**: 1w

## Normative source, transcribed

### The lead's direction

Relayed 2026-12-10, on the operator's standing instruction to take the
recommended path:

> It caps the brick slot count RenderGraph::new derives from adapter limits,
> so graph creation on a native high-limit adapter is bounded. [...] Derive
> the cap from the residency design (the budgeted cache's tiers and the brick
> size), not from a number picked to make the test fast. If the design names
> no bound, derive one from the budget and say how. The cap must not change
> what renders.

### HLD section 8, `docs/hld/06-memory-and-cache.md`

> One budget, three tiers, explicit eviction. Encoded bytes are transient and
> dropped as soon as a frame decodes. Decoded frames sit in an LRU sized by
> the caller. GPU textures are their own tier with their own pressure signal,
> because evicting a texture and evicting a frame have very different costs.

### HLD section 19, `docs/hld/16-volume-representation.md`

> Bricks and a level axis, from the start. The volume carries a multiscale
> level axis and 128³ brick decomposition even when a series fits
> comfortably. Phase 1 uploads every brick [...] §30 makes residency
> selective.

### HLD section 20, `docs/hld/17-cache-and-allocation.md`

`Budgeted` and `Lru<K, V>` with a byte `budget`, and "No allocation in the
render loop. Pre-size everything at viewport creation."

### What the repository holds

- `VOLUME_RESIDENCY_BYTES` in `crates/ocelli-wasm/src/volume.rs`: "The
  worker's residency budget, in bytes of assembled volume", 256 MiB, pinned by
  `the_residency_budget_is_pinned_and_holds_the_largest_corpus_series`.
- `BrickGrid::new` in `crates/ocelli-cache/src/brick.rs` owns the edges: 128
  at one byte per voxel, 64 at two, 64 at four.
- `docs/lld/render-graph.md`: "Every brick in the caller set is bound, or
  none of this call is. [...] The ray does not draw a subset." and "There is
  no byte-budget eviction."
- `plan_binding` in `crates/ocelli-wasm/src/volume/lod.rs` refuses
  `RayCapacity` when more bricks are visible than the graph compiled slots.

## What the specification does not cover

- **The HLD names no slot bound.** Section 8 and section 20 bound bytes, not
  bindings, and the GPU tier's `BrickCache` has no production budget (the
  graph does not insert into it). So the bound is derived from the one budget
  that does bound a ray's bricks, the volume worker's residency budget, as
  the most whole bricks it can hold:

  | Width | Edge | Whole brick | Bricks in 256 MiB |
  |-------|------|-------------|-------------------|
  | 8-bit | 128 | `128^3 * 1 = 2,097,152` | 128 |
  | 16-bit | 64 | `64^3 * 2 = 524,288` | 512 |
  | 32-bit float | 64 | `64^3 * 4 = 1,048,576` | 256 |

  The maximum is 512. `RAY_BRICK_SLOT_CAP = 512` in `ocelli-render`, and a
  test in `ocelli-wasm`, where the budget lives, computes the table from
  `VOLUME_RESIDENCY_BYTES` and `BrickGrid::new` and asserts it equals the cap.
- **The lead's "residency evicts and refetches beyond it" does not hold
  today**, and this plan does not rely on it. The ray binds every visible
  brick or refuses, and nothing evicts a bound brick to draw the rest later.
  What makes the cap safe is that no adapter that draws a ray today compiles
  more than 94 slots (below).
- **Clipped edge bricks.** A volume whose axes are not multiples of the edge
  has partial bricks, so its brick count can pass its whole-brick count.
  `512 x 512 x 512` at sixteen bits is exactly 512 bricks. `513 x 513 x 449`
  fits the budget and is `9 x 9 x 8 = 648` bricks. Such a view, wholly
  visible, is refused with `RayCapacity` above 512 compiled slots, as it is
  today on every adapter that draws: 14 slots in the browser and 94 on the
  M4 Max. The page's existing retry at zoom 2, 4 and 8 applies.
- **The uniform.** The ray uniform holds one 16-byte coordinate per slot
  after a 48-byte header, so 512 slots is `48 + 512 * 16 = 8240` bytes,
  inside wgpu's WebGL2 downlevel 16 KiB `max_uniform_buffer_binding_size`,
  and so inside WebGPU's 64 KiB. Before
  this story the P400's 524,286 slots asked for an 8 MiB uniform its 64 KiB
  limit could not bind.

## Problem and reproducer

`RenderGraph::new` on this host's Quadro P400 (Vulkan, driver 580) does not
finish. The device reports `max_sampled_textures_per_shader_stage` 524,288 and
`max_bindings_per_bind_group` `u32::MAX`, so `brick_slot_count` derived
`min(524286, u32::MAX - 1) = 524,286` slots and the ray module was 72,983,478
bytes. `the_section_18_3_rows_render_through_the_graph` was stopped after 28
minutes with no result, and `bin/ocelli.sh gate gpu` ended at its 30-minute
cap in the first graph-building test.

Measured on 2026-12-10, one ray pipeline on the P400 (module plus pipeline,
`volume_ray_module(n)`):

| Slots | WGSL bytes | Pipeline creation |
|-------|-----------|-------------------|
| 14 | 29,566 | 0.44 s |
| 94 | 39,486 | 2.64 s |
| 256 | 60,200 | 11.8 s |
| 512 | 92,968 | 43.6 s |

A graph at the uniform's own bound, 4093 slots, passed 6.7 GB of resident
memory in under six minutes and was stopped. The cost grows faster than
linearly, so no bound from the adapter's limits alone keeps creation short.

## Scope, API and compatibility

In scope: `brick_slot_count` in `crates/ocelli-render/src/graph.rs`, the new
public `ocelli_render::RAY_BRICK_SLOT_CAP: u32`, its pin in
`crates/ocelli-wasm/src/volume.rs`, and `docs/lld/render-graph.md`.

Non-goals: the ray module's shape (one binding and one switch case per
slot), selective residency and eviction (HLD section 30), the browser's
limits, the worker's `RayCapacity` refusal, the 8-bit store (F-315).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `RenderGraph::new`, `new_with_solid_surfaces` | `brick_slot_count` | device limits | compiled ray slots |
| Volume worker, `plan_binding` | `RenderGraph::volume_ray_brick_slots` | visible count against slots | `RayCapacity` or a binding |
| Cap owner | `RAY_BRICK_SLOT_CAP` | whole bricks of the residency budget | 512 |
| Budget owner | `VOLUME_RESIDENCY_BYTES`, `BrickGrid::new` | 256 MiB, the edges | the pin |

## State transitions and invariants

Not applicable. The slot count is fixed at graph creation, as before.

## Ownership, commit and recovery

Not applicable. A device rebuild recompiles with the same limits and the same
cap.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The P400's limits, 524,288 sampled and `u32::MAX` per group, derive 512 slots | `graph::tests::brick_slots_stop_at_the_residency_bound` | no cap (524,286) | implementation |
| AC2 | The browser's default limits, 16 and 1000, still derive 14, and the M4 Max's 96 still derives 94. 513, 514 and 515 sampled derive 511, 512 and 512 | the same test, `brick_slots_leave_room_for_the_residency_and_the_table` unchanged | a cap below 94, an off-by-one at the bound | implementation |
| AC3 | The cap equals the most whole bricks `VOLUME_RESIDENCY_BYTES` holds over the three widths, `[128, 512, 256]` | `volume::tests::the_ray_slot_cap_is_the_whole_bricks_the_budget_holds` in `ocelli-wasm` | a number not derived from the budget, a budget change that leaves the cap behind | implementation |
| AC4 | 512 slots' uniform, 8240 bytes, fits WebGL2's downlevel 16 KiB | the same render test | | implementation |
| AC5 | An existing graph test completes on the P400: `the_section_18_3_rows_render_through_the_graph` | `cargo test -p ocelli-render --test graph -- --ignored` | | implementation, P400 |
| AC6 | F-315's production rows run on the P400: `the_slab_rounds_an_unorm8_tie_half_up`, `the_ray_rounds_an_unorm8_tie_half_up` and the stack plane rows | the named tests | | implementation, P400 |
| AC7 | `bin/ocelli.sh gate gpu` runs to completion on the P400, exit code and wall time reported | the gate | | integrated, P400 |
| AC8 | `docs/lld/render-graph.md` records the cap and its derivation | the LLD diff | | implementation |

## Approach

```rust
fn brick_slot_count(limits: &wgpu::Limits) -> u32 {
    let sampled = limits.max_sampled_textures_per_shader_stage;
    let group = limits.max_bindings_per_bind_group;
    sampled
        .saturating_sub(2)
        .min(group.saturating_sub(1))
        .min(RAY_BRICK_SLOT_CAP)
}
```

`RAY_BRICK_SLOT_CAP` is a literal in `ocelli-render`, because the crate
cannot depend on `ocelli-wasm`, where the budget lives, and the pin in
`ocelli-wasm` holds the two together.

Rejected: the uniform's bound alone, `(64 KiB - 48) / 16 = 4093`, which is a
real limit but does not finish in useful time on the P400. A constant chosen
for test speed, which the lead ruled out. Passing the cap into
`RenderGraph::new`, which changes every caller for a value with one source.

## Dependencies, write ownership and resources

No declared dependency. Writes `crates/ocelli-render/src/graph.rs`,
`crates/ocelli-render/src/lib.rs`, `crates/ocelli-wasm/src/volume.rs` and
`docs/lld/render-graph.md`. The GPU is exclusive while `gate gpu` runs.

## Verification and evidence reuse

`cargo test -p ocelli-render`, the ignored GPU rows named above, `cargo test
-p ocelli-wasm --features volume-worker --lib the_ray_slot_cap`, clippy and
fmt, `bin/ocelli.sh gate gpu`, the release wasm builds and `bin/ocelli.sh
gate wasm`. Mutation: remove the `.min(RAY_BRICK_SLOT_CAP)` and AC1 goes red.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, the count is fixed at creation
- unsafe: none
- Tier A (WebGPU): full, the cap applies
- Tier B (WebGL2): full, the cap applies, and WebGL2's 16 sampled textures
  keep it at 14
- Tier C (CPU): n/a, the volume ray refuses tier C with `TierCUnavailable`
  before any slot is counted

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | the cap at P400, browser, M4 Max and boundary limits | `src/graph.rs` tests |
| unit | the cap is the budget's whole-brick count | `ocelli-wasm` `volume.rs` tests |
| GPU | an existing graph test completes on the P400 | `tests/graph.rs` |

## Parity surface covered

None.

## Deviations

None. The HLD states no slot bound.

## LLD impact

`docs/lld/render-graph.md`: the brick binding paragraph and a new section,
"The ray's brick slot cap, F-316".

## User-facing documentation impact

No change. The browser's slot count is unchanged, and README, the Use book
and the More page state no slot count. The native viewer on a high-limit
adapter now builds a graph where it did not.

## Open questions

- **Settled.** The first `gate gpu` run this story made possible was red on
  `raycast::volume_camera_corner_ties_have_no_zero_length_neighbours`, one
  ULP between alpha and a white sample's red, reproduced at `HEAD` with only
  this cap. The lead folded it into F-315, AC12, which makes a white colour
  exactly 1.

- Graph creation at 512 slots takes about 88 s on the P400, two ray pipelines
  of about 44 s, paid once per test binary because the NVIDIA driver caches
  compiled pipelines per program. That is bounded and not fast. A ray module
  whose cost does not grow with the slot count, for example a texture array
  of bricks, is HLD section 30's selective residency and is not this story.
  Owner: the lead. Not blocking.
