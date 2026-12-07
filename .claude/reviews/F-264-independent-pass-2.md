# F-264 review, pass 2

**Reviewed**: Staged tree 8e4d9b48dac91f330eb2b9ee3858dc0dde89c437 against cab4875f51bdd0aad6e601153c10449a8e6b9a3d. Repair delta from 7309395e8bdf4d7e25d5ee119f65884067eb9592.
**Author / reviewer**: Codex implementation by mac203, mac259, qual_review and the sprint coordinator. Independent Codex reviewer f264_review authored none of the implementation.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

I rechecked both pass 1 defects along the real native route. A middle
plane shifted by one 0.5 mm source column must fail the shared index
admission even with a uniform projected step. A separate case changes
the projected step alone. Both refusals must preserve the drawn
pixels. A valid same-plane retry and SEG re-import must retain all
three stored positions.

I traced the five-plane small-budget case from admitted session to
provider scratch and delta creation. A closing page must release the
session and its pending revision. The old edit must refuse and a fresh
set of held IDs must accept the same circle. I checked the A/B/C
editing receipts and the public DICOMweb and MPR limits.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|-------------------------|---------------------------|------------------------------|----------------------|
| `git diff` and targeted `git show` of geometry, providers, lifecycle and UI | Exact staged tree above | Executed now, read-only | Exit 0. The driver gates all three cross-slice actions before candidate allocation and sizes overlapping temporary owners before calling providers. |
| Old native cross-slice route control | `/private/tmp/ocelli-f264-cross-red.uIPY24Tz` | Prior isolated regression receipt | Exit 101. The previous implementation admitted the cross-slice operation that the new test requires to refuse. |
| Focused native `segmentation::tests` and strict viewer Clippy | `/private/tmp/ocelli-f264-native-recovery.oUE0ubfI` | Prior receipt | Both exit 0. Thirteen native cases include shifted and uneven geometry, the low-budget refusal, ordinary circle retry, page-token forget and fresh enrollment. The refusals preserve exact preview bytes. The re-import preserves all fixture IPPs bit for bit. |
| `segmentation.mjs --editing`, `--editing-tier-a`, `--editing-tier-b` and `--editing-tier-c` | `.claude/scratch/F-264-combined-ready.wdCECVen`, exact tree before build and after launch, Node 24.13.0 | Prior exact combined receipt | All four exit 0. Each main editing flow sent 25 real actions, verified ordered history, exported and re-imported actual DICOM, and discarded a stale response. Equipped A used WebGPU and B used Apple Metal WebGL2. C exercised the CPU path. Each explicit tier checked the named MPR limit. |
| `remote-display.mjs` | Same exact combined browser receipt and native build | Prior receipt | Exit 0. An actual DICOMweb frame presented, the editor refused while the remote frame owned the cell, and Show local restored editing eligibility. |
| Test-only distinct-origin seed route and strict viewer Clippy | Private fixture patch `/private/tmp/ocelli-f264-private-seed.gVGVaBQQ/seed-route.patch` and receipt `/private/tmp/ocelli-f264-seed-geometry.WTtvpPf6` | Prior supplementary evidence, separate from staged test membership | Both exit 0 with 14 native cases. The real overlay, edit and preview routes showed registered indices `[0, 1, 2]`, then accepted one panned brush sample and displayed `[0, 1, 2, 12]`. The original overlay stayed at `[0, 1, 2]`. |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

Pass 1 D1 clears. The source comparison removes through-plane
translation and compares all four corners of the sample-centre grid
with the standing geometry tolerance. Projected IPP gaps must also
agree. Sphere brush, sphere eraser and interpolation share this guard.
The actual route rejects lateral drift and unequal depth gaps, keeps
the previous raster and permits a circle edit. The export uses each
accepted frame's own geometry.

Pass 1 D2 clears. The provider reservation accounts for sample clones,
descriptor vectors, interpolation keys, flood-fill seen storage and
queue entries, including the old and new backing allocations at the
largest growth. The candidate remains charged into delta creation.
The tight-budget route refuses sphere and flood fill and then accepts
a valid circle. Page-token forget drops the session charge. A stale
edit refuses, newly held source IDs accept a fresh edit, and the
previous file-ID forget coverage still runs in the native suite.

For AC2, the standing distinct-owner mapping control goes through both
geometries and differs from the same-frame result. The main browser
suite proves a panned and zoomed pointer reached the declared native
source centre. The separate seed-route control corroborates the
supported workflow with an independently located mask. The native
provider registers that mask onto the acquired source grid before the
brush uses the supported same-frame index space. The hand-computed
seed and edited pixels distinguish registration from direct copying
of the mask indices.

## Limitations and handoff

This pass covers BINARY edits on admitted local acquired stacks in
the calibrated Fit view, including pan and zoom. The named limits
include 1:1 display, unsupported cross-slice geometry, DICOMweb, MPR
and 3D. RT Structure Set and Surface Segmentation remain read-only.
The acquired frame is both display and working frame after seed
registration. The distinct-origin case is private corroboration
outside permanent test membership.

When composing F-258 with F-264, check any applied grayscale
presentation crop as a separate pointer owner. The reviewed F-264
snapshot does not contain that path. Exact feature floor and corpus
verification and the final sprint union remain separate from these
review and browser receipts. This review made no builds, browser
launches or source edits.
