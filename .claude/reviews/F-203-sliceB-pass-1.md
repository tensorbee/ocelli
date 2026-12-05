# F-203 slice B, microscope pass 1

- Story: F-203 slice B, ocelli-render background mode and presence mask
- Branch: work/f-203-render-glm-s49, worktree ocelli-wt/f203r
- HEAD: 349da741 (parent 0ee199ad), reviewed as `git diff HEAD~1`
- `git write-tree`: 937982b7b8981480981b12ddb9fbedc40dc2a9fb (same before and after the pass)
- Plan: .claude/plans/F-203-design.md, Scope at lines 700 to 738, write set 1280 to 1314, Tests rows `fixture` and `regression` at 1442 and 1443, lead rulings passes 4 to 6 at 1785 to 1847 and the pass 7 write-set additions at 1311
- Pinned wgpu: `=30.0.1` (Cargo.toml:97), source read under ~/.cargo/registry/src/index.crates.io-*/wgpu-30.0.1 and wgpu-types-30.0.1
- Reviewer: independent, not the implementer. No commit. All mutations on copies, restored with cp and cmp, `git diff --quiet HEAD` exit 0 at the end.

## Counts

F-203 slice B pass 1: 4 defects, 3 smells, 3 nitpicks. Verdict: NOT CLEAN.

## Commands and exits

| Command | Exit | Result |
|---------|------|--------|
| `cargo test -p ocelli-render` | 0 | 271 passed, 0 failed, 137 ignored |
| `cargo test -p ocelli-render -- --ignored --test-threads=1` | 0 | 137 passed, 0 failed, on this host's Metal adapter (tier A). The five background GPU rows ran on a device, confirmed with `--nocapture` |
| `cargo test -p ocelli-oracle --lib gpu_candidate -- --ignored --test-threads=1` (the second half of `gate gpu`) | 0 | 1 passed |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | 0 | clean |
| `cargo check -p ocelli-render --target wasm32-unknown-unknown` | 0 | clean |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown` | 0 | clean |
| `cargo fmt --check -p ocelli-render` | 0 | clean |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN |
| `bin/ocelli.sh gate device` | 0 | ALL GREEN |
| `bin/ocelli.sh gate prose` | 0 | ALL GREEN |

All with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203r`. Tier B was not a separate device run on this host.

## 1. Arithmetic, recomputed by hand

- Modality, PS3.3 C.11.1: stored 100.5 at slope 2 and intercept -1024 is 201 - 1024 = -823.
- LINEAR, PS3.3 C.11.2.1.2.1, c = -823 and w = 4: c - 0.5 = -823.5, w - 1 = 3, the low edge is -823.5 - 1.5 = -825 and the high edge -822. At x = -823, y = ((0.5 / 3) + 0.5) * 255 = (2 / 3) * 255 = 170.0, byte 170. A floor to stored 100 gives -824 and y = ((-0.5 / 3) + 0.5) * 255 = 85.0. A second application gives 2 * -823 - 1024 = -2670, below -825, byte 0. No application leaves 100.5, above -822, byte 255. The fixture header in tests/background.rs states each of these and each recomputes.
- Inversion, MONOCHROME1 per PS3.3 C.7.6.3.1.2: 255 - 170 = 85. The placeholder 0.0 pre-applies to -1024, byte 0 normal and 255 inverted, so only the inverted corner row separates a mask applied after the LUT from a substituted sample. The shader returns opaque black after `present_display(lut_chain(stored))` (graph.rs:861 to 878), and the tier C post-pass writes `[0, 0, 0, 255]` after `raster_into` (ortho.rs:195 to 222). Both are after the inversion inside `lut_chain`, so an absent texel is byte 0 under invert on both.
- Exactly once through PreApplied: `upload_stored_present` writes `UploadContent::PreApplied { staged }` (graph.rs:3255 to 3260) and the slot uniform carries the identity rescale (graph.rs:2277 to 2282). The centre byte 170 rather than 0 pins a single application on the GPU, and the tier C chain applies it once through the `Presentation`.
- Casts: the diff adds no Rust `as`. The WGSL `i32(x0)`, `i32(y0)` and `i32(mapped.x)` act on values already checked non-negative and below `dims`, and the mask extent equals the stored extent on every slot path (create_gpu_slot at graph.rs:2316 to 2328, replace_stored at graph.rs:3464). The `usize::try_from(u32)` calls with `unwrap_or(0)` cannot fail on a 32 or 64 bit target. No rounding decision is added.

