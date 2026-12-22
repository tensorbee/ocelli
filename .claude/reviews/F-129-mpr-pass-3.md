# F-129 review, pass 3

**Reviewed**: staged tree `d397be07b1af9c7a2ac7b3142d0f7d54de66a2d9` against `edbf4495a0cdf4fad72bd2f2349d60c8aad27ab7` for the repairs, with approved implementation base `51e87519ffd6fd18e5eef6c841554a724ddd9b24`
**Author and reviewer**: Codex sprint implementation, independently reviewed by the Codex agent assigned to F-129 review
**Result**: 1 defect, 0 smells, 0 nitpicks

## Acceptance challenged

AC1, AC2, AC4 and AC6. I checked the finite-intermediate bound from
pass 2 against named and oblique samples. I traced successful recovery
and rollback from the matched Rust presentation stamp through the
worker facts record and the page's provider update.

## Evidence

| Command or selected cases | Source and input | Evidence | Exit and observation |
|---------------------------|------------------|----------|----------------------|
| `git diff --check` against the approved implementation base | Pinned staged tree | Executed in this review | 0 |
| `node --input-type=module --check` on pinned worker and browser test | Pinned staged sources | Executed in this review | 0 for both files |
| Python binary32 model of the Q24 trilinear stencil and modality multiply | Synthetic constant U8 volume, 1-degree coronal-base oblique and near-limit finite slope | Executed in this review | 0, the stencil can round above the nominal source maximum and overflow the modality multiplication |
| `mpr.mjs --reslice-gpu` | Prior revised release, synthetic Folder and DICOMweb series | Implementation receipt | Successful source-resolution displays on A, B and C plus the 7-degree narrow-window case |

## Prior findings

The original named-plane overflow witness from pass 2 now falls outside
the accepted magnitude. The new bound uses an absolute intercept and
the entire container range. The adjacent oblique counterexample below
still reaches the shader because its computed sample can round outside
that range before rescale.

The provider reporting gap from pass 2 is addressed in the ordinary
recovery and rollback paths. Rebuilding the device clears the old drawn
marker for a held GPU plane. A successful re-show supplies a fresh
marker and a CPU provider. The worker only sends the downgrade when
Rust confirms a matched presentation for that residency. The page checks
worker identity, viewport, generation, residency, mode, index and both
angles before changing the held snapshot. Failed re-shows have no matching
presentation flag, so the worker does not report a successful CPU draw.

## Defects

### D1, oblique interpolation can exceed the maximum used in the finite modality bound

**Where**: `crates/ocelli-wasm/src/volume/reslice.rs:55` and
`crates/ocelli-compute/src/reslice.wgsl:34`.

**What**: The finite-intermediate check admits an exact value at the
binary32 maximum. For oblique planes, the separate binary32 weight
products and additions can push the interpolant slightly beyond the
source maximum even on a constant volume. The later modality multiply
can then overflow under an otherwise admitted window.

**Why it is wrong**: The approved feature and HLD §25.1 require the
accelerated and CPU paths to agree within monochrome display tolerance.
The new range check leaves the already-budgeted interpolation error out
of the intermediate range decision.

**Evidence**: Use an identity 8 by 128 by 16 voxel grid with 1 mm
spacing and constant U8 value 255. Select a coronal-base oblique plane
at horizontal 1 degree, vertical 0 degrees. At the center column and
row 2 of 19, the x fraction is 0.5, and the Q24 y and z fractions are
0.37783312797546387 and 0.4989338517189026. Using permitted separate
binary32 operations in the WGSL stencil's stated order gives
255.00001525878906. The CPU's binary64 stencil rounds to 255. Use
binary32 slope 1.3344405750530544e36 and intercept zero. The CPU
modality result is finite at the binary32 maximum. The accelerated
result of the overshooting stencil multiplies to positive infinity.
A LINEAR_EXACT window centred on the binary32 maximum with width
1e38 gives a midpoint on the CPU path, while infinity loses that
windowed value. The current magnitude equals the maximum and passes
its strict greater-than check, and the display rounding bound
also admits the selected width.

**Scope and regression**: Both source paths share this admission.
Reserve the already computed interpolation and rescale error envelopes
in the finite-intermediate check. Exercise the original and adjacent
overflow witnesses in admission.

## Smells

None found in the reviewed scope.

## Nitpicks

None recorded.

## Verified clean

The provider update leaves the event stride and fixed facts length
unchanged. The presented flag and the worker's residency check prevent
an incomplete re-show from being advertised as a CPU recovery. The
rollback and narrow-window paths notify through the same provider update,
and ordinary window replies preserve their existing acquired-plane
correlation. The provider update only changes the held facts field and
does not schedule another reslice or canvas draw.

## Limitations and handoff

The reviewer did not open a browser or a device while the implementation
agent held the exclusive GPU session. The final release recovery and
stale reply cases were pending when this tree was reviewed. The numeric
witness models a permitted shader arithmetic evaluation and does not
assert that a specific adapter used separate operations on this case.
