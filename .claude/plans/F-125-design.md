# F-125, Compute dispatch and buffer pools

**Status**: approved
**Epic ref**: E31.1
**Sprint**: S56
**Estimate**: 10w

## Normative source, transcribed

HLD section 31, `docs/hld/26-differentiating-capabilities.md`.

```text
// ocelli-compute/src/lib.rs
pub trait Kernel {
    fn tier(&self) -> Tier; // A = WebGPU only, B = has fallback
    fn workgroup(&self, caps: &Caps) -> [u32; 3];
    fn dispatch(&self, ctx: &mut ComputeCtx) -> Result<(), ComputeError>;
}

- **Shares the renderer's device.** ocelli-compute never creates a wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot share textures, which would defeat the entire point.

- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.

- **Workgroup sizes come from \`Caps\`**, never hardcoded. A hardcoded 256 is a portability bug waiting for a device that reports less.

- **Buffer pools by size class**, no per-dispatch allocation — the same discipline as §20.

- **Results stay resident on the GPU** wherever the consumer is the renderer. A segmentation mask should never round-trip through JavaScript to be drawn.
```

## What the specification does not cover

The story defines how to reserve scratch capacity, retire it on submission
completion, validate dispatch against device limits and recover after loss.
F-125 leaves algorithm selection and product wiring to the kernel stories
that depend on it. The existing Rust trait stays the command contract.

## Problem and reproducer

The base `1d2ddc7c` contains a borrowed encoder and a Kernel trait. It has
neither an entry point that enforces tier and workgroup limits nor a pool
that owns reusable scratch buffers. The existing crate test covers typed
errors and the borrow contract. It cannot encode or read a computed result.

## Scope, API and compatibility

Keep `Kernel` and `ComputeCtx::new` compatible. Add
`dispatch_route(caps: &Caps, required: Tier, has_fallback: bool)` returning
GPU or caller fallback, or the existing Unavailable error. The caller owns
the fallback and may select it before opening a GPU context. `ComputeCtx::dispatch`
checks GPU eligibility and validates all three axes and their product
against the borrowed device's actual enabled limits before calling a kernel.
The kernel's picker receives the resolved Caps. `ComputeCtx::workgroup_1d`
also lets a kernel bound a preferred width by actual limits.

`BufferPool::new(gpu, frames, classes, budget)` reserves equal banks of
storage and copy buffers. Class floors are 4 bytes and class sizes round
up to powers of two. Validate count, checked byte totals and enabled
storage and buffer limits before allocation. Reject invalid and duplicate
classes. The caller sets the total byte budget. `begin_frame` borrows
the pool, obtains one free bank and owns an encoder on the renderer's
device. `ComputeFrame::context` provides a scoped ComputeCtx with optional
scratch storage. `scratch(bytes)` takes the smallest available class that
fits. A slot used for one dispatch stays reserved for that whole frame.
Scratch contents are unspecified at entry. Consumers initialize the exact
logical region they read and bind that region rather than the full class.

`ComputeFrame::finish` returns the command buffer to the frame owner.
Use the pinned encoder's deferred completion callback. No compute API
submits to the queue. A caller can record rendering through the same
encoder or include the finished buffer in its one frame submission.
Frame construction is bounded and GPU buffers are created at reservation.
No new script, wire, viewer, image-processing or publication entry point.
The first product algorithm is F-126.

## Consumer and provider map

| Consumer | Provider | Policy | Observable output |
|---|---|---|---|
| Kernel caller | dispatch_route | Explicit fallback, Tier A GPU only | GPU, fallback or named refusal |
| Rust encoder caller | ComputeCtx::dispatch | Resolved capabilities and enabled device limits | Records only an eligible kernel |
| Frame owner | BufferPool and ComputeFrame | One bank per outstanding frame | Bounded scratch or typed refusal |
| Renderer | Shared encoder and queue | One submission after encoding | GPU result available to downstream commands |

## State transitions and invariants

