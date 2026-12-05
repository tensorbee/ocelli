F-253 slice 2a pass 1: 0 defects, 2 smells, 4 nitpicks.

Reviewed `git diff HEAD^ HEAD` (5fb73508) against `.claude/plans/F-253-design.md`: Normative source, decision 4, the ocelli-render Scope, AC3, AC4, Slice 2a and the lead rulings.

## What was verified

- CAMERA_WGSL holds exactly the four removed inline lines of the stack `fs_main` and the removed `DeviceCamera` struct and binding 4 declaration, character for character. `tier_b_fragment_module()` places it after `TABLE_INDEX_WGSL` and before `GRAPH_WGSL`, so the stack module text is a reordering of declarations only. Identity camera times `(x, y, 0, 1)` returns `x` and `y` exactly, so the existing slab rows that never call `set_view` index the same texels. No existing expected value moved, the diff adds tests only.
- The four respelled literals keep their f32 bits: 0.87719298 and 0.877193 are both 0x3F608FB8 (1063292856), 0.40100251 and 0.4010025 are 1053642803, 0.77694236 and 0.7769424 are 1061610930, 0.57644110 and 0.5764411 are 1058247077.
- The slab fragment maps through `device_to_image` before the negative check and the texel bounds check, truncates to the nearest texel with `textureLoad`, discards outside the value and mask textures, and `reduced` plus `lut_chain` still exist once. Stage 1 stays on the CPU staging and the uniform carries the identity rescale on a pre-applied slab.
- AC3 and AC4 by hand from PS3.3 C.11.2.1.2.1 with c' = c - 0.5 and w' = w - 1. AC3 (c' 149.5, w' 399): 30 gives 51.12782, 300 gives 223.68421, 0 gives 31.95489, 110 gives 102.25564. AC4, staged by C.11.1 as -1 * SV + 1000 to 1000, 970 and 700 (c' 859.5, w' 399): 970 gives 198.12030, 1000 gives 217.29323, 700 gives 25.56391, 890 gives 146.99248. Every sample sits inside the linear segment, no clamp applies. All eight match the implementer. Reduce-then-rescale MIP selects stored 300, rescales to 700 and draws 25.56391, which the MIP row rejects both through the 0.0001 tolerance and the explicit `> 1.0e-2` check. Each test literal is within one f32 ULP of value / 255.
- wgpu is pinned `=30.0.1` (Cargo.toml:97, Cargo.lock). The new calls, `BindGroupEntry { binding, resource }`, `Buffer::as_entire_binding` (wgpu-30.0.1 src/api/buffer.rs:236), `BindGroupLayoutEntry` through the existing `uniform_binding` closure, and the test's `TextureDescriptor` fields (wgpu-types-30.0.1 src/texture.rs:506-528), match the pinned source.
- Device loss: a rebuilt slot starts with `slab: None`, so `show_slab` re-runs `stage_slab`, which binds the new slot's camera buffer, and `create_gpu_slot` rewrites `state.camera`, which `set_view` now stores for a slab.

## Runs

`bin/ocelli.sh test ocelli-render` green. `bin/ocelli.sh gate gpu` ALL GREEN, both new rows pass with every existing slab, ortho and stack row. `bin/ocelli.sh clippy ocelli-render` and `bin/ocelli.sh fmt` green. `bin/ocelli.sh gate native` green. The first run failed in step 7 on a missing NODE_OPTIONS preload, which is the host environment, and it was green with NODE_OPTIONS unset. `cargo test -p ocelli-wasm --no-default-features --features volume-worker` green. `bin/ocelli.sh wasm-volume` then `pin_and_size_check.py --with-size`: volume 4,366,009 bytes against baseline 4,364,767 and ceiling 4,583,005, main 2,228,531 against ceiling 2,317,649, decode 2,430,025 against ceiling 2,551,302, gzip within its record. The script still exits 1 because pkg-video and pkg-mpeg2 were not built on this host, which this slice does not reach. `prose_check.py` green.

Mutations, each applied to one file, run with `cargo test -p ocelli-render --test slab -- --ignored fitted_camera`, then restored with `git checkout` of that file:

