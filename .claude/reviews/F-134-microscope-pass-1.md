# F-134 microscope review, pass 1

**Reviewed**: Staged tree `33dc9cdba4731d277b9be97fd361443f81431c72` on base `2f7cac9f2b8a2a996eebcb91f00e9eed4bb0f077`. The renderer, threshold shader, worker, provider and browser fixture blobs were `cc6b0ee3821ec44b34e1cb4bb04a6a5c817d95f9`, `fae3dc7f39b411eaf100dea26d079d4cdebd57f5`, `5eed0eebe4a27daf4545a11d7cc9778781022e3a`, `b6e2eeb41a360d62cf4578e742ffa217ffc0b714` and `7b9a94f7d3dfeb93519232fd32b52332523a9076`. Later working edits to the fixture are outside this pass.

**Author / reviewer**: Codex lead authored the product integration. Codex `f134_groundwork` authored catalogue groundwork and supplied a complementary receipt challenge. Codex `f141_impl` reviewed the staged product and catalogue without writing either.

**Result**: 4 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC1. Followed the fitted client coordinates into source column and row, through the acquired stack-to-spatial-z lookup, and into the model's eight prompt lanes. Decoded both literal ONNX weight tensors independently. The permuted stack geometry distinguishes spatial z from stack position. The tested x/y and corner order do not distinguish the intended ABI from the mutations in D1.
- AC2. Followed the resident atlas upload and pack, full-volume score buffer, the shader's seed or volume texture layers, and the final renderer binding. The prior browser receipt checked both occupied and excluded voxels and a neighboring slice. The permitted float comparison behavior in D2 exposes a separate range boundary.
- AC3. Traced generation, residency, enqueue-time device epoch, display revision, model cancellation identity, and attempt through waiting, preparation and publication. The fixture includes source release, replacement, supersession, leave-and-return while a newer prompt waits, GPU validation refusal with the old mask retained, lost pointer capture and retry. A physical device loss was not injected.
- AC4. Inspected both the worker check before model I/O and the receipt for the same Point action on WebGL2 and CPU. The pre-repair browser evidence reported no model reads or runtime fetches on either refusal. D3 limits the strength of the sealed backend claim.
- AC5. Inspected unchanged single-input inference and the ordinary orthographic overlay alongside the new two-input provider and prompted texture branch. The lead's pre-repair browser tests reused the F-132/F-133 provider and the new render method has the invalid-input hole in D4.

## Evidence

Review host macOS 27.0.1 arm64, Node 24.13.0 and Rust 1.97.1. Pre-repair browser measurements used Chrome 159.0.8154.113.

| Command or control | Source and input identity | Evidence stage | Exit and observation |
|--------------------|---------------------------|----------------|----------------------|
| Python standard-library decode and arithmetic | Both embedded ONNX coefficient arrays in fixture blob `7b9a94f7` | Executed during this pass | 0. The normalized, reversed and axis-swapped box each gave bias -17 and the same 18, 22 and 24 occupied voxels across the three slices. |
| Python binary32 threshold control and WGSL specification | Minimum and maximum positive subnormals, signed zeros, normals, infinities and NaN | Executed during this pass | 0. Simulated permitted flush-to-zero made the gate refuse `0x00000001` and `0x007fffff`. This models an allowed backend behavior. |
| Node masked backend predicate and complementary receipt normalization | Generic `WebKit WebGL` string and otherwise valid A/B receipts with no renderer or adapter observations | Executed during this pass | 0. The predicate accepted the generic WebGL string. The normalizer accepted both empty backend witnesses and assigned provider labels from their requested tiers. |
| `node --check` for worker and staged browser fixture, `git diff --cached --check` | Reviewed staged product | Executed during this pass | 0. Syntax and staged whitespace checks passed. |
| Registered workflow preflight and catalogue tests | Same staged tree, complementary offline evidence | Executed during this pass | 0. Preflight admitted 81 leaves and 61, 61 and 62 invocations for the three profiles. Nine Python and 46 Node checks passed. |
| Direct `prompted-segmentation.mjs --device` and `--cpu` | Canonical pre-repair release at `33dc9cdb`, ONNX SHA-256 `94d061c1d11438ff364f1f95ea6811178e0742bd0794fc2275fbf1f0cb8cff45` | Lead's pre-repair run | 0. A observed point, box and lifecycle behavior. B and C refused with zero model reads and runtime requests. Logs `/private/tmp/ocelli-s64-f134-{device,cpu}.log`. |
| Standing F-132 provider A/B/C and volume boundary tests | Lead's canonical pre-repair release assets from the same tree | Lead's pre-repair run | 0. A recorded same-device numerics and recovery. B and C refused. All 27 boundary cases passed. Logs `/private/tmp/ocelli-s64-f134-provider-{A,B,C}.log` and `/private/tmp/ocelli-s64-f134-boundary-test.log`. |

