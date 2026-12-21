# F-129 review, pass 2

**Reviewed**: staged tree `edbf4495a0cdf4fad72bd2f2349d60c8aad27ab7` against `51e87519ffd6fd18e5eef6c841554a724ddd9b24`, with prior review at `420cadd79e1bc056573182680978ec86663ab00c`
**Author and reviewer**: Codex sprint implementation, independently reviewed by the Codex agent assigned to F-129 review
**Result**: 2 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC1, AC2, AC4 and AC6. The pass checked the first review's oblique
narrow-window witness, malformed texture descriptors, sticky publication
metadata and the installed window when the held plane changes providers.
I also considered a finite DICOM rescale whose intermediate arithmetic can
overflow before applying the intercept.

## Evidence

| Command or selected cases | Source and input | Evidence | Exit and observation |
|---------------------------|------------------|----------|----------------------|
| `git diff --check` against the base | Pinned staged tree | Executed in this review | 0 |
| Pinned `mpr.mjs` and `volume-worker.js` with `node --input-type=module --check` | Pinned staged tree | Executed in this review | 0 for both files |
| Python `struct` model of separate and contracted binary32 affine modality operations | Synthetic U8 stored value 4 and finite rescale endpoints | Executed in this review | 0, separate result infinity and contracted result near 2e38 |
| `reslice_samples_the_level_zero_lattice_across_signed_atlas_cells` | Revised WGSL plus signed seam and three invalid descriptor cases | Implementation receipt | 0, one fixture passed on the physical GPU |

## Prior findings

The first pass's 7-degree rounding witness is addressed. The row and
column axes retain a 24-bit fraction with bounded whole components, which
keeps subvoxel precision independent of the distance from the volume
origin. The original width-1 example also fails the new admission bound,
including when the reader narrows a held GPU plane through the window
command. That command prepares the CPU replacement before committing the
new window on the worker cell.

The first pass's invalid topology witness is addressed. The source must
be a 3D binding texture, the two outputs must be 2D single-sample copy
destinations, and each required clipped cell cuboid must fit inside the
atlas. The equipped fixture refuses the wrong source dimension, a
destination missing COPY_DST and a cell outside the atlas before its
valid dispatch.

## Defects

### D1, finite rescale admission can overflow a binary32 intermediate

**Where**: `crates/ocelli-wasm/src/volume/reslice.rs:44` and
`crates/ocelli-compute/src/reslice.wgsl:72`.

**What**: The admission calculates its rounding bound in binary64 and
does not first establish that multiplication and addition remain finite
in binary32. The CPU implementation applies the two operations
separately. WGSL may contract them. A finite intercept can therefore
bring a contracted intermediate back into range where the CPU result has
already overflowed.

**Why it is wrong**: HLD §25.1 and the F-129 design require admission
to respect the monochrome display tolerance. The accepted input fields
in this case are finite.

**Evidence**: On a complete U8 source, take an ordinary named pixel
with stored value 4, slope 1e38 and intercept -2e38. Use LINEAR_EXACT
centre 2e38 and width 1e38. The implemented window bound yields about
0.02344 display bytes and admits the configuration. Separate binary32
arithmetic produces positive infinity and display byte 255. Contracted
arithmetic gives about 1.999999936e38 and the window midpoint, which is
approximately byte 128. This models a permitted shader contraction. No
physical adapter observed that contraction in this review.

**Scope and regression**: Both source paths share this admission. Reject
an affine pair whose conservative full-container modality magnitude
cannot remain finite before evaluating its rounding bound. Pin an
admission test using the finite input above.

### D2, successful re-show can leave the page's provider label stale

**Where**: `crates/ocelli-wasm/src/volume.rs:4135`,
`crates/ocelli-wasm/src/volume.rs:5572`,
`examples/folder-viewer/src/volume-worker.js:1956` and
`examples/folder-viewer/src/volume-worker.js:2985`.

**What**: After a GPU plane has presented, recoverable device loss can
re-show the held plane through the CPU. The Rust cell records this provider
change. The JS recovery path only refreshes solid selection state. It
returns the interrupted request's refusal without refreshing the held
plane's provider on the page. The page keeps the GPU provider until a
later successful window or plane request happens to report the CPU one.
A successful CPU re-show during rollback of a refused fallback draw has
the same stale readout.

**Why it is wrong**: AC4 and AC6 require the reported provider to match
the committed visible plane, including recovery and refused updates.

**Evidence**: The recovery re-show populates the plane from CPU samples
and sets `gpu_resliced: false`. The successful non-solid recovery emits
no replacement plane facts. The worker's catch branch then reports the
interrupted operation as a refusal. The page's unchanged plane snapshot
therefore still stores the GPU facts received before device loss.

**Scope and regression**: On a physical Tier A viewer, present a GPU
plane and force recoverable loss on a window or resize. Inspect the
recovered canvas and verify the page reports the provider immediately,
with no subsequent successful plane or window request to repair it.
Keep the existing facts size and event stride.

## Smells

None found in the reviewed scope.

## Nitpicks

None recorded.

## Verified clean

The revised kernel checks the byte limits before scratch growth and keeps
the shared renderer queue ordering. The row and column uploads scale with
their axis lengths, and the device retains no extra dense volume. The
admission pins remain through command submission. Unchanged camera and
window operations on an eligible held GPU plane use its existing textures.
The narrow fallback path binds the old source and exact held plane
request and only updates the stored window after a matching draw.

## Limitations and handoff

The reviewer did not open the browser or physical GPU during the
implementation agent's exclusive session. The revised narrow-window
browser case and the A, B and C provider cases were still in flight
when the review started. This review does not certify those runs.