| Mutation | Result |
|----------|--------|
| `let mapped = at;` in slab.wgsl, the camera multiply dropped | red, both rows |
| negative-coordinate discard deleted in slab.wgsl | red, both rows |
| MIP `max` and MinIP `min` swapped in slab.wgsl | red, both rows |
| `set_view` admits `Pass::Stack(_)` only | red, both rows |
| `transpose(camera.css)` in CAMERA_WGSL | red, both rows |
| dpr divide dropped on x in CAMERA_WGSL | green on the slab rows at dpr 1, red in `tests/view.rs` (`device_fragments_are_divided_by_dpr_before_the_css_camera`, `fractional_dpr_selects_the_derived_texels`), so the shared snippet is covered |
| `let x = 1 - i32(mapped.x);` in slab.wgsl, texel columns mirrored | green, see S2 |

## Smells

**S1. crates/ocelli-render/src/graph.rs:5492-5493, made reachable by graph.rs:3037.** `frame_load_op` loads rather than clears for an unbound, non-stale, ungrouped slab. Before this slice a slab drew at framebuffer positions, so its drawn footprint only changed when the image size changed. Now `set_view` moves the footprint. Scenario: a slab registered alone on a private target draws through one camera, then `set_view` pans it by one css pixel. Fragments that drew before and now map outside the image discard, and the previous frame's grey stays in those pixels. That is a quietly wrong pixel, not a crash. The product route binds the slab row to the surface in slice 2b, and a bound target clears, so the canvas is not affected today, but the native API exposes the stale state now. Fix: clear when the slab is the first pass encoded into its target, which the grouping already answers through `first_into_target`, so a slab still composites over a stack beneath it. Add a row that draws, pans with `set_view`, and asserts the pixel that left the footprint reads the clear colour. Alternatively record the limit in the `set_view` doc and the LLD if the lead rules unbound sole slabs out of scope.

**S2. crates/ocelli-render/tests/slab.rs:767-783 and 877-885.** Both texel columns carry the same stored column, so the readback cannot tell which texel a drawn pixel selected. A mirrored, swapped or off-by-one texel index that keeps the discard pattern passes, which the mirror mutation above confirms. AC3's rejection column names a slab drawn without the camera, and a camera applied with the wrong x translation sign plus a compensating truncation is the same class. Fix: make texel 1 a different column whose reductions are hand-computed, for example 30, 30, 30, which draws 51.12782 under every blend in AC3 (red 0.20050125), and assert pixel 1 against the AC values and pixel 2 against that constant per blend.

## Nitpicks

**N1. crates/ocelli-render/src/graph.rs:668-669 and 691.** The CAMERA_WGSL doc says "`GRAPH_WGSL` and `slab_module()` both include this text". `GRAPH_WGSL` does not include it. `tier_b_fragment_module()` concatenates it before `GRAPH_WGSL`. The `GRAPH_WGSL` doc still reads "Group 0 binding 4 is the column-major camera matrix" as though `GRAPH_WGSL` declares it. Fix: say `tier_b_fragment_module()` and `slab_module()` include the snippet, and have the `GRAPH_WGSL` doc say binding 4 comes from CAMERA_WGSL.

**N2. crates/ocelli-render/src/graph.rs:3062-3071.** The `is_slab` override to `Interpolation::Nearest` cannot be observed. A slab's `state.interpolation` is always `Nearest`, because `set_stack_interpolation` refuses every pass but a stack, and slab.wgsl never reads `camera.scale.y`. Replacing the branch with `interpolation` passes every test, and no test can be written to fail. Fix: drop the branch and keep the comment's claim as a sentence on why `state.interpolation` is nearest for a slab, or keep it and say in the comment that it is defensive and untestable.

**N3. crates/ocelli-render/tests/slab.rs:726-739.** AC3's "Wrong implementation rejected" column names window-then-average and an integer mean. With 0, 30 and 300 every sample is inside the linear segment, so window-then-average gives the same 102.25564, and the mean 110 is integral, so this fixture rejects neither. The file still rejects both, through the existing row at tests/slab.rs:620-640 (window of each sample) and AC10 at tests/slab.rs:1001 (non-integral mean 12.32666015625). Fix: name those two rows in the AC3 doc comment so the traceability is honest, or move the claim in the plan's AC3 row.

**N4. crates/ocelli-render/src/lib.rs:124.** CAMERA_WGSL is `pub` and re-exported at the crate root, but nothing outside `ocelli-render` reads it. The plan asks for one shared snippet, not a public item. Fix: `pub(crate)` and drop the re-export, unless a later slice consumes it, in which case say so in the doc.