| Entry or state | Input | Result | Refusal and preservation |
|---|---|---|---|
| Reserved pool | Begin a frame | Reuses one available bank | Busy when all are outstanding |
| Recording | Scratch request | Smallest available class, reserved through finish | Zero or exhausted request does not consume a slot |
| Finished | Submit | Bank stays reserved until this command buffer completes | An older callback cannot free an active newer bank |
| Recording or finished | Drop before submit | Releases reservation through normal drop or the deferred callback guard | No retired bank leak |
| Live device | Loss | Current operations refuse once loss is observed | Outstanding storage belongs to that device |
| Recovered device | Recreate pool | New reservation beside the new device | No old sample data can be used on the new device |

## Ownership, commit and recovery

The pool borrows GpuContext. A mutable device recovery requires the pool to
leave scope. Each reservation owns its buffer and an atomic completion flag
allocated when the pool is created. The callback guard clears only its own
bank. Dropping a finished command buffer drops the guard. Buffers exposed
through the scope are for encoding that frame. Callers must keep external
binding objects and raw buffer clones within the same use interval.
No handle or pointer crosses a language boundary.

## Numbered acceptance inventory

| ID | Trigger and result | Test | Wrong behavior rejected | Evidence |
|---|---|---|---|---|
| AC1 | Tier A compute, Tier B and CPU selection with or without fallback | Native route matrix | Dispatching on downlevel or silently substituting results | Unit |
| AC2 | Zero, axis and invocation limits refuse before kernel encode | Boundary table and real device | Checking axes without aggregate or allowing a zero dimension | Unit and equipped |
| AC3 | Reserve capacity, choose best size class and report pressure | Unit arithmetic and on-device scratch observations | Lazy growth, capacity wrap or sharing an outstanding bank | Unit and equipped |
| AC4 | Compute two distinguishable results through the renderer-owned context and read them after the caller submits | Native WGSL and readback in one submission | Compute submits itself or uses unrelated device resources | Equipped Mac |
| AC5 | Dropping a pending command buffer returns its bank and submitted work remains reserved until completion | Device tests with explicit callback progress | Early buffer reuse or permanent cancellation leak | Equipped Mac |
| AC6 | Loss refuses further work and fresh context can reserve and dispatch again | Notify actual destruction, keep existing renderer recovery test plus new pool | Reusing a lost device's buffers | Equipped Mac |
| AC7 | The crate still builds for wasm | `cargo check -p ocelli-compute --target wasm32-unknown-unknown` | Introducing a native-only runtime dependency | Integrated |

## Approach

Keep eligibility in the existing renderer Caps predicate. Keep the pool
and encoder ownership in `ocelli-compute`. Add the equipped test to the
standing GPU gate. Use hand-computed integer test vectors without image
or geometry arithmetic, preserving the corpus and comparison tolerances.

## Dependencies, write ownership and resources

F-008 is complete. One serial story on the canonical branch. The compute
crate, GPU gate, GPU ownership LLD and sprint records are the write set.
Run physical tests serially on the equipped Mac.

## Verification and evidence reuse

Run the crate's native test, clippy, wasm32 check and single-threaded
equipped test. Then run the feature floor and corpus on the final staged
story. The sprint reruns all gates on this Mac with approved Chrome
159.0.8154.108 and a fresh candidate comparison. Native device destruction
is observable. Recoverable loss injection remains the existing renderer
test mechanism. Keep those observations distinct.

## Boundary and tier

- wasm-bindgen stays untouched.
- Pixels across the boundary: no.
- GPU buffers are preallocated at reservation.
- unsafe: none.
- Tier A: compute with checked admission.
- Tier B: caller fallback or named unavailable.
- Tier C: caller fallback or named unavailable with no GPU allocation.

## Tests

| Category | Purpose | Location |
|---|---|---|
| Unit | Admission, arithmetic and tier routing | ocelli-compute |
| Equipped | GPU arithmetic on synthetic integer vectors, reuse, cancellation and loss | ocelli-compute integration test |
| Compile | Existing borrow contract and cross-target build | compile-fail tests and wasm32 build |

## Parity surface covered

No incumbent viewer row is claimed. No user-facing algorithm is added.

## Deviations

Existing D-04, D-07, D-10, D-27 and D-33 apply. None added.

## LLD impact

Update `docs/lld/gpu-ownership.md`.

## User-facing documentation impact

No viewer control or package export changes. README and viewer guides
remain current.

## Open questions

None. The story's declared dependencies and device ownership determine the
scope. Tier-specific algorithms are tracked in later stories.