## 2. Shader and bind group layout

- Every pipeline that binds `source_layout` is the one stack pipeline (graph.rs:1957 to 1961) and every bind group built against it goes through `bind_source_group`, which now binds three entries (graph.rs:2380 to 2402). The volume and slab layouts are untouched. `byte_ties.rs` and `interpolation.rs` compile the same module with a compute entry and an automatic layout, so `presence_tex` is not in their interface.
- Every slot creation writes an all-present mask (`create_presence_mask`, graph.rs:5865), and `upload_stored` writes the all-present mask through `write_slot(.., None)`. Mutation M2 (all-absent default) turns 43 existing GPU tests red across colour, graph, graph_voi, modality_route, shared_target, slab, upload, view and the unit tests, so the existing suites are the regression for the stack path, as the pass 5 ruling requires.
- wgpu 30.0.1 checked from source: `TextureView::texture(&self) -> &Texture` exists (api/texture_view.rs:30). `Queue::write_texture(TexelCopyTextureInfo, &[u8], TexelCopyBufferLayout, Extent3d)` matches (api/queue.rs:253). `TexelCopyBufferLayout` has `offset`, `bytes_per_row: Option<u32>` and `rows_per_image: Option<u32>`, and its doc states `Queue::write_texture` does not need the 256 byte row alignment (wgpu-types-30.0.1/src/texture.rs:834 to 868), so the padding is legal and unnecessary. `R8Unorm` with `TEXTURE_BINDING | COPY_DST` read through a non-filterable `texture_2d<f32>` and `textureLoad` is valid on both backends.

## 3. Refuse, Mask and tier C

- Refuse keeps `PlaneIncomplete` on tiers A and B (`present_plane`, ortho.rs:76 to 100) and on tier C (`copy_plane_stored` inside `present_cpu_plane`). Tier C `present_plane` still refuses `TierCUnavailable` first. Mutations M9 and M10 confirm both are pinned.
- Mask does refuse an absent sample on one accepted route, see D-1.
- The tier C post-pass reads the raster's own `texel` mapping through `source_texel_at` (cpu.rs:1206) and gives the same bytes as the GPU on the fixture (both rows assert `expected(170)` and `expected(85)`), but the fixture cannot tell the raster's mapping from a copy-time index, see D-3.

## Findings

### D-1 Defect. `Background::Mask` refuses a plane whole on a Tabled route whose container excludes 0

- Source: ortho.rs:94 writes the placeholder 0.0, graph.rs:3302 to 3315 (`route_upload_decision`, `StoredRoute::Tabled`) range-checks every sample including the placeholder.
- Trigger: `register_stored(.., StoredRoute::Tabled { first: 100, count: 50 })`, which `check_container` accepts (voi.rs:291 to 303), then `show_ortho(.., plane with Present(120.0) centre and Absent corners, Background::Mask)`.
- Expected: the plane uploads and the corners draw byte 0. The `Background::Mask` doc (ortho.rs:528 to 534) says absent texels are uploaded, the pass 3 ruling says an absent sample draws background, and the plan's AC2 failure list names "a plane refused whole because a corner sample is outside the volume".
- Actual: reproduced on the adapter, `Err(Upload(SampleOutsideTable))`, the whole oblique refused.
- Consumers: any `show_ortho` caller on a Tabled viewport with `first > 0`. The F-203 worker registers PreApplied, so it does not reach it today.
- Smallest regression: one `gate gpu` row with the trigger above, asserting `Ok` and `expected(..)`. Fix shape: exclude masked texels from the range check, or write the route's own `first` as the placeholder on a Tabled route.

