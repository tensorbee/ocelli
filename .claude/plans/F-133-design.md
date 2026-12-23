# F-133, zero-copy bridge from volume textures to model input

**Status**: approved
**Epic ref**: E32.2
**Sprint**: S63
**Estimate**: 8w

## Normative source, transcribed

From `docs/hld/26-differentiating-capabilities.md` sections 31 and 32:

```text
**Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.
```
>
> **Workgroup sizes come from \`Caps\`**, never hardcoded. A hardcoded 256 is a portability bug waiting for a device that reports less.
>
> **Buffer pools by size class**, no per-dispatch allocation

> ONNX Runtime Web on the WebGPU execution provider, with the model's input tensor bound to a GPU buffer the renderer already owns. **That bridge is the entire reason to do this inside the engine rather than beside it:** no decode, no CPU copy, no re-quantisation, and the model sees exactly the voxels the radiologist sees.
>
> **No pixel data leaves the browser.** That is a compliance argument as much as a performance one, and it is the argument server-side inference cannot make.

## What the specification does not cover

Use a level-zero scalar volume held by the invoking worker viewport. Prepare
a bounded contiguous voxel box in XYZ coordinates into a float32 tensor of
shape [1, 1, depth, height, width], with x contiguous. The caller can request
the whole volume within binding and residency limits. Use the agreed modality
rescale once and retain exact level-zero voxel placement. Do not perform display
windowing, interpolation or model-specific preprocessing. A missing atlas cell
refuses before submission, leaving residency and inference unmodified. This
entry point does not bring a brick across from CPU storage to satisfy a request.

## Problem and reproducer

On S62 the private worker can create a blank lease and run an ONNX model on it.
No path takes a resident texture from the same renderer and populates that
input. F-132's observable GPU result is currently obtained using an input the
browser proof explicitly seeds.

## Scope, API and compatibility

Add a private volume-worker prepare entry point with viewport, generation,
source residency, XYZ origin and extent. Expose the existing tensor lease
shape and byte length. Reuse F-132's provider, user-facing status behavior and
device/generation guards. F-134 owns interactive prompting.

## Consumer and provider map

| Consumer / entry point | Provider | Context | Observation |
|---|---|---|---|
| Private volume worker | Held residency and current render graph | Level zero, intended time, available atlas coverage | Shape and valid lease or classified refusal |
| Atlas pack | Render graph atlas cell origin, texture and true extent | Format-specific scalar texel load | X-fastest modality float32 values |
| ONNX provider | Existing worker-local GPU lease | Matching generation and device identity | GPU-resident output |

## State transitions and invariants

| Start | Input | Result | Refusal and preserved state |
|---|---|---|---|
| Live viewport and atlas | Valid current box | Producer submits the tensor write before inference on the same queue | Invalid box, absent cells or unsupported tier does not publish a lease |
| Replaced viewport or device | Stale request or prepared lease | Worker and device lifetime checks refuse | Current viewport and buffers undisturbed |
| Live source | Identical request | Fresh snapshot lease, each buffer has its own owner | No mutation of previous snapshot |

## Ownership, commit and recovery

The source volume belongs to the viewport and graph. Atlas cells must be
resolved under the same graph borrow as command encoding and submission.
The input buffer belongs to the existing tensor lease. Command queue order
protects atlas reads from later writes and guarantees ONNX sees materialized
values. Recovery creates new device-owned leases through existing guards.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|---|---|---|---|---|
| AC1 | Nonzero origin and asymmetric box cross atlas brick edges | Literal per-voxel values in a GPU readback test, including partial edge and signed or float values | Atlas/volume origin confusion, x/z swap, padded extent | GPU |
| AC2 | Nonidentity modality rescale is applied once | Known negative and positive scalar values, literal expected outputs | VOI or missing/double rescale | GPU |
| AC3 | Missing cell, box outside extent, wrong residency or stale generation refuses | Controls followed by a valid retry through the worker | Hidden CPU staging or generation leak | Browser |
| AC4 | Private worker packs a renderer volume and passes it to real ONNX on the same device | Built volume-worker and existing GPU provider browser case on the native-equipped Mac Chrome WebGPU host, checking literal output | CPU feeder or standalone device | Browser |
| AC5 | Tiers B and C explicitly report unavailable | Same worker entry point in forced-tier browser controls | Silent CPU bridge | Browser |

## Approach

Resolve the held residency, grid, modality transform and time from the existing
volume session. Validate box bounds and all intersecting atlas cells before
publication. Use format-specific texture loads from the renderer atlas and
write float32 values to the F-132 storage buffer. Batch box packing in one
compute submission. Bind per-request cell metadata once and avoid per-dispatch
buffer allocation. Reuse existing binding size, copy alignment and generation
rules. Keep the worker export private.

## Dependencies, write ownership and resources

F-132 is done. The compute and render GPU modules, volume worker, wasm volume
residency and inference boundary, and browser GPU suite are the write set.
The equipped browser GPU is exclusive. Shared sprint ledgers remain serial.

## Verification and evidence reuse

Run the Rust check, focused GPU and wasm boundary suites, lint and typecheck.
Use the named GPU tensor provider browser proof through the generated
volume-worker and compare against synthetic literal outputs. Readback happens
only in acceptance. Verify the final staged tree using the sprint profile.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only
- Pixels across the boundary: no
- Render-loop allocation: none, preparation occurs on demand
- unsafe: none
- Tier A: GPU volume packing and inference
- Tiers B and C: explicitly unavailable

## Parity surface

Section B's segmentation representations and tools gain a model input
provider. Prompt editing, mask drawing and segmentation persistence remain
outside this story.

## Tests

| Kind | Required control |
|------|------------------|
| Regression | GPU pack fixture across brick boundaries and the built private-worker ONNX browser case. |

## LLD impact

`docs/lld/volumes.md`, `docs/lld/gpu-ownership.md` and `docs/lld/feature-availability.md` describe the atlas, ownership, bindings and tier support.

## User-facing documentation impact

Update renderer volume and GPU ownership LLD plus the README description of
prompted segmentation prerequisites. The More capability matrix distinguishes the completed engine capability
from the pending viewer workflow. The Use book has no prompt instructions.

## Open questions

None.
