# F-133 review, pass 1

**Reviewed**: Staged tree `d29bc5368edef3f601fcb3a44ab8aa5e0efb12f9` over
`8d46b46cf6262e9dfbe97d13559a7992fea4e53a` on `sprint/s63`. The index and
working files matched the pinned source before this review record was written.
**Author / reviewer**: Codex sprint lead / independent Codex subagent f133_review.
**Result**: 0 defects, 0 smells, 0 nitpicks on the reviewed tree.

## Acceptance challenged

AC1 and AC2. Independently decoded the staged ONNX fixture as IR 8, opset
13, with a single float32 Add of 8 and input and output shape
`[1,1,3,2,2]`. For the first row of the requested box the two source
voxels, at X 63 and 64, are -7 and -6. The modality affine (2.5 SV - 31)
and the model yield -40.5 and -38. The independent calculation reproduced
all twelve browser literals in X-fastest order and both native references
from the reverse-ordered atlas cells. The native control with the shader
slope omitted failed the readback equality.
[DICOM PS3.3 C.11.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.html).

AC3 and AC4. A peer viewport retains and binds the same residency after
the original viewport releases its hold without a generation change.
The former holder must refuse both preparation and a previously packed
lease. The peer can still prepare its own input. The prepared lease's
actual wgpu buffer reaches the existing ONNX provider on the renderer's
device. The standing browser probe counts two dispatches and submissions
for two preparations, sees distinct leases, and checks that there are no
uploads, staging copies or direct CPU writes to the tensor buffers.
It also checks numerical ONNX output and the F-132 replacement-device path.

AC5. The Tier B and Tier C browser cases invoke the same worker entry
point, observe the named unavailable refusal, and see no ONNX runtime load.

## Evidence

| Command / selected cases | Source and input identity | Execution | Exit and observation |
|---|---|---|---|
| Compare the index to its pinned tree, check working diff and staged whitespace, and run `node --check` on the worker and both changed browser fixtures | Pinned staged tree, three JavaScript modules | Reviewer, macOS arm64 and Node 24.13.0 | Exit 0 for the chained checks |
| Python protobuf decode and independent reference calculation from `git show :<file>` | Staged browser Add fixture and native R32Float control | Reviewer, current pass | Exit 0. All 12 browser and 16 native values agree with the fixture literals |
| Native `volume_tensor_packs_split_float_bricks_in_voxel_order`, explicitly selected with `--ignored` | Pinned staged tree, reversed R32Float atlas and 33-byte destination for a 32-byte logical tensor | Sprint lead's current `/private/tmp/ocelli-s63-f133-gpu.log` on physical Tier A | One case passed, zero ignored. Both successive packs read back correctly |
| Native GPU test on isolated prototype and mutations | Pre-repair whole-buffer binding, logical-prefix repair, and separate shader rescale mutation | Sprint lead's `*-prototype-tail-red.log`, `*-prototype-tail-green.log` and `*-mutation-rescale.log` under `/private/tmp/ocelli-s63-f133` log prefix | Whole binding exits 101 on the unaligned 33-byte size. Prefix repair passes. Missing slope exits 101 on value equality |
| `node examples/folder-viewer/tests/browser/gpu-tensor-provider.mjs A`, then B and C | Pinned staged tree with built release wasm and a signed synthetic DICOM volume | Sprint lead's current `/private/tmp/ocelli-s63-f133-browser-{A,B,C}.log`, Chrome 159.0.8154.113 | Tier A reports `atlas:true`, `numeric:true`, `recovered:true` and `newDevices:0`. Tiers B and C report `refused:true` |
| Same browser proof on isolated pre-repair and repaired prototypes | Shared hold release, following the frame drain and peer bind | Sprint lead's `/private/tmp/ocelli-s63-f133-prototype-peer-confirm.log` and `/private/tmp/ocelli-s63-f133-prototype-browser-{A,B,C}.log` | Pre-repair exits 1 by accepting the released lease. Repaired Tier A passes the atlas case. Tier B and C refuse |

## Defects

None remain in the reviewed tree. The two prototype findings are closed.

- The viewport's last residency ID alone allowed stale access after hold
  release. The volume worker preserves that ID when it removes a hold.
  `crates/ocelli-wasm/src/volume/inference.rs:20` now requires the actual
  residency and the requesting viewport's hold. Both preparation and lease
  validation use this lookup. The two-viewport browser control verifies
  refusal for the released viewport and success for the peer.
- The prototype used the entire destination allocation as a storage
  binding. wgpu 30.0.1 rejects an effective storage range of 33 bytes.
  `crates/ocelli-compute/src/volume_tensor.rs:172` binds the logical metadata
  and tensor ranges. The permanent native case admits the 33-byte
  allocation, reads its 32-byte tensor prefix and checks a second pack on
  the same queue.

The prototype browser driver also timed out when it enqueued a ray without
sending the worker's status drain. The permanent control sends that
drain, checks partial residency before the second frame and then checks
the completed atlas. This was a test driver failure.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The worker holds the graph borrow through resolution, encoding and
submission. The brick key includes the existing volume namespace,
source time and level zero. Both corners are checked against the source
grid, each cell's uploaded extent matches its expected true extent,
and the compute layer checks the last sampled texel against the atlas.
The Rust header covers the five WGSL vectors and checked products bound
the shader's brick and output indices. The format-specific loads retain
signed, unsigned or float source meaning before the one modality affine.
The packer submits the validated work before the provider uses the lease on
the same renderer device. Device and viewport generation checks remain
in the provider's asynchronous validation. The README and capability
matrix describe the internal route and the planned interactive workflow.

## Limitations and handoff

The independent reviewer executed the staged source comparison, syntax
checks, fixture decoding and arithmetic. The sprint lead ran the physical
GPU and browser cases and owns the general boundary and oracle suites,
feature gates and verification of the final staged union. Runtime coverage
here exercises native R32Float and browser R16Sint. The shared unsigned
pipeline and temporal key composition were examined in source. The review
covers the F-133 bridge and existing provider composition.
