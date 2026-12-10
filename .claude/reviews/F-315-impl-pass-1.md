# F-315 implementation, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: the staged change set in `/data/projects/ocelli`, branch
`sprint/s52` on `2a51b489`, F-315's paths plus the F-315 parts of `graph.rs`,
`lib.rs` and `docs/lld/render-graph.md`. Mutations and probes ran in a private
worktree under the scratchpad with the staged patch applied
(`git diff --cached --binary` compared byte for byte after restore), since
removed. The index and the canonical worktree were not touched. Plan:
`.claude/plans/F-315-design.md`, AC1 to AC12.

**Count: 0 defects, 0 smells, 4 nitpicks.**

## Tests run now, on the Quadro P400 under Vulkan

| Row | Result |
|---|---|
| `fusion::format_decision::fusion_gpu_rounds_an_unorm8_tie_half_up` | ok |
| `tests/unorm8.rs`, all four, ignored included | ok. The GL row printed "native Backends::GL found no adapter", so tier B did not run here |
| `raycast` `the_ray_rounds_an_unorm8_tie_half_up`, `a_solid_surface_rounds_an_unorm8_tie_half_up`, `volume_camera_corner_ties_have_no_zero_length_neighbours` | ok |
| `slab` `the_slab_rounds_an_unorm8_tie_half_up` | ok |
| `graph` `the_stack_plane_rounds_an_unorm8_grey_tie_half_up`, `..._palette_blend_tie_half_up` | ok |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | clean |

With `unorm8_target` off, the driver's store of the same unit values was
`[25, 76, 127, 178, 229, 127, 128]` with alpha 127. That confirms the P400
stores every exact tie low.

## Mutations, each against the rows above

| Mutation | Red | Green |
|---|---|---|
| M1 `floor(code + 0.5)` to `floor(code)` | fusion, shipped helper, text check, surface, ray, slab, both stack rows | corner ties (float, expected) |
| M2 `unorm8_target` drops `Rgba8Unorm` | fusion, format table, surface, ray, slab, both stack rows | shipped helper (sets the constant itself, expected) |
| M3 remove the float `display == ymax` return 1 | `volume_camera_corner_ties_have_no_zero_length_neighbours` (AC12) | all 8-bit rows, expected |
| M4 half to even in `unorm8_code` | fusion (0.5 to 0), shipped helper (76.5, 178.5), text check | surface, ray, slab, stack. Their ties have an odd lower code, so half even gives the same byte. Expected, and the plan says so |
| M5 `unorm8_table` without its rounding | nothing | everything, see N2 |
| M6 alpha left to the driver | shipped helper, ray | others, which write alpha 1 |
| M7 remove the float `byte == 255` return 1 | nothing | everything, see N3 |

So the rounding rule, the format decision, the alpha store and the AC12
endpoint are each pinned by a test that goes red. Two guards are not (N2, N3).

## The lead's questions, answered by execution

1. **`floor(x + 0.5)` over every f32 code.** I checked every f32 on a 2^-16 grid
   over `[0, 255]` and the f32 predecessor of every `k + 0.5`. It matches
   true half up everywhere except one input: `0.49999997` (`0.5 - 2^-25`).
   There `x + 0.5` rounds to 1.0, so the result is 1 instead of 0. CPU
   `display_index` computes the same `display + 0.5` in f32 and gives the
   same 1, so the GPU and the CPU still agree, which is the rule the operator
   named. WGSL's "correctly rounded" add allows either neighbour, so a GPU
   could give 0 at that one input. That is a half-ULP input and is not worth a
   finding. The near tie `25.499998` gives `25.999998`, which is exact in f32,
   so it stores 25, the same as the CPU. Clamping comes first:
   `!(code > 0.0)` sends a negative value or NaN to 0, `code >= 255` gives
   255, and only values inside that range are rounded. Values in
   `(254.5, 255)` floor to 255. The store's `n / 255` reads back exactly for
   all 256 codes in f32, and a reciprocal multiply is off by at most
   `1.5e-5` codes. That leaves the driver no tie, provided it rounds to
   nearest as Vulkan says it should.
2. **Pipeline constants in the pinned wgpu 30.0.1 and naga 30.0.1.** The
   registry source has `constants: &'a [(&'a str, f64)]` in
   `wgpu/src/api/common_pipeline.rs`. `map_value_to_literal` maps BOOL as
   `value != 0.0 && !value.is_nan()`. `process_overrides` is called in
   wgpu-hal's vulkan, gles, metal and dx12 devices. Every pipeline built from
   a module that includes the helper passes the constant to both stages:
   graph composite, the four slab blends, both ray pipelines, both fusion
   passes, and the solid surface. On formats: the sRGB variants are correctly
   false, because an sRGB target encodes after the shader and a code divided
   by 255 would then be wrong. The graph's colour format is the surface's
   first renderable format. In the browser, wgpu's webgpu backend puts
   `getPreferredCanvasFormat` first, which is only ever `rgba8unorm` or
   `bgra8unorm`, and the oracle candidate uses `Rgba8Unorm`. No 8-bit target
   the product uses is missed. A native surface that lists an sRGB format
   first would keep the driver's tie, which is pre-existing gamma behaviour
   and outside F-315.