## Defects

### D1, AC1 fixture admits swapped axes and unsorted reverse corners

**Where**: `examples/folder-viewer/tests/browser/prompted-segmentation.mjs:38`, with successful gestures at lines 377 and 397.

**What**: Both models use `[2,-1,-1,-2,-1,-1,-2,-4]`. The point at `(2,2)` is unchanged by transposition. The reverse box from `(5,4)` to `(1,1)` still produces the same score for swapped x/y or unreordered endpoints. Such errors reproduce the expected grids in all three slices.

**Contract**: F-134 AC1 requires intended source voxels and the same inclusive corners in either drag direction. The acceptance evidence must reject row/column and corner-order defects.

**Evidence and regression**: Independently decoded the two model initializers and evaluated their dot products and masks on the literal signed geometry. Use an off-diagonal point and differently weighted axes and endpoints with distinct box lanes. Keep the permuted stack, verify the literal masks, and check that a swapped-coordinate or corner mutation fails.

### D2, allowed floating-point behavior loses finite positive scores

**Where**: `crates/ocelli-wasm/src/volume_prompt.wgsl:21`.

**What**: `value > 0.0` can compare a positive subnormal as zero on a conforming WebGPU backend. A model score whose output word is `0x00000001` then marks background, although it is positive and finite.

**Contract**: The F-134 plan and Use model signature state that positive finite scores mark foreground. WGSL allows subnormal comparison inputs to flush to zero. [WGSL floating-point evaluation and accuracy](https://www.w3.org/TR/WGSL/#floating-point-evaluation)

**Evidence and regression**: The binary32 control isolated the two tested subnormal endpoints from signed zeros, normals, infinities and NaN. Read the untyped score storage words as `u32` and compare the bit range `0 < bits < 0x7f800000`. A direct shader case can supply literal words and check which pixels become foreground. The equipped Mac was not used to reproduce flush-to-zero in this pass.

### D3, the sealed Tier B claim can lack a physical renderer witness

**Where**: `examples/folder-viewer/tests/browser/prompted-segmentation.mjs:52`, `:357` and `:487`.

**What**: If `WEBGL_debug_renderer_info` is unavailable, the producer records masked `context.RENDERER`. The negative substring filter accepts a generic `WebKit WebGL` identity as physical Tier B. The raw receipt carries no backend observation and its normalizer derives `webgl2` from the requested tier, so a receipt missing the renderer still qualifies.

**Contract**: F-134 AC4 and equipped evidence must observe the named backend and refusal through Images. The established `slab.mjs:584` path records an unmasked renderer for the physical WebGL2 case.

**Evidence and regression**: The Node predicate accepted the generic renderer. Independent normalization accepted both A and B records without adapter or renderer fields. Require measured backend observations in the raw receipt, reject generic or software renderer names for physical B, and refuse an otherwise valid witness with its backend observation removed.

### D4, the public renderer helper admits incompatible multisampled input

**Where**: `crates/ocelli-render/src/graph.rs:6552`, with the single-sampled bind layout at `:2684`.

**What**: A one-layer, four-sample RGBA8 texture with `RENDER_ATTACHMENT | TEXTURE_BINDING` meets the helper's current checks and reaches `create_bind_group`. The labelmap layout is single-sampled, so resource validation fails instead of the helper returning `GraphError::OrthoOverlayUnavailable`. The F-134 Wasm caller always creates one-sample textures. The affected path is the new public renderer method called with incompatible native input.

**Contract**: The public preparation method declares an error for incompatible textures, and failed preparation must report refusal before publication.

**Evidence and regression**: Inspected the exact wgpu 30 bind check for `multisampled != (view.samples != 1)` and the local single-sampled layout. An input with `sample_count != 1` should refuse before creating the view or bind group. The public-helper GPU case was not executed during this pass.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The prior prototype's queued-revision, missing GPU validation check and pointer-capture defects had product corrections at the reviewed index. The browser includes targeted controls for each. Source and prompt leases are checked against the renderer device and their held residency. The worker checks current state again after the provider and threshold settle. The graph discards the overlay on release and source replacement and keeps ordinary overlays separate. Prompt preparation adds no render-loop allocation. The local model only travels to the volume worker for the requested operation, no model is bundled, and the volume and mask remain on the renderer device. README, Use and More describe the local Tier A route and leave SEG provenance to F-135. The workflow catalogue, bind recipes and scope registration compose at preflight.

## Limitations and handoff

This pass launched no browser and used no GPU. The lead supplied the earlier release receipts, which apply only to the reviewed pre-repair tree. A physical device-loss injection, the public invalid multisample call, cross-host validation and the amended release workload remain unmeasured. The next independent pass should review the repaired index. Browser and GPU execution remain paused at the operator's direction.
