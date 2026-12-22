# F-130 review, pass 2

**Reviewed**: Staged tree `d54d611554c4a35cdd61760cd7f0bf0ae2f11a68` against `df33195a`.
**Author / reviewer**: Codex sprint author and independent Codex registration review agent.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

The reviewer independently evaluated AC2 on a mixed-sign shear with voxel
axes `(1,-2,0)`, `(-3,1,0)` and `(0,0,2)` and box extent `(3,4,2)`. Exhaustive
sample centers and affine box extrema agreed for in-bounds points and two
shifted-outside cases. The reviewer traced AC4 through source allocation,
request preparation, encoder admission and renderer device recovery.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git diff --cached --exit-code d54d611554c4a35cdd61760cd7f0bf0ae2f11a68` and `git diff --exit-code` | Staged and working Rust, WGSL and documentation | Executed by reviewer | Exit 0. Only a test argument auto-deref changed since the first read of the adjusted code. |
| Python affine box and IEEE binary32 checks | Mixed-sign shear and sample limit bit pattern `0x5b000000` | Executed by reviewer | The box extrema matched the exhaustive check. The sample cap is `2^55`, giving a pre-rounding worst score of `2^124`. |
| Two F-130 ignored tests on Apple M4 Max with Metal | Production request preparation, WGSL and score selection | Prior author run | Exit 0. Signed correction, full support, a sub-ULP out-of-bounds seed, NaN, oversized samples, separate requests and cross-instance refusals. |
| Two source mutations and restored physical fixtures | Reversed candidate order and premature support rounding | Prior author runs | Each mutation exited 101 with a fixture assertion. Both fixtures passed after restoration. |

## Defects

None remaining in the reviewed scope. Candidate support is checked in host
`f64`. Shader sample validation operates on integer bits before scoring.

## Smells

None.

## Nitpicks

None.

## Verified clean

Validated the fixed-to-moving affine order, coordinate and byte bounds,
score limiting and loss-slot device generation through source inspection.
Reviewed the physical and wasm evidence recorded by the author.

## Limitations and handoff

The reviewer did not rerun the GPU or wasm checks or induce device recovery.
The ownership proof uses the existing `ComputeCtx` caller contract pairing
its encoder and renderer context. Consolidated browser and corpus verification
is tracked separately at the sprint tree.
