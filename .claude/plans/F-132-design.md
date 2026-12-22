# F-132, ONNX Runtime Web on WebGPU with GPU-resident tensors

**Status**: approved
**Epic ref**: E32.1
**Sprint**: S62
**Estimate**: 10w

## Normative source, transcribed

[HLD §32](../../docs/hld/26-differentiating-capabilities.md#32-prompted-segmentation-in-the-browser).

> ONNX Runtime Web on the WebGPU execution provider, with the model's input tensor bound to a GPU buffer the renderer already owns. **That bridge is the entire reason to do this inside the engine rather than beside it:** no decode, no CPU copy, no re-quantisation, and the model sees exactly the voxels the radiologist sees.
>
> **No pixel data leaves the browser.** That is a compliance argument as much as a performance one, and it is the argument server-side inference cannot make.

[HLD §31](../../docs/hld/26-differentiating-capabilities.md#31-the-compute-subsystem).

```text
- **Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.
- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.
```

## What the specification does not cover

The allocation assigns renderer-owned tensor binding and provider execution to
F-132, volume-texture-to-tensor conversion to F-133, prompt interactions to
F-134 and SEG export to F-135. Choose an internal worker API, same-origin
runtime assets, a stable exact ORT Web package pin and an independently
computed synthetic model for this provider acceptance. The pinned wgpu
browser backend exposes `Device::as_webgpu` and `Buffer::as_webgpu`. ORT Web
accepts a caller device and supports GPU input buffers and preallocated GPU
output buffers. Verify the chosen package's implementation on the equipped
browser. [ORT WebGPU I/O binding](https://onnxruntime.ai/docs/tutorials/web/ep-webgpu.html)
[ORT device option](https://onnxruntime.ai/docs/api/js/interfaces/InferenceSession.WebGpuExecutionProviderOption.html)

## Problem and reproducer

The private volume worker opens the renderer's WebGPU device. A caller with a
GPU storage buffer on that device has no inference session that can bind it
as an ONNX tensor. A representative probe takes a float32 tensor with unequal
axis lengths, writes distinct fixed values on the device, and uses ONNX Transpose followed by Add
with a literal per-element constant to make a layout or CPU substitute
observable. The probe should read back independent expected output inside
the worker and publish only assertions and adapter evidence.

## Scope, API and compatibility

Use ORT Web `1.30.0` (MIT) with its WebGPU entry point and same-release local
Asyncify runtime assets. The initial `1.31.1` pin was replaced after a
synthetic probe reproduced its upstream external-device tensor binding
regression. The previous stable release completed the same probe with the
renderer-supplied device and buffers.
[Upstream device-ID regression](https://github.com/microsoft/onnxruntime/issues/33642)
Keep invocation inside the private volume worker. Proposed
entry points are a Rust wasm-only bridge to borrow the active WebGPU device
and a prepared storage buffer from its renderer generation, and a worker-local
`runGpuInference({ model, input, output })` receiving generation-bound leases.
Each tensor descriptor includes the buffer, data type, fixed positive shape
and logical byte count. This first delivery admits dense contiguous float32
input and output with caller-provided numeric shapes. Lease checks cover usage,
size, generation and identity before ORT accepts the buffer. Use a model and
one input and output of explicitly matched names and shapes. Choose provider
WebGPU explicitly, bind the device, set `session.disable_cpu_ep_fallback` to
`1`, and supply both prepared buffers as GPU tensors. The equipped probe
also observes a GPU compute dispatch while running the model. Return a
completed output lease or a named refusal. Library integration
uses generation identity and known worker-owned inputs. Viewer prompting and
volume extraction belong to their allocated stories.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Private volume worker inference | Worker-local ORT session with Rust device and buffer leases | Same worker realm, Tier A, fixed input/output ABI and exact asset versions | GPU-resident output or refusal |
| Equipped integration probe | Built volume worker and actual wasm bridge | Allocate and initialize synthetic input on the renderer device, observe output inside worker | Literal score vector, actual GPU ownership, wrong-device and stale-generation refusal |
| Future volume preparation | The F-132 lease contract | F-133 owns texture layout conversion, levels and sample meaning | Storage buffer offered for inference |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Prepare | Live renderer generation, approved model and compatible buffers | One private request with retained storage | Reject invalid shape, size, usage, duplicated destination or unavailable tier before runtime execution |
| Run | Prepared request on its owning generation | Completion observes the output by the same request identity | Loss, failure or replacement invalidates completion and releases request resources safely |
| Run after replacement | Old input or destination lease | Named stale refusal before submission | Current renderer and new request remain usable |
| Repeat | Same live source and distinct output lease, or same output after settlement | Fresh completed result | Reject concurrently reusing an in-flight destination |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| GPU device and tensors | Rust renderer and worker-local lease table | Renderer generation plus request identity | Inference completes and the same generation accepts publication | Hold storage through completion or loss. ORT borrows caller-supplied buffers. Rust controls destruction. |
| Session | Worker-local ORT provider owner | Model bytes and renderer generation | Session validates model and binds the renderer device | Retire on replacement and release outstanding sessions when safe. A retry can acquire a fresh session. |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|------------------------------|------------------------|
| AC1 | Equipped Tier A runs the synthetic ONNX Transpose and Add model with renderer-owned GPU input and output | `gpu-tensor-provider` builds the release volume module and runs in approved Chrome on the Mac. Transpose `[2, 3]` input `[2, 4, 7, 11, 16, 22]` to shape `[3, 2]`, then add `[1, 3, 9, 27, 81, 243]`. Expect `[3, 14, 13, 43, 88, 265]`. | CPU execution, a second device, swapped or flattened tensor axes and a constant result | Feature browser |
| AC2 | Foreign GPU device, stale generation, invalid layout and occupied destination refuse, then valid retry completes | Same built browser selector through worker bridge and synthetic extra resources | Wrong ownership, overflow and delayed publication | Feature browser |
| AC3 | Tier B and C report provider unavailable | Real worker tier selection on approved Chrome and Rust admission tests | Silent CPU fallback or second-device selection | Feature browser and Rust |
| AC4 | Assets are served locally and tensor bytes remain with the private worker | Observe fetch routes, GPU handles, WASM declarations and main-thread worker messages during the integration probe | CDN dependency, CPU copies in production or raw tensor messages | Feature browser and release cross-target gates |

## Approach

Use the renderer's active device, `DeviceIdentity`, and the wasm volume worker's
private capability boundary. Validate the resource contract in Rust and transfer
only opaque GPU handles within that worker realm. The worker runtime binds the
live device and preallocated output through ORT. A numerical readback belongs
to the synthetic integration observer. Native code remains the owner of shared
render primitives and has a named unsupported provider response where relevant.

## Dependencies, write ownership and resources

F-125 is complete. The volume worker already depends on `ocelli-compute` and
`ocelli-render`. Own the inference-specific WASM module, worker-local runtime,
local build assets, pinned dependency and browser probe. F-139 shares README,
sprint ledgers and exclusive GPU/browser verification. Plan serial waves.

## Verification and evidence reuse

Check `ocelli-wasm` and the explicit built volume-worker path with typecheck and
applicable wasm suites. Run the named GPU inference browser proof with approved
Chrome `159.0.8154.113` on the equipped Apple Silicon Mac and observe the actual
provider, numerical vector and generation rejection. Rebuild on provider changes.
Consolidated `gate --sprint` and fresh candidate comparison qualify the final
staged union. The shipped pixel oracle covers existing rendering paths.

## Boundary and tier

- wasm-bindgen only in `ocelli-wasm`.
- GPU tensor handles live inside the private worker and pixel bytes stay on device during inference.
- Allocation is confined to request/session setup outside frame encoding.
- Safe wgpu accessors provide the browser handles.
- Tier A uses ONNX Runtime Web and the renderer's WebGPU device.
- Tier B reports inference unavailable.
- Tier C reports inference unavailable.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Unit | Shape, usage, lifetime and unsupported tier refusals | Rust bridge and worker provider tests |
| Browser | Literal inference output, actual provider, same-device resources and retirement | `examples/folder-viewer/tests/browser` |

## Parity surface covered

Appendix B has no ONNX execution-provider row. This story establishes the
HLD §32 provider path.

## Deviations

Existing D-07 and D-27 apply.

## LLD impact

`docs/lld/gpu-ownership.md`, `docs/lld/volumes.md` and
`docs/lld/feature-availability.md`.

## User-facing documentation impact

README documents the internal inference capability and the tier refusal. User
prompt workflows and their viewer catalogue entries belong to F-134.

## Open questions

None. S62 design approval includes the provider-only scope.