### D-2 Defect. The normal-window GPU row does not pin `set_voi` before `show_ortho`

- Source: tests/background.rs:277 registers with `params(&chain)`, the series pair, so the following `set_voi` is a no-op for `pre_apply`.
- Trigger: mutation M4 moves `set_voi` after `show_ortho`, mutation M4b deletes it.
- Expected: red. The Tests `fixture` row (plan line 1442) requires the order "so `pre_apply` reads the series pair and not the identity pair `stack_pass()` records (`canvas.rs:346-347`)".
- Actual: both mutations pass.
- Smallest regression: register with `params(&identity_chain())`, as the worker's `stack_pass()` does. Measured: with that registration the original order passes (M4c) and `set_voi` after `show_ortho` goes red (M4d).

### D-3 Defect. The tier C fixture cannot tell the raster's own mapping from a copy-time index

- Source: tests/background.rs:556 to 625 draws a 3 by 3 plane into a 3 by 3 canvas under `View::new()`, where source index and device index coincide.
- Trigger: mutation M7 replaces `raster.source_texel_at(..)` (ortho.rs:206) with `row * width + column`.
- Expected: red. The fixture row names "a copy-time substitution on tier C that ignores the raster's own mapping" as a wrong implementation it rejects.
- Actual: background.rs and cpu_plane.rs both pass.
- Smallest regression: the same tier C row under a non-identity mapping, for example a 6 by 6 canvas or a panned or flipped `View`, asserting the corner bytes at the device pixels the raster maps to each absent texel.

### D-4 Defect. Two prose sentences left false by the change

- docs/lld/volumes.md:347 still says "`RenderGraph::show_ortho` uploads one complete orthographic plane". Under `Background::Mask` it uploads a plane with absent texels. The diff rewrote the same claim at volumes.md:226 and left this one.
- examples/folder-viewer/src/more.html:385 passes `Background::Mask` to `present_cpu_plane` with `&axial`, a named plane, which the pass 6 ruling says passes `Background::Refuse`. The sentence at more.html:387 then gives the Mask behaviour as "the shader draws display byte 0 there after the LUT" in a sentence pair about tier C, where there is no shader and the background is the post-`raster_into` pass.
- Smallest fix: "uploads one orthographic plane" at volumes.md:347, `Background::Refuse` in the more.html snippet with an oblique named beside a Mask call, and a tier C clause naming the post-`raster_into` background.

### S-1 Smell. The all-present rewrite after a masked plane has no test

- Source: graph.rs:3495 to 3520, `write_slot(.., None)` rewrites the all-present mask.
- Trigger: mutation M8 skips the mask write when `mask` is `None`.
- Result: 0 failures across all 35 ignored suites. A masked oblique followed by `upload_stored` on the same viewport would keep the old absent texels and draw black squares in a stack image. That is a quietly wrong pixel. The doc comment at graph.rs:3200 and the LLD sentence "A non-orthographic upload binds an all-present mask" assert it with no test.
- Smallest regression: one `gate gpu` row, `show_ortho(Mask)` then `upload_stored` at the same extent, asserting the corner byte follows the window.

### S-2 Smell. The placeholder value and the Mask hand-off are pinned only in prose

- Source: ortho.rs:94. The plan (line 715) and the `Background::Mask` doc state the placeholder 0.0.
- Trigger: mutation M3 writes 5000.0 instead.
- Result: no host or GPU test goes red. The value is observable, because it decides the Tabled route's integral and range checks (D-1). No host test asserts what `present_plane(Tier::A, .., Background::Mask, ..)` hands the closure, although `oblique.rs` already has the closure pattern for Refuse.
- Smallest regression: a host row in ortho.rs or oblique.rs asserting the samples' bits and the `[255, 0, ..]` mask for a mixed plane under Mask.

### S-3 Smell. The tier C post-pass recomputes the inverse map per device pixel

