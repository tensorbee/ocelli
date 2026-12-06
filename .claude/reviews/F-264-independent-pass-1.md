# F-264 review, pass 1

**Reviewed**: Staged tree 7309395e8bdf4d7e25d5ee119f65884067eb9592 against cab4875f51bdd0aad6e601153c10449a8e6b9a3d. Unstaged browser selectors were outside this review.
**Author / reviewer**: Codex implementation by mac203, mac259, qual_review and the sprint coordinator. Independent Codex reviewer f264_review authored none of the implementation.
**Result**: 2 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC2 through AC5 require the edit to follow the displayed source's patient
geometry. I traced the request through the canvas and patient transforms,
the source-frame lookup, projected IPP sorting and the cross-slice
providers. A one-column lateral shift on the middle slice preserves both
orientation and projected depth spacing. It distinguishes a common index
grid from an aligned patient grid. Unequal depth gaps distinguish
ordinal interpolation from interpolation by patient position.

AC13 requires workspace admission to include the candidate and its
transient provider owners. I traced the clone and queue allocations
through the public edit route, then inspected refusal, preview, history
and file retirement. I followed the writer and distinct source metadata
through AC7 to AC10 and checked the browser workflow for AC1 and AC11.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|-------------------------|---------------------------|------------------------------|----------------------|
| `git show` and `git diff` of edit, preview, source, history and writer paths | Frozen staged tree above | Executed now, read-only | Exit 0. The cross-slice path reuses one XY index and its scratch estimate charges only the sample clones. |
| Focused native `segmentation::tests` and strict viewer Clippy | `.claude/scratch/F-264-native-RgUEidYW` | Prior receipt | Both exit 0. Eleven native cases cover aligned sphere, geometry, threshold, refusal, history and export. The sphere fixture has no in-plane shift. |
| `segmentation.mjs --editing` with the exact native viewer | `.claude/scratch/F-264-export-physical.8IbDRwAL`, Node 24.13.0, frozen tree above | Prior receipt | Browser and identity recheck exit 0. Tier C sent 25 real actions, observed shared chronological undo and redo, exported and reopened a sparse SEG, and discarded an old reply after folder replacement. |
| pydicom and DCMTK checks over actual writer output | `/private/tmp/ocelli-f264-writer-controls.j2dfBuGB` | Prior receipt | Exit 0 on selected W6, R1 and omission fixtures. Exact packed values were `15 00`, `D5 02` and `15 00` respectively. |

## Defects

### D1, Cross-slice edits admit misaligned or irregular grids

**Where**: `examples/folder-viewer/src/seg_edit.rs:997`, `:1012`, `:1241` and `:1433`.

**What**: Source admission compares orientation and spacing and tests
uniform projected IPP gaps for the sphere. It allows lateral IPP drift.
The sphere brush and eraser apply the active slice's XY index to every
target grid. Interpolation copies the same indices between key planes
and uses ordinal spacing even when the projected gaps are unequal.

**Why it is wrong**: Under PS3.3 C.7.6.2.1.1 the IPP is the first
sample's centre. A one-column shift places the same index one column
away in patient space. The approved F-264 mapping and AC2 through AC5
require source geometry to identify the samples. A shared-index
provider needs co-located grids and a uniform projected step.

**Evidence**: Static trace on the reviewed tree. The existing native W4
case observes five projected positions on an aligned grid, so it cannot
distinguish lateral drift. This pass did not execute a mutation.

**Scope and regression**: Use a valid three-plane source with a shifted
middle IPP at a uniform projected step and a second source with uneven
steps. The actual sphere brush, sphere eraser and interpolation routes
must refuse until their assumptions hold or follow each frame's
geometry. Then prove a valid plane edit and export with the source's IPPs.

### D2, Whole-stack provider scratch is undercharged

**Where**: `examples/folder-viewer/src/seg_edit.rs:1218` and `:1238`,
`crates/ocelli-seg/src/brush.rs` staged label clones and
`crates/ocelli-seg/src/interpolate.rs` staged clones and key slices.

**What**: The route separately charges the editor's candidate. The
sphere and interpolation scratch allowance only covers cloned `u16`
samples. The provider also allocates vector descriptors for every
plane. Interpolation owns a key-slice vector while cloning the grids.
The flood-fill estimate also leaves the seen buffer and simultaneous
old and new queue allocations unpriced at capacity growth.

**Why it is wrong**: The approved working-set limit and AC13 cover the
simultaneously live owners before admission. A valid stack with many
small planes makes the omitted descriptors material.

**Evidence**: Static caller and provider trace. The prior tiny-budget
case refuses session creation and cannot distinguish an incorrect
provider reservation after a session exists.

**Scope and regression**: Use an admitted multi-plane session and a
budget that fits the old samples-only estimate. Assert named refusals
for the unfunded providers, unchanged preview and revision, then
success with an admitted action.

## Smells

None.

## Nitpicks

None.

## Verified clean

The recorded default browser flow exercises brush, eraser, both fills,
both threshold shapes, polygon, segment selection, labelling and
interpolation through actual requests. It covers combined history,
the 1:1 editing refusal, SEG numbering and omitted uncoloured segments.
The native route preserves the existing no-field preview, applies the
existing modality transform and excludes stored padding before scalar
threshold admission. The writer controls verify actual binary
packing, source references and PCS colour words. More and Use describe
the local acquired edit scope and its user-visible limits.

## Limitations and handoff

AC2 combines a distinct-geometry helper check with a real panned and
zoomed acquired route observation. AC13 has file-ID forget and an old
completion discarded after folder replacement. It still needs a
page-token forget and fresh-session retry witness. Physical A/B,
the remote editor refusal, the exact feature floor and corpus remain
separate. This review made no builds, browser launches or source edits.
