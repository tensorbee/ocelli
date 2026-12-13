# F-316 implementation, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: the staged change set in `/data/projects/ocelli`, branch
`sprint/s52` on `2a51b489`, staged together with F-315. F-316's scope is
`.claude/plans/F-316-design.md`, `crates/ocelli-wasm/src/volume.rs`, and in the
shared files `brick_slot_count`, `RAY_BRICK_SLOT_CAP` and
`brick_slots_stop_at_the_residency_bound` in `crates/ocelli-render/src/graph.rs`,
the cap export in `crates/ocelli-render/src/lib.rs`, and the slot sentence and
the F-316 section of `docs/lld/render-graph.md`. F-315's parts are out of
scope. Mutations ran in a private worktree under the scratchpad with the staged
patch applied and its own `CARGO_TARGET_DIR`, both since removed. The index and
the canonical worktree were not touched. The GPU was not used. Plan: AC1 to AC8.

**Count: 0 defects, 0 smells, 2 nitpicks.**

## The lead's questions, answered from the code

### 1. Is 512 right for every voxel width

Yes. A slot is a binding, not bytes. The bytes a ray binds are the level 0
bricks of one residency, and those bricks partition a volume the worker has
already admitted under `VOLUME_RESIDENCY_BYTES` (`volume.rs:115`, checked at
`volume.rs:1979` and `:3259`). Clipped edge bricks are created at their clipped
extent (`clipped_brick` in `graph.rs`), so the bound textures can never sum to
more than the volume's own bytes, whatever the slot count. An 8-bit volume
binds at most its own 128 or fewer whole bricks into a 512 slot pool, and a
float32 one at most 256 whole. The unused slots cost shader size, not memory.
The byte budget is therefore enforced by the worker's admission, not by the
slot count, and the slot count only needs to be at least what the widest case
can ask for in whole bricks. 512 is the maximum of `[128, 512, 256]`, and the
edges come from `BrickGrid::new`, which `ocelli-volume`'s `brick_grid` and
`brick_grid_at` also use, so the ray and the pin read the same edges.

The plan states honestly that the whole-brick count is not the maximum brick
count: clipped edges can give more, `513 x 513 x 449` at sixteen bits is 648.
Such a view is refused with `RayCapacity` by `plan_binding` (`volume/lod.rs:45`),
never drawn as a subset. This matches the LLD's "the ray does not draw a
subset" and D11's chunked path, and it is what every adapter that drew a ray
already did at 14 or 94 slots.

### 2. Can the cap reduce what renders

Not on any measured adapter. `brick_slot_count` is `min(sampled - 2, group - 1,
512)`. The 16 sampled default gives 14 and the M4 Max's 96 gives 94, both
asserted (`graph.rs:8426`, `:8432`, `:8462`). The P400, the only measured
adapter above 514 sampled, built no graph at all before. In production the
device is opened with `adapter.limits()` (`probe.rs:477`), not
`Limits::default()`, so a browser's compiled count is its adapter's reported
limit minus two. A browser exposing more than 514 sampled textures per stage
would have compiled more than 512 slots before, and a view of more than 512
visible bricks on it would now refuse. No such adapter is measured and none is
known in the tree, see N1.

### 3. The uniform and the min terms at their edges

`RayParams` is nine `u32`/`f32` words plus three `f32`, 48 bytes, then
`array<vec4<u32>, __RAY_SLOTS__>` (`raycast.wgsl:32-46`). 512 slots is 8240
bytes. That is inside wgpu's `downlevel_webgl2_defaults` 16 KiB, which the test
asserts, and inside WebGPU's 64 KiB default. I confirmed by execution that
`wgpu::Limits::default().max_uniform_buffer_binding_size` is 65536 at the
pinned wgpu, see N2.

Challenge cases the author did not test, added in the private worktree and
green: group 512, 513, 514 and 0 with sampled 524,288 give 511, 512, 512 and 0,
so the group term meets the cap at the same edge as the sampled term.
`downlevel_webgl2_defaults()` gives 14.

### 4. Is the pin derived from the budget, and does a mutation go red

The `ocelli-wasm` test computes `VOLUME_RESIDENCY_BYTES / (edge^3 *
bytes_per_voxel)` with `BrickGrid::new`'s edge and `BrickWidth::bytes_per_voxel`,
asserts the hand-computed table `[128, 512, 256]`, then asserts the maximum
equals `RAY_BRICK_SLOT_CAP`. It does not read the constant into the arithmetic.
It runs in `gate test` through the `volume-worker` suite (`bin/ocelli.sh:394`).

| Mutation | `brick_slots_stop_at_the_residency_bound` | `the_ray_slot_cap_is_the_whole_bricks_the_budget_holds` |
|---|---|---|
| none | green | green |
| cap 256 | red, `graph.rs:8458` | red, left 512 right 256 |
| cap 1024 | red, `graph.rs:8458` | red, left 512 right 1024 |
| `.min(RAY_BRICK_SLOT_CAP)` removed | red, `graph.rs:8457` | not applicable |

A budget change is caught twice: the `[128, 512, 256]` assertion here and the
existing `BUDGET_IS_256_MIB` const assert.

### 5. About 88 s of graph creation on a high-limit native adapter

No user-facing path pays it repeatedly. Production `RenderGraph::new` callers
outside tests are `ocelli-wasm/src/canvas.rs:1887` and `:1889` (browser, once
per canvas table), `ocelli-render/src/tier_b.rs:106` and `:401` (reached from
`canvas.rs:2212`, WebGL2, 14 slots), and `tools/oracle/src/gpu_candidate.rs:30`,
one graph per oracle `produce_tier_a` run, a development tool. `ocelli-native`
only resolves the tier (`ocelli-native/src/lib.rs:42`, `:118`) and creates no
graph. The folder viewer is the browser path. Not a finding. The plan records
the cost and the owner in its open questions.

## Implementer evidence, read

`scratchpad/f316/gate-gpu2.rc` is `rc=0 secs=2437`, `ALL GREEN`. The first run,
`gate-gpu.rc` `rc=1`, failed on `raycast`, the one ULP white-sample case the
plan says was folded into F-315 AC12. The prose gate log is clean. The 205 of
205 count was not recounted.

## Nitpicks

**N1.** `crates/ocelli-render/src/graph.rs:1197` and
`docs/lld/render-graph.md:677`. "The cap changes no frame an adapter draws
today" / "drew before it" is universal, and its evidence is three adapters plus
the default limits. Production opens the device with `adapter.limits()`, so the
browser's 14 is the default-limits case, not a guarantee. Expected: scope the
sentence to the measured adapters, for example "on any adapter measured: the
16 sampled default compiles 14, the M4 Max 94, and the P400 built no graph".
Not blocking, because an adapter that exposes more than 514 sampled textures and
compiles a larger ray module in useful time is not known, and the result there
would be a `RayCapacity` refusal, not a wrong pixel.

**N2.** `crates/ocelli-render/src/graph.rs:1206` and
`.claude/plans/F-316-design.md:85`. "inside WebGPU's 16 KiB minimum for
`max_uniform_buffer_binding_size`". WebGPU's default and minimum for that limit
is 64 KiB, which the pinned wgpu's `Limits::default()` returns. 16 KiB is wgpu's
`downlevel_webgl2_defaults`, which is what the test checks and what AC4 says.
Expected: "inside the WebGL2 downlevel 16 KiB, and so inside WebGPU's 64 KiB".

## Not exercised

No GPU run. Browser adapter limits on Chrome, Firefox or Safari were not
measured. The P400 pipeline timings were read from the plan, not repeated.
