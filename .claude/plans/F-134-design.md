# F-134, point and box prompts with 3D propagation

**Status**: approved
**Epic ref**: E32.3
**Sprint**: S64
**Estimate**: 8w

## Normative source, transcribed

[HLD section 32](../../docs/hld/26-differentiating-capabilities.md#32-prompted-segmentation-in-the-browser).

> Prompts: point, box, and propagation through the third dimension.
>
> Output lands in a labelmap texture and serialises to DICOM SEG carrying model identity, version, the prompt itself, and operator.
>
> **No pixel data leaves the browser.** That is a compliance argument as much as a performance one, and it is the argument server-side inference cannot make.

The sprint plan places prompt controls in Segmentation and selected annotation
editing in Annotations. The allocation assigns SEG provenance export to F-135.

## What the specification does not cover

The HLD leaves the shipped model, distribution route, tensor signature and
propagation algorithm open. F-132 currently binds one fixed-shape float32 input
and output. F-133 prepares an x-fastest resident volume box on the same device.
S64 uses a compatible local ONNX model selected by the user. The worker
loads weights and its existing runtime when the user runs a prompt. Neither
the package nor the wasm binary embeds a checkpoint or model download.

## Problem and reproducer

On Tier A, open a fitted local volume and enter Segmentation. The current
region and brush controls work independently of the model provider. The
viewer has no point or box command that runs the model and applies its
propagated labelmap.

## Scope, API and compatibility

Start on the Acquired plane of a local MPR volume. Convert the fitted pointer
to a zero-based pixel column and row through the existing viewer mapping.
Resolve the acquired stack index to the spatial z index on the worker. A
reverse box drag yields the same inclusive corners as a forward drag.

The single-file ONNX model has two float32 inputs named `samples` and
`prompt` and one float32 output named `scores`. The dense source and score
shape is `[1, 1, depth, height, width]` for the current level-zero volume.
Fixed dimensions must match and symbolic spatial dimensions use the
checked volume extents. The second input is `[1, 8]` in the order
`[kind, x0, y0, z0, x1, y1, z1, propagate]`. Kind is 0 for a point and 1
for a box. A point repeats its corner. The last lane is 1 for propagation
and 0 for the seed slice only. Positive finite scores mark foreground.
The cover-one-slice path restricts publication to the seed slice. The
propagation path publishes the model's 3D output. Model files are capped
at 128 MiB. The worker refuses incompatible signatures, oversized
volumes, unsupported operators and unresolved source identities.

Use this contract for compatible models. A model with a different
signature needs an adapter. Send only prompt metadata and the locally
selected model file through the page/worker wire. Keep the source tensor,
scores and labelmap on the renderer device.

## Consumer and provider map

| Consumer | Provider | Policy and output |
|----------|----------|-------------------|
| Segmentation controls | Existing viewport geometry and selection state | Point and box in the current volume, or a named refusal |
| Volume worker | F-133 resident atlas and F-132 WebGPU inference | Model execution on the renderer device |
| Labelmap presentation | Existing segmentation renderer | Publish only the current operation's mask |
| Annotations | Existing editing controls | Existing selection and editing semantics |

## State transitions and invariants

A request carries the viewport generation, residency, plane, model revision
and an operation identity. Device loss, source replacement or a newer request
invalidates work in flight before its candidate mask can become visible.
Refusal preserves any prior valid mask and allows a retry.

## Ownership, commit and recovery

The worker owns the runtime session, tensor leases and candidate mask.
Publication commits only after the required GPU work and identity checks
succeed. The browser passes metadata for the prompt. Tier B and Tier C refuse
at the same entry point.

## Numbered acceptance inventory

| ID | Expected behavior | Evidence and wrong implementation rejected |
|----|-------------------|---------------------------------------------|
| AC1 | A point and reverse-drag box target the intended volume voxels | Equipped viewer case on asymmetric synthetic geometry rejects axis and origin mistakes |
| AC2 | The selected model interprets the prompt and propagates a mask through neighboring slices | Real worker and rendered output with independently known occupied and excluded voxels, including a neighboring slice |
| AC3 | Release, replacement and supersession refuse deferred results and subsequent current work succeeds | Actual browser lifecycle control rejects stale publication |
| AC4 | Tier B and Tier C refuse through the same viewer action | Approved browser case rejects hidden CPU execution |
| AC5 | Existing inference and segmentation consumers still work | Standing provider and viewer tests |

## Approach

Reuse the viewport geometry, host identity and orthographic overlay
pipeline. The compute path consumes the same atlas stamps the renderer owns,
admitting needed level-zero cells through the existing upload path before
using F-133. Bind the small prompt tensor on the existing device alongside
the source. Threshold the scores on GPU into an RGBA8 labelmap texture array.
The renderer selects the corresponding acquired slice layer from prepared
bindings. Keep the old mask until publication succeeds. Use signed synthetic
slices and a literal ONNX fixture to demonstrate the full public workflow.
The viewer exposes model compatibility and failure by name.

## Dependencies, write ownership and resources

F-133 is complete. Product writes include Segmentation controls, the private
worker and necessary Rust GPU or volume binding, browser tests and capability
documentation. The equipped GPU and sprint ledgers require serial waves.

## Verification and evidence reuse

Use the equipped Mac and approved Chrome 159.0.8154.113 for release wasm
tests. Test the generated model/worker boundary and named Tier A/B/C paths.
Test the current source after stale operations. Record the exact model and
candidate artifact identity.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only if needed
- Pixels across the boundary: no
- Render-loop allocation: none, prepare on demand
- unsafe: none
- Tier A: WebGPU prompting
- Tiers B and C: explicit unavailable

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | DICOM PS3.3 C.7.6.2.1.1 source geometry and independently known propagated mask | Equipped browser |
| Regression | Prompt generation, source and lifecycle | Actual worker and viewer |

## Parity surface covered

Segmentation tool classes and labelmap representations.

## Deviations

Existing D-07 and D-27 apply.

## LLD impact

Volumes, GPU ownership and feature availability.

## User-facing documentation impact

README, Use and More describe the verified model route and prompt controls.

## Open questions

Resolved. In the S64 design round the operator chose compatible local ONNX
models with a separate first-use loader. S64 does not distribute model weights.
