# F-315, The 8-bit unorm store rounds a tie half up in the shader, not in the driver

**Status**: approved
**Epic ref**: E38.83
**Sprint**: S52
**Estimate**: 1w

## Normative source, transcribed

### The operator's decision

Relayed by the lead for this story, 2026-12-09:

> Make Tier A quantise deterministically in the shader, rounding half up like
> the CPU path, so the result does not depend on the driver. Audit every WGSL
> shader in crates/ocelli-render/shaders/ (fusion, labelmap, raycast, slab,
> solid-surface, voi) for the same driver-dependent tie.

The lead's follow-up, 2026-12-10, on the operator's standing instruction to
take the recommended path:

> Fold GRAPH_WGSL into F-315. The stack plane's grey and palette-blend store
> in graph.rs is the migration target's main draw path, so quantise it with
> the same unorm8 helper and constant. [...] Keep the half-up rule and record
> in the plan that it differs from byte_from_channel's half-to-even. Tier C
> uses the CPU rule.

### The finding it answers

A diagnosis on this host's NVIDIA Quadro P400 (Vulkan, driver 580): the folder
viewer's fusion command 48 (`examples/folder-viewer/tests/browser/fusion.mjs
--tier-a` under the gate's receipt environment) fails deterministically, on
the pre-S52 tree too. At half opacity `fs_fuse` yields exactly `0.5`, which is
`127.5` on the 8-bit unorm target. The P400 stores 127. The receipt expects
`[0, 128, 255, 255]`.

### Vulkan, Fixed-Point Data Conversions

Vulkan-Docs `chapters/fundamentals.adoc`, section "Conversion From
Floating-Point to Normalized Fixed-Point" (anchor `fundamentals-fpfixedconv`):

> The conversion from a floating-point value f to the corresponding unsigned
> normalized fixed-point value c is defined by first clamping f to the range
> [0,1], then computing
>
> c = convertFloatToUint(f × (2^b - 1), b)
>
> where convertFloatToUint(r,b) returns one of the two unsigned binary integer
> values with exactly b bits which are closest to the floating-point value r.
> Implementations should round to nearest. If r is equal to an integer, then
> that integer value must be returned. In particular, if f is equal to 0.0 or
> 1.0, then c must be assigned 0 or 2^b - 1, respectively.

At `r = 127.5` the two closest integers are 127 and 128 and they are equally
near, so "round to nearest" does not choose, and either is conformant.

### WebGPU and WGSL

WebGPU, "to a texel value of texture format", which states the rule the
Output Merging step uses:

> Convert wgslColor to format using the same conversion rules as the
> Output Merging step, and return the result.
>
> Note: For non-integer types, the exact choice of value is
> implementation-defined. For normalized types, the value is clamped to the
> range of the type.

WGSL, Channel Formats table, row `8unorm`: shader value `v ÷ 255`, write value
`max(0, min(1, T))`. The table states the clamp and no rounding rule.

WGSL floating point accuracy table: `x + y`, `x - y` and `x * y` are
"Correctly rounded" for f32. `x / y` is "2.5 ULP for |y| in the range
[2^-126, 2^126]".

### The project's CPU convention

`display_index` in `crates/ocelli-render/src/colour.rs`, the address tiers A
and B share through WGSL `table_index`:

```rust
pub fn display_index(display: f32, last: u32) -> u32 {
    if !display.is_finite() || display <= 0.0 {
        return 0;
    }
    let last_f = f32_from_u32(last);
    if display >= last_f {
        return last;
    }
    let rounded = display + 0.5;
    if rounded >= last_f {
        return last;
    }
    // ... the largest integer `lo` with `f32(lo) <= rounded`
}
```

That is `floor(display + 0.5)` clamped to `0 ..= last`, ties up.
`docs/lld/render-graph.md`, "The channel byte rule rounds a tie to even",
records that this matches the reference's `Math.floor(x * 255 + 0.5)` table
quantisation.

### HLD

HLD section 7, `docs/hld/05-rendering.md`: "Two capability tiers, one
codebase. Tier A is WebGPU ... Tier B is WebGL2 through wgpu's downlevel
profile: fragment shaders only, no compute, no storage buffers ... Every
feature declares the tier it needs." Deviation D-07 adds tier C, CPU.

HLD section 25.1, `docs/hld/22-testing-and-tolerance.md`: "Systematic bias,
monochrome: signed mean difference over the informative region within 0.1 of
one display code." A store that sends every tie to the lower code is a
one-sided bias of half a code at each tie pixel, which is that bound's defect
class.

## What the specification does not cover

- The HLD states no rounding rule for a float written to an 8-bit unorm
  target. Vulkan and WebGPU leave the tie to the implementation. This plan
  takes the operator's rule: half up, `floor(x + 0.5)` on the display code
  `x`, clamped to `0 ..= 255`.
- **The two CPU rules are not one rule.** `display_index` rounds a tie up and
  is a table ADDRESS. `byte_from_channel` in `cpu.rs` rounds a channel tie to
  EVEN since F-239, the operator's decision of 2026-11-07, matching
  `Uint8ClampedArray`. The operator named `display_index`, and the receipt's
  128 at 127.5 is consistent with both. The two differ at ties whose lower
  code is even, for example 76.5. Fusion, slab, volume ray and solid surface
  refuse tier C, so they have no tier C counterpart. **The stack plane does
  have one.** Tier C draws grey through the table `display_index` addresses,
  so the grey store's half up IS tier C's rule. Tier C quantises a blended
  palette channel with `byte_from_channel`, so the palette linear blend
  differs from tier C by one code at a tie whose lower code is even: `126.5`
  stores 127 on tiers A and B and 126 on tier C, while `127.5` stores 128 on
  all three. The lead's direction keeps half up on the GPU and tier C on the
  CPU rule. The M4 Max under Metal stored the upper code at all 255 ties
  (`docs/lld/render-graph.md`, F-239), so half up leaves the Mac verification
  host's frames unchanged.
- **Which passes are quantised.** Every fragment entry in `shaders/` that
  writes a computed float to the colour target. A pure copy of an 8-bit unorm
  texel cannot produce a tie, because the texel reads back as `n / 255` and
  `255 * (n / 255)` lies within `1e-5` of the integer `n` (computed for all
  256 codes in f32).
- **Only when the target is 8-bit unorm.** The same pipelines render into
  `Rgba32Float` targets in this crate's tests, whose `f32` readbacks are the
  F-041 and F-054 evidence. Quantising those would change the evidence, not
  fix a tie. So the helper is gated by a WGSL pipeline-overridable constant,
  `unorm8_target`, that every pipeline built from a quantising module must
  supply, set true for `Rgba8Unorm` and `Bgra8Unorm` and false otherwise. It
  has no default, so a pipeline that forgets it fails to build rather than
  silently not quantising.
- **`GRAPH_WGSL` in `graph.rs` is not in `shaders/`** and carries the same
  store in `present_display` mode 0 (grey with no table), in the colour-table
  read of modes 1 and 2, and in the palette linear blend. The lead's ruling
  R3 had recorded that store as measured and left to the driver. The lead's
  follow-up above folds it into this story, so on an 8-bit unorm target it
  now carries codes and stores through `unorm8_store` like the other four.
- **The colour is carried as display codes, not units.** Found during
  implementation and recorded here: WGSL division is 2.5 ULP, and the P400
  divides by a reciprocal, measured on 2026-12-09 at 447 of 511 runtime
  quotients `a / 255` inexact, `255 / 255` among them at `0.99999994`. A
  shader that divides the window down to `[0, 1]` and multiplies back up
  therefore turns the CPU's exact `127.5` into `127.49999`, which any
  rounding rule stores as 127. So on an 8-bit target the four passes carry
  `[0, 255]` codes: `display - ymin` when the output range is 255 (no
  division), `(display - ymin) * 255 / range` otherwise, a table texel
  rounded back to its byte, and the ray's stop bytes as they are. That is
  the domain the CPU composites in (`colour_after_voi` returns display values
  and 0 to 255 table entries). The fusion and ray composites are linear in
  colour and run unchanged on codes. Alpha stays a unit value and is rounded
  at `255 * alpha`. The store receives `n / 255`, within 1e-5 codes of `n`.
- **Sub-ULP inputs remain.** A window function with a division (LINEAR_EXACT
  `(x - c) / w`) or an output range other than 255 can still put a value a
  few ULP from a tie, and that may land either side. That is decision D14's
  measured divergence and is not claimed bit-exact.
- **Only `127.5` is a window tie every adapter hits.** Corrected on
  2026-12-10, when the graph rows first ran here. The first version of AC2
  took HLD 18.3's mathematical ties at stored -120, -40, 120 and 200. They
  are ties in real arithmetic and not in floating point. `-160 / 400` is
  `-0.4000000059604645` in `f32`, so stored -120 gives `25.499998` in `f32`
  and `25.499999999999993` in `f64`, which the CPU also rounds to 25, not 26.
  `-80 / 400` and `80 / 400` give `76.5` and `178.5` only under a correctly
  rounded division, and WGSL division is 2.5 ULP. For a binary `t` in
  `[0, 1]`, `255 * t` is a half only at `t = 0.5`, and `0 / w` is exact under
  any division, so the window rows draw stored 40 as the one tie, with
  controls at least 0.25 from a half.
- **A white ray sample's colour is exactly 1 on a float target.** Folded in
  by the lead on 2026-12-10, same root cause. The composite adds
  `remaining * c * a` to colour and `remaining * a` to alpha, so a white
  sample's red equals its alpha bit for bit exactly when `c` is exactly 1,
  because a product by 1 is exact under WGSL's correctly rounded `*`. The
  grey colour was `(display - ymin) / range` and a stop byte `byte / 255`.
  Both are WGSL divisions, 2.5 ULP, and the P400 measured `255 / 255` at
  runtime as `0.99999994` (`0x3F7FFFFF`) while the window itself returned
  display `255.0` exactly. So `unorm8_window` returns 1 at `display == ymax`
  and 0 at `display == ymin`, and `unorm8_byte` returns 1 at byte 255, on
  the float path. Those are the correctly rounded quotients, so no window
  agreement can get worse, and the interior still divides. The 8-bit path
  never divides at range 255. A display that the window itself rounds below
  `ymax` is not white and is not claimed.
- **Fusion's window pass writes `Rgba16Float`**, not 8-bit unorm, so it is not
  quantised. It carries the domain of the OUTPUT format, so it holds codes on
  an 8-bit target, which f16 stores exactly for every half up to 1024.

## Problem and reproducer

Trigger: fusion command 48, `F254_VIEWER_BINARY=target/release/ocelli-folder-viewer
OCELLI_WORKFLOW_RECEIPTS_RUN=<id> OCELLI_WORKFLOW_RECEIPTS_BINARY=<same>
OCELLI_WORKFLOW_RECEIPTS_ASSETS=<manifest> node
examples/folder-viewer/tests/browser/fusion.mjs --tier-a`. Expected: the
half-opacity check reads `[0, 128, 255, 255]`. Current: the P400 stores 127
and `checkPixels` times out. Natively, `byte_ties.rs` measures the P400's
store at 255 exact ties: 0 rounded up, 255 rounded down.

## Scope, API and compatibility

In scope: `shaders/unorm8.wgsl`, a new shared snippet, and its use in
`fusion.wgsl` `fs_fuse`, `slab.wgsl` `fs_main`, `raycast.wgsl` `fs_main`,
`solid-surface.wgsl` `solid_surface_fragment` and `GRAPH_WGSL` `fs_main`,
with each pipeline supplying `unorm8_target`.

New public item: `ocelli_render::UNORM8_WGSL: &str`, the snippet text, beside
`VOI_WGSL`. `ocelli_render::unorm8_target(format) -> bool`, the one decision
of which formats quantise.

Non-goals: the CPU byte rules, tolerances, the oracle, the receipt itself,
f16 rounding in fusion's window pass, the ray's brick slot count (F-316).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Stack plane, `register` and `tick` | `CompiledGraph` composite pipeline, `GRAPH_WGSL` | graph colour format | stack bytes |
| Folder viewer fusion, `show_fusion_viewport` | `FusionGpu::create`, `fs_fuse` | graph colour format | fused RGBA bytes |
| Folder viewer slab, `show_slab` | `CompiledGraph` slab pipelines | graph colour format | slab bytes |
| Volume ray, `bind_volume_ray` | `RayPipelines` | graph colour format | ray bytes |
| Solid surfaces | `SolidSurfacePipeline::new` | caller's format | surface bytes |
| Rounding owner | `unorm8_code` and `unorm8_store` in `unorm8.wgsl` | half up | one code |
| Domain owner | `unorm8_window`, `unorm8_table`, `unorm8_byte`, `unorm8_unit` | codes on 8-bit, the pre-F-315 value otherwise | carried colour |
| Format decision owner | `unorm8_target(format)` | 8-bit unorm only | constant value |

## State transitions and invariants

Not applicable. The change is stateless arithmetic in a fragment entry and a
pipeline constant fixed at pipeline creation.

## Ownership, commit and recovery

Not applicable. No resource, ticket or commit point changes. Pipelines are
created where they were.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Fusion on an `Rgba8Unorm` target: front unit 1 at opacity 0.5 over back 0, and back 1 at opacity 1 under front 0 at 0.5, store 128. Back colormap entry `(1, 3, 255)` at opacity 0.5 stores `(1, 2, 128)`. Opacity 0.25 stores 64 and 191 | `fusion::tests::fusion_gpu_rounds_an_unorm8_tie_half_up` | driver tie (127, `(0, 1, 127)`), half even (`0` at 0.5), truncation | implementation, P400 |
| AC2 | Slab composite under HLD 18.3's LINEAR_EXACT, centre 40, width 400, on an `Rgba8Unorm` target: stored 40 stores 128. Controls 39, 41, 140 and -60 store 127, 128, 191 and 64. The shared helper is proved at displays 25.5, 76.5, 127.5, 178.5 and 229.5 directly | `slab::the_slab_rounds_an_unorm8_tie_half_up` (production pass), `unorm8::the_shipped_store_rounds_each_tie_half_up_on_a_real_adapter` (shipped helper) | driver tie (127), truncation (126, 63), half even in the helper (76, 178) | implementation, P400 |
| AC3 | Volume ray, stored 64 to display 127.5, on an `Rgba8Unorm` target: stops colour stores `(128, 0, 0, 128)`, grey stores `(64, 64, 64, 128)` | `raycast::the_ray_rounds_an_unorm8_tie_half_up` | driver tie (127 colour and alpha) | implementation, P400 |
| AC4 | Solid surface `linear_rgb (0.5, 1.5 / 255, 0.25)` on `Rgba8Unorm` stores `(128, 2, 64, 255)` | `raycast::a_solid_surface_rounds_an_unorm8_tie_half_up` | driver tie | implementation, P400 |
| AC5 | The same pipelines on `Rgba32Float` targets are unchanged | the existing F-041, F-054, F-254 and ray `f32` readbacks in `gate gpu` | quantising every target | implementation |
| AC6 | Every shader in `shaders/` is quantised or shown not to produce a tie, with the reason | the audit table below, `unorm8_target_is_eight_bit_unorm_only` | an omitted shader | implementation |
| AC7 | The voi.wgsl agreement with `LutChain::map_into`, two f32 ULP at 255, still holds | `voi_shader.rs`, unchanged file, in `gate gpu` | a quantised `lut_chain` | implementation |
| AC8 | Tier B uses the same WGSL through naga's GLSL backend with the override processed. Tier C refuses fusion, slab, ray and solid surface as before, and its stack plane keeps `display_index` for grey and `byte_from_channel` for a palette blend | `tier_b.rs` native GL run or its recorded miss, the existing tier C refusal tests | a tier C byte that changes | implementation, native GL if present |
| AC9 | Fusion command 48 passes on this host, three standalone gate-mode runs | `fusion.mjs --tier-a` under the receipt environment | | integrated, this host |
| AC10 | `docs/lld/render-graph.md` records the rule where fusion and the F-239 tie note are described | the LLD diff | | implementation |
| AC12 | Float target, `raycast::volume_camera_corner_ties_have_no_zero_length_neighbours`, unchanged and bit-exact: a white sample's premultiplied red equals its alpha bit for bit. Before: alpha `0x3F5BF577`, red `0x3F5BF576` on the P400 | that test | a white colour computed by division (`0.99999994`) | implementation, P400 |
| AC11 | The stack plane on an `Rgba8Unorm` target. Grey, no table, LINEAR_EXACT centre 40 width 400, pre-applied stored 40, 39, 41, 140, -60 store red 128, 127, 128, 191, 64. Palette linear, stored 8 and 9 reading red `(255, 0, 0)` and blue `(0, 0, 255)` at weight 0.5 each, stores `(128, 0, 128, 255)` | `graph::the_stack_plane_rounds_an_unorm8_grey_tie_half_up`, `graph::the_stack_plane_rounds_an_unorm8_palette_blend_tie_half_up` | driver tie (127, `(127, 0, 127, 255)`), truncation (126, 63) | implementation, P400 |

## Approach

1. `shaders/unorm8.wgsl`, `UNORM8_WGSL`:

   ```wgsl
   override unorm8_target : bool;

   fn unorm8_code(code : f32) -> f32 {
       if (!(code > 0.0)) { return 0.0; }
       if (code >= 255.0) { return 255.0; }
       return floor(code + 0.5);
   }
   ```

   plus `unorm8_window`, `unorm8_table`, `unorm8_byte` and `unorm8_unit`,
   which return codes when `unorm8_target` is true and the pre-F-315 value
   otherwise, and `unorm8_store(rgb, alpha)`. `!(code > 0.0)` sends NaN to
   0, as `display_index` does. The store's `n / 255` is within a few ULP of
   the code, and `255 * f32(n / 255)` lies within `1e-5` of `n`, so the
   store's round-to-nearest returns `n` with no tie left to decide.
2. Each of the four fragment entries carries its colour through those
   helpers and returns `unorm8_store(...)`. Both fusion passes take the
   constant of the output format.
3. Each pipeline built from those modules supplies
   `("unorm8_target", f64::from(u8::from(unorm8_target(format))))`. naga
   30.0.1 maps an f64 to a bool override as `value != 0.0 && !value.is_nan()`
   (`back/pipeline_constants.rs`, `map_value_to_literal`), and wgpu-hal
   30.0.1 runs `process_overrides` on the Vulkan and GLES backends.

Rejected: quantising unconditionally (changes the float evidence), choosing
module text per format (two module texts for one pipeline family), quantising
in `lut_chain` (breaks AC7 and the stage's `f32` contract).

## Dependencies, write ownership and resources

No declared dependency. Writes `crates/ocelli-render` shaders, `fusion.rs`,
`graph.rs`, `slab.rs` callers, `solid_surface_gpu.rs`, `lib.rs`, tests, and
`docs/lld/render-graph.md`. The GPU is exclusive while `gate gpu` runs.

## Verification and evidence reuse

`cargo test -p ocelli-render`, `cargo clippy -p ocelli-render --all-targets
-- -D warnings`, `cargo test -p ocelli-render -- --ignored --test-threads=1`
(the `gate gpu` selection) on the P400, `bin/ocelli.sh gate gpu`, the
release wasm builds and `bin/ocelli.sh gate wasm`, fusion command 48 three
times, `bin/ocelli.sh gate prose`. Semantic RED is the new GPU tests run
against the unchanged shaders. Mutation: drop the `+ 0.5`.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The constant is fixed at pipeline creation
- unsafe: none
- Tier A (WebGPU): full, quantised in the shader on 8-bit unorm targets
- Tier B (WebGL2): full, the same WGSL through naga's GLSL backend, the
  override processed by wgpu-hal's GLES device
- Tier C (CPU): n/a for fusion, slab, volume ray and solid surface, which
  report unavailable on tier C as before. The stack plane is full on tier C
  through the CPU rules, unchanged: grey ties up through `display_index`,
  the same rule as this store, and a blended palette channel ties to even
  through `byte_from_channel`

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | fusion ties and controls, hand-computed | `src/fusion.rs` tests |
| fixture | slab ties under HLD 18.3's LINEAR_EXACT window, PS3.3 C.11.2.1.3.2 | `tests/slab.rs` |
| fixture | stack plane grey tie, same window, and palette blend tie, PS3.3 C.7.6.3.1.5 | `tests/graph.rs` |
| fixture | ray tie at display 127.5, colour and alpha | `tests/raycast.rs` |
| fixture | solid surface tie | `tests/raycast.rs` |
| unit | `unorm8_target` formats, module text carries the helper | `src/graph.rs`, `tests/fusion.rs` |

Hand-computed values. `unit` is the shader's output before the store.

| Pass | Input | unit × 255 | Half up | Half even | P400 store |
|------|-------|-----------|---------|-----------|-----------|
| fusion | front 1 × 0.5, back 0 | 127.5 | 128 | 128 | 127 |
| fusion | back colormap `(1, 3, 255) / 255` × 0.5 | 0.5, 1.5, 127.5 | 1, 2, 128 | 0, 2, 128 | 0, 1, 127 |
| fusion | front 1 × 0.25, back 0 | 63.75 | 64 | 64 | 64 |
| fusion | front 0, back 1 × 1 × 0.75 | 191.25 | 191 | 191 | 191 |
| slab and stack grey | stored 40, `((40 - 40) / 400 + 0.5) × 255` | 127.5 | 128 | 128 | 127 |
| slab and stack grey | stored 41 | 128.1375 | 128 | 128 | 128 |
| slab and stack grey | stored 39 | 126.8625 | 127 | 127 | 127 |
| slab and stack grey | stored 140, `(100 / 400 + 0.5) × 255` | 191.25 | 191 | 191 | 191 |
| slab and stack grey | stored -60, `(-100 / 400 + 0.5) × 255` | 63.75 | 64 | 64 | 64 |
| helper | display 76.5, 178.5 | 76.5, 178.5 | 77, 179 | 76, 178 | 76, 178 |
| helper | display 25.5, 229.5 | 25.5, 229.5 | 26, 230 | 26, 230 | 25, 229 |
| stack palette | `0.5 × (255, 0, 0) + 0.5 × (0, 0, 255)`, alpha `0.5 × 255 + 0.5 × 255` | 127.5, 0, 127.5, 255 | 128, 0, 128, 255 | 128, 0, 128, 255 | 127, 0, 127, 255 |
| ray | stops `(0.5, 0, 0)`, alpha 0.5 | 127.5, 127.5 | 128, 128 | 128, 128 | 127, 127 |
| ray | grey 0.25, alpha 0.5 | 63.75, 127.5 | 64, 128 | 64, 128 | 64, 127 |
| surface | `(0.5, 1.5 / 255, 0.25)` | 127.5, 1.5, 63.75 | 128, 2, 64 | 128, 2, 64 | 127, 1, 64 |

## Parity surface covered

None. The receipt's 128 is this repository's expectation. Cornerstone3D draws
fusion through vtk.js WebGL and inherits the same driver store.

## Deviations

None. The HLD states no rounding rule for the store.

## LLD impact

`docs/lld/render-graph.md`: the F-239 tie section, where ruling R3 is
replaced for 8-bit targets, and "The 8-bit unorm store, F-315".

## User-facing documentation impact

No change. README, the Use book and the More page describe fusion, slab and
volume behaviour, not the store's rounding. A pixel at an exact tie moves by
one code on hosts whose driver rounded it down, and no control, notice or
refusal changes. Searched all three for "round", "tie" and "unorm".

## Open questions

None open. The two raised during implementation are settled:

- `RenderGraph::new` did not finish on this host, because the P400's limits
  made the ray module declare 524,286 brick bindings. F-316 caps the slot
  count, and AC2, AC3 and AC11's production rows ran on the P400 on
  2026-12-10.
- `GRAPH_WGSL`'s store, held by ruling R3, is folded into this story by the
  lead's follow-up of 2026-12-10, AC11.
