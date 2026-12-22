# F-130 review, pass 1

**Reviewed**: Working tree based on `df33195a`. Registration Rust SHA-256 `097f53f31d1a5013fee49eab291eacb92e40f1be5bcc47c274cb0d347bb5614e` and WGSL SHA-256 `91634518cfa7afa2f53928a63e385715022c7e5b07aa2548e2acdfb0d395e36d`.
**Author / reviewer**: Codex sprint author and independent Codex registration review agent.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

The reviewer checked AC1 and AC2 with independent rational evaluation of the
anisotropic fixture and an identity-frame edge case. AC2 and AC5 were also
checked against WGSL's finite math assumption.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Python `Fraction` evaluation | Fixed and moving synthetic affines and 27 score offsets | Executed now by reviewer | Exit 0. Seed `438165/64`, unique zero at `(1,-1,1)` steps, and next score `765/64` |
| Python IEEE binary32 conversion | `1 + 2^-26` voxel center on a grid ending at `1` | Executed now by reviewer | Exit 0. The center rounds to `1.0` before WGSL tests support |

## Defects

### D1, boundary admission follows the rounded shader point

The first version of `Params::new` narrows the affine before the support test
in `registration.wgsl`. An out-of-bounds seed at X `1 + 2^-26` mm in a
unit-spaced grid ending at X=1 becomes eligible after narrowing. AC2 requires
full support at the fixed voxel centers. Check each candidate's affine box in
`f64` before supplying shader coordinates. Keep a fixture with a point just
outside the last center and an exact-center control.

### D2, score eligibility relies on nonfinite shader arithmetic

`moving_value` and the squared-error loop first perform float arithmetic
on arbitrary sample bits and then test the sum. WGSL §15.7.2 permits an
indeterminate runtime result after NaN, infinity or overflow. A finite
`2^80` residual can overflow during squaring. Check sample magnitudes through
the bit representation before interpolation and squaring. Use integer bits for
the invalid-score marker and retain tests for NaN and oversized finite values.

## Smells

None found in the reviewed scope.

## Nitpicks

None.

## Verified clean

The reviewer traced the affine composition, checked x-fastest indexing against
the host's dimension product, and verified that a tied seed remains unchanged.
Each prepared request owns separate uniform and result buffers.

## Limitations and handoff

This pass was static with independent arithmetic controls. It did not run
Cargo or the GPU. Apply the findings and exercise both controls on the
physical adapter before the next pass.