- Source: ortho.rs:195 to 222 calls `source_texel_at` per pixel, which calls `index_map` (`View::canvas_to_index`) every time (cpu.rs:1213).
- Measured on this host, release build, 512 by 512 plane into a 1024 by 1024 canvas, `RasterQuality::Interacting`, mean of five draws: Refuse 36.4 ms, Mask 122.3 ms per draw, with one absent texel. The pass also runs when no texel is absent.
- Mechanism: every tier C oblique window step pays about 86 ms on top of the raster. Building the map once and skipping the pass when `present` has no 0 keeps the same bytes.

### Nitpicks

- N-1 graph.rs:838 to 840 and 857 to 859 add mask checks in the linear branches that only test the floor texel. No masked plane reaches them, because linear is refused on orthographic content (mutation M11 survives). If that refusal is ever lifted, the bilinear blend would mix placeholder neighbours into present edge pixels.
- N-2 The GpuSlot field doc (graph.rs:1229 to 1231) says the stand-in covers "the view's own extent", and the code uses the texture's extent. The mask failure maps to `RouteError::RangeOutside` (graph.rs:2327), a misleading name on an unreachable path.
- N-3 Every non-orthographic `upload_stored` now allocates and writes a padded all-present mask even when the slot's mask is already all-present. The cost is unmeasured here. A flag on the slot would skip it.

## Mutation table

| # | Mutation | File | Result |
|---|----------|------|--------|
| M1 | Mask applied before the LUT (stored replaced by 0.0 where absent, post-LUT check removed) | graph.rs | RED, 4 of 5 background GPU rows |
| M2 | All-absent mask for non-ortho uploads and slot creation | graph.rs | RED, 43 tests across the existing GPU suites |
| M3 | Placeholder 0.0 becomes 5000.0 | ortho.rs | SURVIVES, host and GPU (S-2) |
| M4 | `set_voi` moved after `show_ortho` in the normal row | background.rs | SURVIVES (D-2) |
| M4b | `set_voi` deleted from the normal row | background.rs | SURVIVES (D-2) |
| M4c | Normal row registered with the identity pair, original order | background.rs | passes, as it should |
| M4d | M4c plus `set_voi` after `show_ortho` | background.rs | RED, proves the D-2 fix discriminates |
| M5 | Nearest-branch post-LUT mask check removed | graph.rs | RED, inverted row and stale-rule row |
| M6 | Tier C post-pass skipped | ortho.rs | RED, tier C row |
| M7 | Tier C post-pass uses `row * width + column` instead of the raster's mapping | ortho.rs | SURVIVES (D-3) |
| M8 | `write_slot` skips the mask write for `None` | graph.rs | SURVIVES, 0 failures (S-1) |
| M9 | `present_plane` Refuse behaves as Mask | ortho.rs | RED, oblique.rs and ortho.rs |
| M10 | `present_cpu_plane` Refuse behaves as Mask | ortho.rs | RED, background.rs and cpu_plane.rs |
| M11 | Linear-branch mask checks removed | graph.rs | SURVIVES, expected, no masked plane reaches them (N-1) |

Every mutated file was restored with cp and compared with cmp against the saved original. Two temporary test files (the D-1 reproduction and the S-3 timing) were created and deleted. `git status --short` is empty and `git diff --quiet HEAD` exits 0.

## Mechanical updates, item 5

tests/ortho.rs, tests/oblique.rs and tests/cpu_plane.rs change only the import line, the added `Background::Refuse` argument and the closure arity `|_, _|` or `|samples, _|`. No assertion line changed in any of the three files.

## Prose checked, item 6

- docs/lld/viewport.md:278 to 301: true against graph.rs and ortho.rs. "The mask is not a second GPU upload" holds for the `uploads` counter and is a second `write_texture`, which the plan calls the same upload.
- docs/lld/volumes.md:226 to 244: true. volumes.md:347 is stale (D-4).
- docs/lld/feature-availability.md:36: true.
- examples/folder-viewer/src/more.html:382 to 387: D-4.
- README.md and use.html: no sentence touches the changed APIs. use.html:957 stays true.

## Not exercised

Tier B on a WebGL2 or GL adapter, the wasm32 runtime, and the worker consumers in ocelli-wasm, which are not in this slice.
