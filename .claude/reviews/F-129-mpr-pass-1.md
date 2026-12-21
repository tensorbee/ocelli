# F-129 review, pass 1

**Reviewed**: staged tree `420cadd79e1bc056573182680978ec86663ab00c` against `51e87519ffd6fd18e5eef6c841554a724ddd9b24`
**Author and reviewer**: Codex sprint implementation, independently reviewed by the Codex agent assigned to F-129 review
**Result**: 2 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC1, AC2, AC3 and AC5. I derived a narrow-window case using a complete
integer source with a steep gradient across one voxel, and traced both
source routes into the normal volume worker. I checked the public kernel
descriptor admission against the resource layouts the WGSL pass requires.
For AC4 and AC6 I read the ownership transition, queued publication,
committed provider encoding and page acceptance paths.

## Evidence

| Command or selected cases | Source and input | Evidence | Exit and observation |
|---------------------------|------------------|----------|----------------------|
| `git diff --check` against the reviewed base | Pinned staged tree | Executed in this review | 0, no whitespace errors |
| Pipe pinned `mpr.mjs` to `node --input-type=module --check` | Pinned staged tree, test syntax only | Executed in this review | 0 |
| Binary32 projection model using Python `math` and `struct` | Synthetic 8 by 128 by 16 grid, identity patient frame and 7 degree coronal-base oblique | Executed in this review | 0, predicted display divergence in D1 |
| Folder and DICOMweb renderer integration reported by implementer | Earlier release build and synthetic browser fixtures | Prior implementation evidence | Reported successful. The reviewer did not execute the physical GPU or browser suite |

## Defects

### D1, admitted oblique coordinates exceed monochrome tolerance under a valid narrow window

**Where**: `crates/ocelli-wasm/src/volume/reslice.rs:34`,
`crates/ocelli-wasm/src/volume/reslice.rs:178`,
`crates/ocelli-compute/src/reslice.wgsl:67` and
`crates/ocelli-wasm/src/volume.rs:4419`.

**What**: Oblique admission checks grid extent and presence. It narrows
the voxel affine to binary32 without checking whether the resulting
sample error fits the selected window. The window command can also
redraw an already accelerated plane under a narrower valid window
without revisiting its eligibility.

**Why it is wrong**: HLD §25.1 allows no monochrome 16-bit pixel to
differ by more than two display bytes. F-129's approved approach calls
for fallback where an input would miss tolerance.

**Evidence**: Use a complete U16 source with dimensions 8 by 128 by 16,
identity direction, 1 mm steps and identity modality transform. On a
coronal base rotated horizontally by 7 degrees, output row 23 in the
33-row grid has exact voxel y at 64.35308540383603 and z at
0.5521769385107458. Give source y 64 the value 0 and y 65 the value 65535
at every x and z. The exact interpolation rounds to 23139.451171875 in
the CPU path. Binary32 evaluation of the shader affine gives y at
64.35308837890625 with either a fused or unfused final multiply-add.
Its expected interpolant is approximately 23139.646484375, allowing
for rounding in the subsequent stencil. A LINEAR_EXACT width of 1
centred on the CPU value maps them near display bytes 128 and 177.

**Scope and regression**: Both Folder and DICOMweb reach this admission.
Exercise the constructed fixture from the normal worker with that
initial window, then repeat the value check after changing from a broad
window to the narrow one on the held plane. Check the physical canvas
and provider under the same patient geometry.

### D2, invalid reslice textures and atlas cells pass the checked dispatch boundary

**Where**: `crates/ocelli-compute/src/reslice.rs:131`,
`crates/ocelli-compute/src/reslice.rs:146` and
`crates/ocelli-compute/src/reslice.wgsl:11`.

**What**: `ResliceKernel::encode` promises a layout refusal for
incompatible textures. It accepts an R16Uint two-dimensional source
atlas or an output missing COPY_DST, then defers failure to wgpu bind
or copy validation. Origin words for atlas cells have no extent check.
An invalid cell can produce a zero or read the wrong texel while the
shader emits a present sample.

**Why it is wrong**: The checked kernel boundary is responsible for a
named refusal before mutation. HLD §31 and D-07 require a declared
fallback on unsupported execution.

**Evidence**: A two-dimensional unsigned atlas with the valid test
fixture's formats, dimensions metadata and cell count satisfies every
Rust predicate. The WGSL binding has texture type `texture_3d<u32>`.
The production atlas is correctly three-dimensional, leaving this
invalid-layout case untested. An otherwise valid same-size destination
without COPY_DST similarly reaches `copy_buffer_to_texture`.

**Scope and regression**: Validate compatible dimensions, usage, sample
counts and bounds for clipped atlas cells before any queue write. Test
wrong atlas dimension and an out-of-bounds cell using the existing
equipped kernel fixture. Follow the refusal with a valid dispatch.

## Smells

None found in the reviewed scope.

## Nitpicks

None recorded.

## Verified clean

- The level-0 atlas uses residency, timepoint and brick coordinates for
  identity. The worker pins the staged keys through the render submission.
- Window and resize presentation read the held renderer textures. The GPU
  handoff passes value and presence textures directly to rendering, keeping
  image samples inside the device.
- The graph submits the reslice commands before the addressed draw in the
  same queue submission. The failed-frame path restores the previous
  camera, stamp and upload binding.
- The fixed facts record encodes the provider in a previously reserved byte
  after an actual matching publication. The event stride does not change.
- The source-eligibility checks and documented CPU paths cover standalone
  Tier B and C and leave slabs, active segmentation and temporal candidate
  drawing on the existing providers.

## Limitations and handoff

The review inspected the exact staged sources. It did not run a browser
or open a GPU, which remained exclusive to the implementation agent.
The precision witness models the uploaded coefficients and floating-point
coordinate at the specified voxel. A physical regression should exercise
the full display chain. Qualified browser evidence for both sources,
forced B and C, and the refusal or retry sequence still belongs in the
feature receipt.
