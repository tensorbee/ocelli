# F-134 microscope review, pass 2

**Reviewed**: Base `2f7cac9f2b8a2a996eebcb91f00e9eed4bb0f077`, pass-1 index `33dc9cdba4731d277b9be97fd361443f81431c72` and the following working repairs. Product blobs were computed from the files on disk. The three repairs were unstaged when reviewed.

| Product file | Reviewed blob |
|--------------|---------------|
| `crates/ocelli-render/src/graph.rs` | `6d70f1b12d75a04e2d04542cb99ff42b90686e48` |
| `crates/ocelli-wasm/src/volume_prompt.wgsl` | `338dd3ad066ce46afbf59839fa3b11995440abf1` |
| `examples/folder-viewer/tests/browser/prompted-segmentation.mjs` | `3f04178f7234fc27d7e063042b59406b306da6c8` |

**Author / reviewer**: Codex lead authored the repairs. Independent Codex `f141_impl` reviewed and ran the controls below.

**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC1. Decoded the actual coefficient records from both model literals and reconstructed the positive-score masks independently. Correct point and box inputs produce the browser fixture's literal grids. Seven mutations alter those grids, including transposing either prompt, keeping the reverse box corners unsorted, swapping one endpoint axis, and substituting the stack position for spatial z. The two fixtures retain fixed and symbolic spatial metadata respectively.
- AC2. Traced the same WebGPU storage buffer into the shader's unsigned input. The comparison classifies the binary32 words without evaluating a float. Tested both positive subnormal endpoints, signed zeros, smallest normal, typical and maximum positive normal values, negative subnormal, both infinities and NaNs. The shader validated offline with Naga.
- AC4. Traced the module's worker instrumentation from the actual adapter and unmasked WebGL renderer records into the receipt and the normalizer. The renderer field cannot fall back to the masked `RENDERER` value. The normalizer challenges the raw witness before assigning the provider in the workflow result.
- AC5. Reviewed the new renderer guard against its single-sampled bind layout and the existing one-sample allocation in `prepare_prompt_labelmap`. The method returns without creating views or bind groups when the sample count differs from one.

## Evidence

Executed on macOS 27.0.1 arm64, with Node 24.13.0 and Rust 1.97.1. No browser or GPU process was launched for this pass.

| Command or control | Source and input | Evidence stage | Exit and observation |
|--------------------|------------------|----------------|----------------------|
| Python standard-library ONNX initializer decode and mask arithmetic | Working fixture blob above. Fixed model SHA-256 `50f46ac66531aa481abee7605f5b4d3353ebc4ce2ed1e0e1a049ea3e6370b1cc`. Symbolic model SHA-256 `274a8c9faf54207cc41c61e837056c40adcddd8af082ad0c2abb2c20fb866b8d` | Executed in pass 2 | 0. Both literal masks match. All seven coordinate mutations give different masks in each model. |
| Python binary32 threshold control and standalone Naga parse and validation | Working WGSL blob above, with positive and negative IEEE boundary words | Executed in pass 2 | 0. Twelve classifications match finite positive values and Naga validates the actual shader. |
| Node import and invocation of the workflow normalizer | Working fixture blob above and synthetic A, B and C receipt records | Executed in pass 2 | 0. Admitted all three correct records and refused ten missing, masked, fallback, software or contradictory witnesses. |
| `node --check` for the browser driver and `git diff --check` and `git diff --cached --check` | Repaired driver and working and staged diffs | Executed in pass 2 | 0. |
| Canonical viewer A/B/C, standing provider A/B/C and 27 boundary cases | Pre-repair tree `33dc9cdba4731d277b9be97fd361443f81431c72` | Lead's prior evidence referenced in pass 1 | 0. The recorded browser results apply to the pre-repair build. |

## Defects

None open in the bounded product review.

- Pass 1 D1 closed. Both models use different weights for axes and endpoints, the point is off the diagonal, and the reverse rectangle has distinct x and y endpoint values.
- Pass 1 D2 closed. `array<u32>` reads the same four-byte storage words and `0 < bits < 0x7f800000` preserves positive subnormals while excluding nonfinite and nonpositive values.
- Pass 1 D3 closed. The producing browser driver requires an observed backend. The normalizer rejects an absent or generic renderer witness and checks WebGPU fallback status and identity separately.
- Pass 1 D4 closed. Incompatible multisample texture input returns `GraphError::OrthoOverlayUnavailable` before device bind creation.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The repairs leave the approved tensor ABI, model file cap, source identity, worker lifecycle and GPU mask ownership as described in the plan, README, Use and More. The reviewed repairs change the test's ability to discriminate wrong geometry and missing backend evidence, the shader's classification at the binary32 range boundary, and the native renderer's incompatible-input refusal.

## Limitations and handoff

Browser acceptance for the repaired release and its equipped workflow receipts is pending while test browser execution remains paused at the operator's direction. The offline controls validate arithmetic and evidence rejection but cannot establish that the repaired release renders or that the browser exposes the expected physical adapter fields. A physical device-loss injection and a direct invalid multisample GPU call were not exercised. The lead owns staged verification and any later release evidence.