3. **Float evidence.** On a float target every helper returns the pre-F-315
   expression, except at `display == ymax`, `display == ymin` and byte 255.
   `0 / range` was already exactly 0, so only the top end moves, from
   `0.99999994` to the correctly rounded `1.0`. Every CPU expectation computes
   that quotient correctly rounded, so no agreement can get worse.
   `voi_shader.rs` uses `lut_chain` directly and is untouched. `tier_b.rs`
   renders into `Rgba32Float`. The implementer's `gate gpu` log is green, and
   I did not rerun the full gate.
4. **Palette blend, 126.5.** `byte_from_channel` in `cpu.rs` is
   `round_ties_even`, and tier C's `rgb_bytes` uses it, so 126.5 gives 126 on
   tier C and 127 on tiers A and B. The tie is reachable through palette
   linear interpolation at weight 0.5, for example 2x magnification. That is
   a one-code cross-tier difference. A user sees it only by comparing two
   machines, and it already existed before F-315 on the Metal host, which
   stores ties up. It is recorded in the plan, the LLD and the test's doc
   comment. The claim is computed from the two rules rather than measured by
   a 126.5 GPU row. Since `round_ties_even` is unambiguous, I do not raise a
   finding.
5. **Fixtures recomputed in f32 from PS3.3 C.11.2.1.3.2**, `((x - 40) / 400 +
   0.5) * 255`. Stored 40 gives 127.5 (128), 39 gives 126.8625 (127), 41
   gives 128.1375 (128), 140 gives 191.25 (191), -60 gives 63.75 (64), and
   -120 gives 25.499998 (25), which matches the plan's correction. Fusion:
   `0.5`, `(0.5, 1.5, 127.5)`, `63.75` and `191.25` give 128, `(1, 2, 128)`,
   64 and 191. Surface: `f32(1.5 / 255) * 255` is exactly 1.5, so 2. Ray:
   `127.5 * 0.5 = 63.75` gives 64, alpha 127.5 gives 128, and the red stop
   gives 128. Every value matches.
6. **Do the tests bite.** Yes for the rule, the format decision, alpha and
   AC12, per the mutation table.
7. **Audit table.** `labelmap.wgsl` copies an `Rgba8Unorm` overlay texel
   (`labelmap.rs:116`) into a blend-free pipeline, so it cannot make a tie.
   `voi.wgsl` has no entry point (zero `@fragment`). `fs_window` writes
   `Rgba16Float`, and halves are exact there. The rows are correct. See N4
   for shaders the table does not list.

## Nitpicks

**N1. Carrying codes through `fs_window`'s `Rgba16Float` target moves the
remaining f16 dependence. It does not remove it.** `crates/ocelli-render/shaders/fusion.wgsl`
`fs_window`, front layer without a colour table. Measured on the P400 with a
probe that wrote f32 values into `Rgba16Float`: 127.47 became 127.4375,
200.45 became 200.375, and the unit 0.49988 became 0.499756. So this driver
truncates to f16, and in the code domain that is exact for byte rounding.
Simulated over 2 million uniform codes, on an adapter that rounds f16 to
nearest even, the code domain stores one code high at 4.2% of pixels with
signed mean +0.042. The pre-F-315 unit domain gave 2.1% with signed mean
+0.0001. The plan lists f16 rounding as a non-goal, and table-coloured fronts
carry integer codes, which are exact. Still, the LLD could say that the
window pass's f16 store is still driver-rounded, with the P400 measured as
truncating, rather than only that halves are exact.

**N2. `unorm8_table`'s rounding is not observable on this host.**
`shaders/unorm8.wgsl` `unorm8_table`. M5 (`texel * 255.0`, no rounding) left
every row green, because the P400 reads `n / 255` back exactly. It is a
reasonable defensive step for adapters whose texel read is inexact, but no
test proves it.

**N3. The float-path `byte == 255` special case in `unorm8_byte` has no
test.** M7 left `volume_camera_corner_ties_have_no_zero_length_neighbours`
green, so that row draws a grey sample, not a stop. The LLD paragraph "On a
float target a white sample is exactly 1" names `unorm8_byte` alongside
`unorm8_window`. Only the window half is proven. Smallest regression: a
`Rgba32Float` stops row with a byte-255 stop that asserts red bits equal
alpha bits. Only float readbacks are affected. User bytes go through the
8-bit branch.

**N4. The audit table lists the shaders in `shaders/` plus `GRAPH_WGSL`, but
leaves out three other fragment entries that write a colour target.** They
are `ORTHO_OVERLAY_WGSL` in `graph.rs`, `src/volume_surface.wgsl` and
`src/fill_rate.wgsl`. None of them can make a tie. The overlay is an
`Rgba8Unorm` texel under fixed-function `ALPHA_BLENDING`, and
`(c_s n + c_d (255 - n)) / 255 = k + 0.5` has no integer solution because the
left side doubled is even and `255 (2k + 1)` is odd. The volume surface
copies a cell of the same format. The fill rate shader is the probe. A row
each would make the table complete.

## Not exercised

- Tier B on native GL: no GL adapter on this host, recorded miss.
- `gate gpu` in full, fusion command 48 in the browser, the Metal host and
  any adapter that rounds f16 to nearest even (N1 is simulated, not
  measured there).
- The browser WebGPU path's handling of the override, which goes to the
  browser's own pipeline-constant code rather than naga in wgpu-hal.
