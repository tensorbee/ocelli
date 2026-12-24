# Feature availability

**F-IDs that contributed:** F-037, F-041, F-X001, F-X003, F-056, F-X004, F-X005, F-063, F-064, F-065, F-066, F-067, F-240, F-245, F-247, F-250, F-263, F-265, F-288, F-202, F-203, F-252, F-284, F-241, F-283, F-253, F-255, F-260, F-254, F-256, F-251, F-264, F-259, F-261, F-257, F-258, F-262, F-300, F-301, F-313, F-314, F-310, F-325, F-121, F-122, F-331, F-332, F-123, F-124, F-333, F-126, F-127, F-128, F-131, F-129, F-130, F-139, F-132, F-133, F-134, F-135
**Last updated:** 2026-12-24

The contract every tier-gated feature declares, and the distinction between a
working primary path, a declared fallback and an unavailable feature. The
showcase catalogue in `examples/folder-viewer/tests/browser/workflows.json`
links each delivered scope to its More row, Images control, source, tier
disposition and named browser case. The browser gate checks the catalogue
and the page served by the same release viewer. Cases open the ribbon or
sidebar tab that contains the control before exercising it. Selecting a tab
changes visibility and focus. The existing command and mode eligibility
still determine whether the control is available.

HLD section 7 says every feature declares the tier it needs. Section 31 says a
tier-A kernel declares a CPU or worker fallback, or marks its feature
unavailable. Deviation D-07 extends that rule to tier C: a feature that cannot
run on the resolved tier reports unavailable and never silently produces a
different answer.

## The mechanisms that already exist

This contract has one owner for each fact rather than a second implementation
of any of them.

| Existing mechanism | Owner | What this contract takes from it |
|--------------------|-------|----------------------------------|
| Startup tier resolution and `Caps` | F-004 in `ocelli-render` | One resolved tier and the capabilities a feature may inspect |
| Ordered adapter fallback and retained failures | F-X016 in `ocelli-render` | The tier and limits come only from an adapter whose device opened |
| Benchmark, adapter-type and renderer-string evidence | F-004 in `ocelli-render` | A software adapter resolves tier C instead of being treated as tier B |
| `ErrorCode::Unavailable` | F-005 in `ocelli-core`, the TypeScript mirror and `ci/error-codes.json` | Stable code 700 for a feature that has no valid path |
| `ComputeError::Unavailable { required, resolved }` | F-008 in `ocelli-compute` | An in-process typed example that keeps the two tier roles distinct |
| `caps::opens_a_device` | F-037 in `ocelli-render` | Whether the session has a GPU device at all. Tier C has none, so every GPU-requiring feature is `Unavailable` there by construction rather than by each feature checking |
| `DeviceState` and `GpuContext::recover` | F-037 in `ocelli-render` | A lost device is an OBSERVED state rather than a later call failing, so a feature can report unavailable for the right reason while a rebuild is pending |
| `VoiParams::from_chain` | F-041 in `ocelli-render` | The first feature-level refusal of this shape: a chain driven by a Modality LUT Sequence or a VOI LUT Sequence has no HLD section 18.4 uniform to be expressed in, so the GPU path is `Unavailable` and tier C is `Available` through `LutChain::map_into`. The two error variants name WHICH stage, because a caller reporting the feature unavailable has to say |
| `CpuRaster` | F-X003 and F-325 in `ocelli-render` | Tier C stack drawing. Monochrome uses `LutChain` and a per-raster 98,304-entry preset table over every 16-bit integer, keyed by `TableIdentity` and invalidated in O(1) by a presentation change. The settled nearest geometry is keyed by `GeometryKey`, the linear draw caches its per-axis footprints and a corner memo keyed by the full texel index, and a compact frame handle draws without restoring a plane. Palette and RGB use `ColorTransform` for a supported space. The native CPU colour path supports F-240's matrix/TRC ICC subset. `RenderGraph::new` still returns `TierCUnavailable`. The 2026-12-16 matched batch measured 27.77 CPU ms per image at DPR 1 CT/CT and 34.14 at DPR 2 against 32.72 and 36.64 before the promotion. The batch checks the opening frame against the reference, and the Rust and `cpu-canvas.mjs` tests prove byte identity for the promoted paths. Representative-host interactive and idle acceptance remains unmeasured |
| Modality and VOI LUT Sequence on the DICOMweb decode route and the packaged stack workers | F-300 in `ocelli-wasm`, `ocelli-render` and `@ocelli/core` | A monochrome frame's Modality LUT Sequence is stage 1 on the decode route, and its VOI LUT Sequence item draws through the CPU raster at the item's declared output range. The packaged render worker and the folder viewer's remote route draw through that raster on every tier, so tier C is available and tiers A and B are degraded to it. No GPU LUT chain is wired to a committed stack frame, and `VoiParams::from_chain` reports a VOI LUT chain unavailable on the GPU. A colour frame carrying either sequence is refused by name, `voi-lut` or `modality-lut` as `decode_staged` in `ocelli-wasm` throws it, on the decode route and on the packaged stack workers, which forward the refusal by name rather than as `decode` |
| Overlay planes and display shutters | F-193 and F-247 in `ocelli-dicom`, `ocelli-pixel` and `ocelli-render` | The reader and the frame's display mask are tier-independent. The mask applies after the whole LUT chain through the same CPU raster and the same preview post-pass on tiers A, B and C, so the answer is identical and there is no GPU mask pass. The remote route draws the frame's presentation mask too: the decode route builds it with the same `frame_presentation_mask` decision and transfers the wire, and the render worker accepts it beside the frame after the frame commit, with the page's toggle owning whether it applies. cornerstone3D 5.8.2 parses the overlay plane module as metadata and draws neither overlays nor shutters, which is a named divergence and not a parity claim. The overlay and shutter release comparison is recorded in the F-247 AC19 columns of the controlled-results table in [Benchmarks](benchmarks.md). Window step moved below its existing band and colour frame has no registered band |
| Folder viewer Fusion | F-254 in the folder viewer and private volume worker | One acquired or named MPR cell with a pair of monochrome volumes that share a nonempty Frame of Reference UID. Local and DICOMweb sources can supply either side. Tiers A and B require a preserving float sample format and an `Rgba16Float` window target. Tier C refuses before sampling. Registration and a CPU substitute are unavailable |
| `RenderGraph::show_fusion` | F-056 in `ocelli-render` | Two volumes that share a frame of reference. Tier A and tier B draw them when a preserving float sample format and the `Rgba16Float` window target can be bound. Otherwise the bind returns `FusionError::Unavailable` and writes no CPU image. Tier C returns `FusionError::TierCUnavailable` before a sample is read and writes no CPU image |
| Full-resolution MPR reslice | F-129 in `ocelli-compute` and the volume worker | Tier A admits standalone named and oblique planes from complete integer Folder and DICOMweb series within the device budget and the selected window's precision bound. Tiers B and C and ineligible Tier A requests use the established CPU reslice where applicable. The worker reports the provider of the committed plane. |
| Registration refinement | F-130 in `ocelli-compute` | Tier A supports a bounded local translation step about a caller-supplied affine for comparable scalar grids. Tier B, Tier C and Tier A without compute return `ComputeError::Unavailable`. The entry point is a Rust library API. |
| GPU-resident ONNX inference | F-132 through F-135 in the private volume worker and Segmentation | Tier A packs a level-zero volume and runs a compatible local model on the renderer device. Point and box prompts apply masks to an acquired slice or across acquired slices. Export writes the applied mask and its provenance locally as DICOM SEG. Tier B and Tier C display the WebGPU requirement. |
| Volume ray `VOLUME_3D` | F-X005 in `ocelli-render` | Tier A and tier B run the existing fragment ray. Tier C returns `TierCUnavailable` from `volume_ray_admission` before a sample is read and writes no colour buffer. There is no CPU ray |
| Orthographic volume camera | F-255 in `ocelli-render` and the volume worker | Tier A uses a WebGPU cell surface. Tier B uses the WebGL2 worker surface with its own atlas and target limits. Both tiers select a level, account for atlas residency under the graph budget and prefetch along the Depth control's axis. The worker checks the complete ready set before staging a ray row. Tier C reports `tier-c-unavailable` before allocating any ray bricks and keeps the previous display. |
| 3D appearance | F-256 in the folder viewer and volume worker | A committed 3D cell on tier A or B offers Flat or Ramp opacity, Grayscale or RGB Stops, ambient and diffuse shade, and up to six patient-space clips. A refused change keeps the last accepted appearance. Tier C keeps its previous view and leaves these controls unavailable. |
| CPU MPR `present_cpu_plane` | F-X004 in `ocelli-render` | Tier C copies `Volume::reslice` and `Volume::reslice_oblique` samples into `CpuRaster`. Under `Background::Refuse` an absent sample or a raster refusal writes nothing. Under `Background::Mask` the absent texels enter the raster as the placeholder value and the background is applied after `raster_into` from the raster's own source-to-device mapping, so each mapped absent texel draws display byte 0 under any window and under invert. Tier A and tier B stay on `present_plane`, whose `Background::Refuse` keeps the F-X004 refusal. A linear stack mode is refused before the plane is read and is not drawn as nearest. Selecting linear after a nearest orthographic upload is refused, the mode stays nearest, and the lane is not written. There is no second interpolant and no CPU ray. A missing SIMD measurement is not a passed timing row |
| Showcase MPR slabs | F-253 in `ocelli-volume`, `ocelli-render` and the folder viewer | Tiers A and B draw MIP, MinIP and average through the GPU volume worker. Tier C reports the slab unavailable and keeps the current plane. Thickness zero uses the ordinary MPR plane on every tier. |
| Between-slice acquired MPR | F-261 in the folder viewer and volume worker | Tiers A and B use the volume fragment path. Tier C uses the CPU plane canvas. The control is available for supported local and DICOMweb volumes. Slab requests and cursor target movement refuse while the fractional plane is held. |
| Composite `SegOverlay` | F-063, F-064, F-065 and F-066 in `ocelli-seg` and `ocelli-render` | Tier A and tier B upload `present_labelmap`, `present_contour` or `present_surface` bytes and a copy shader draws them. The viewport stores one representation. A new overlay starts as labelmap. A mismatch uploads nothing. Tier C is those presenters and the enum. `show_labelmap`, `show_contour`, `show_surface` and `RenderGraph::new` return unavailable before a GPU image. The contour stroke does not fill and it keeps the LUT alpha. The surface covers pixel centres and keeps the LUT alpha |
| Labelmap edge projection | F-067 in `ocelli-seg` and `ocelli-render` | Tier A and tier B compile `SegOverlay` plus `LabelmapEdgeProjection` on the existing labelmap copy shader. `show_labelmap` uploads outline without fill. `intersect_contour` runs on every tier and cuts one contour by a patient Z plane. Tier C `show_labelmap` returns unavailable before the grid is read. Slab, volume and stack have no edge body and do not draw composite in its place. `show_contour` and `show_surface` return unavailable for this blend |

Metadata compare and copy are attribute-only workflows. They read no
pixels, so the tier makes no difference to them, and they are available
identically on every tier.

The detailed resolver and evidence rules remain in
[tier-resolution.md](tier-resolution.md). This file begins after that one
session-wide answer exists.

## One declaration per feature, when the feature lands

Each feature story declares its answer for tier A, tier B and tier C in its own
LLD and implementation. An omitted tier is not an answer. No central registry
of future features is created before those features have producers and
consumers.

A declaration carries these roles:

| Role | Meaning |
|------|---------|
| Feature | The user-visible operation being evaluated. It is a local typed or human name until a boundary story gives it a stable identity |
| State | `Available`, `Degraded` or `Unavailable` |
| Required tier | The primary implementation's declared tier requirement |
| Resolved tier | The session tier returned by the existing resolver |
| Fallback | The specific CPU, worker or lower-tier path used only for `Degraded` |

Required and resolved are roles, not interchangeable labels. A report that
swaps them tells the operator that the implementation is deficient when the
session is missing a capability. `ComputeError::Unavailable` already preserves
this distinction for compute kernels.

Feature identity is deliberately not stable transport in this story. A future
feature story may use a local enum when it has two real users. It must not add a
global numeric identifier merely to populate this table.

## The three states

Compute fallbacks cover seeded region growing, Denoise, Smooth, Sharpen,
Gradient, per-frame histograms and region statistics. The compute route
selects CPU on Tier B and C. Local stack previews and remote stack
filtering already run on their CPU presentation paths. Supported
WebGL2 rendering such as Fusion remains a separate provider.


Folder monochrome histograms and region measurements use a GPU frequency
pass for eligible input on a compute-capable native provider. Eligible
input uses bounded integral modality values. CPU remains the provider
for other supported values, near-tie ROI labels and tiers without compute.
This provider is independent of the Folder viewport's CPU presentation.
The histogram's source and mode refusals still apply.


### `Available`

The feature's declared primary path can run on the resolved tier and its other
capability checks pass. No fallback is named because none is running.

Availability is not inferred from the presence of a WebGL2 or WebGPU API. It
uses the resolved tier and `Caps`, after the software-adapter decision and any
adapter fallback have completed.

### `Degraded`

The primary path cannot run, and the feature uses the specific fallback it
declared for this resolved tier. The declaration names that fallback.

A fallback may execute on the CPU, in a worker or through a lower-tier GPU
path. It must preserve the feature's specified result. It may trade latency or
throughput, but it must not quietly change the clinical answer. Pixel
arithmetic reuses `ocelli-pixel`, as HLD section 18 requires. A second LUT
chain behind a tier branch is not a fallback.

The existence of some lower-tier algorithm is not enough. If the feature did
not declare and test that path, its state is `Unavailable`.

### `Unavailable`

Neither the primary path nor a declared valid fallback can run on the resolved
tier. No fallback is named, no substitute algorithm runs, and stable error code
700 is the transport code reserved for this answer.

Unavailable is a feature-level result. It is not a poisoned wasm instance, a
fatal viewport state or evidence that tier resolution failed. A healthy tier C
session can have available CPU features and unavailable GPU-only features at
the same time.

## Decision order

For each feature invocation or presentation:

1. Read the session's already resolved tier and `Caps`. Do not probe an adapter
   again.
2. If the primary path is constructible and its other capability checks pass,
   report `Available` and run it.
3. Otherwise, if the feature declared a valid fallback for the resolved tier,
   report `Degraded`, name that fallback and run it.
4. Otherwise report `Unavailable` with code 700. Run no substitute.

This order does not rerun tier resolution and does not reinterpret its adapter
evidence. The resolver answers what the session can construct. The feature
answers what it can honestly do with that session.

## Shell presentation

The shell keeps an unavailable feature visible in an unavailable state. It
does not silently hide the control, leave a blank canvas or present a different
operation under the same name.

The user-facing explanation names:

- the feature
- the capability it requires
- the resolved session tier
- one truthful action available to the user

For a GPU-only feature on tier C, the minimum form is that the named feature is
unavailable because the session resolved tier C, followed by an action such as
using a GPU-capable session. An operator override may be offered only when the
existing resolver says that override is constructible. It is not a promise
that a failed adapter can be forced open.

Adapter names, renderer strings, failed request text and benchmark figures are
diagnostic evidence. They remain available to support tooling and logs, but do
not replace the clinical-facing explanation.

`Degraded` remains visible too. The shell identifies the fallback when that
knowledge changes expected performance or operation. It must not label a
degraded path as the unavailable fatal state.

## Stable transport deliberately stops at code 700

`ErrorCode::Unavailable` is already number 700 in Rust, TypeScript and the
registry. It carries no stable operands today. There is no conversion from
`ComputeError::Unavailable` to the core 32-byte `Record`, and
`ocelli-compute` does not depend on `ocelli-core`.

This story does not assign the record's three `u64` operands to a feature
identifier, required tier and resolved tier. It also does not invent numeric
tier encodings. F-101 built the real producer, ring and shell consumer. The
dependency-safe boundary conversion from `ComputeError` to the core record is
still unbuilt and has no scheduled F-ID. That design must choose the stable
identities and add cross-language tests together. Until then, producers keep
typed context in-process and must not encode ad hoc integers into the record.

See [errors.md](errors.md) for the code registry and current absence of a live
producer.

## Display filters

Image offers Denoise, Smooth, Sharpen and Gradient for Nearest
monochrome stacks. View adjusts strength. A local preview runs on
the native CPU. A DICOMweb stack uses the Wasm CPU canvas and
requires confirmed absence of stored padding. The catalogue records
these two CPU routes separately from the Tier A library kernel.
Callers without GPU compute can use the Rust CPU implementation.

Tiled views, Linear interpolation, applied presentation states,
segmentation composites, colour, video, waveforms and volume views
do not offer filtering. A working segmentation can affect multiple
cells. Turn filters off across that series before editing it.

## Segmentation display

Local acquired stacks and orthographic or oblique MPR display admitted
BINARY SEG, RTSTRUCT contours and surface outlines. Physical Tier A
WebGPU and Tier B WebGL2 can display an admitted opaque triangle mesh.
Tier C keeps planar display and reports that the 3D surface is
unavailable. An admitted DICOMweb overlay can outline a compatible
local MPR plane. A refused replacement preserves the accepted view.

## Segmentation editing and interchange

| Feature | Tier A | Tier B | Tier C |
|---------|--------|--------|--------|
| Working BINARY segmentation on an admitted local acquired stack | Available | Available | Available |

The native viewer owns the labelmap, source-frame mapping, composed
preview and DICOM SEG export in every tier. Fit, pan and ordinary zoom
in Nearest use the acquired-frame geometry for editing. The editor gives a named
unavailable answer in the one-to-one display, DICOMweb, MPR and 3D
views. RT Structure Set and Surface Segmentation have read-only
display controls.

Grow region uses CPU traversal in the native editor on all display
tiers. It follows four neighbours on the current slice by default.
Aligned stack adds the corresponding voxel on each adjacent plane
and requires compatible modality units. All affected slices share one
undo entry. The separate Rust compute API offers a Tier A GPU kernel
and CPU traversal for callers without compute.

The sphere brush, sphere eraser, stack growth and between-slice interpolation
require aligned in-plane grids and uniform projected IPP steps. Two-dimensional edits use
their acquired frame. The BINARY export uses each contributing
frame's own IPP, source reference and Slice Thickness. It reports
skipped segments without a display colour and maps source segment
numbers to the exported SEG's consecutive numbers. The same
annotation history controls visit committed segmentation edits and
marks in order.

A slice change while an edit is in flight sends the new slice's preview
under the revision the page still names. Once the native session has
committed the edit, it refuses that preview `seg-stale`. The page
waits for the edit to settle and asks once more under the revision the
reply carries, once for each slice and view state. Navigation, a
replacement folder or leaving the page ends the wait at once, and a
wait longer than 30 seconds ends in the named refusal, unless the view
state changed meanwhile, which asks again under the new key. A later
repaint of that viewport under another key clears the refusal. When a reply's
revision is adopted, the page redraws every shown viewport of the series
whose preview can carry an edit revision, so a picture drawn at the old
revision is replaced. That includes a second cell that cannot edit
because it is in Linear, 1:1 or under a presentation state. Tile, MPR
and remote cells never draw the edit. A second refusal is shown as a
named notice (F-313).

## Stack view, F-301

| Feature | Tier A | Tier B | Tier C |
|---------|--------|--------|--------|
| `createStackView` drawing a stack into the caller's element | Degraded, fallback the CPU raster | Degraded, fallback the CPU raster | Available |
| Colour invert on the stack route | Degraded, fallback the CPU raster | Degraded, fallback the CPU raster | Available |
| `clearCpuCanvas` | Degraded, fallback the CPU raster | Degraded, fallback the CPU raster | Available |

Every frame draws on the CPU raster whatever tier the session resolves, so
the view resolves no tier and makes no GPU claim. Its `drawing` reads
`"available"` with `route: "cpu"`, the route naming the fallback. Without
`OffscreenCanvas`, a module worker or `transferControlToOffscreen` the view
is unavailable on every tier: nothing is appended or started and every
`show` is refused `no-offscreen-canvas`, never drawn some other way. A
render worker that cannot start or bind, a closed pool or a page policy
that refuses the worker included, makes the view unavailable the same way:
its canvas is removed, `drawing` reads `"unavailable"` and every later
`show` is refused `render-worker-unavailable`.

## Local temporal viewing

On an admitted local 4D series the Time control is available in 3D and MPR. Supported WebGPU and WebGL2 devices render each timepoint in 3D. The CPU tier keeps the same time axis in MPR and reports 3D unavailable. Temporal fusion reports `temporal-fusion-unsupported`.

A verified local stack with multiple times and multiple slices shows both frame-rail controls. Each control preserves the other coordinate. Remote frames, waveform and MPR use their existing controls. A local series with a refused time mapping shows the ordinary scrubber and names the refusal.

## Ownership of the remaining work

| Work | Owner |
|------|-------|
| Stable feature identity, tier encoding and conversion to the boundary record | F-101 |
| Shell transport and tested actionable presentation | F-101, with the public API designed by F-100 |
| Each later feature's three-tier declaration and fallback tests | That feature's own story |

`VOLUME_3D` is full on tier A and tier B. It is unavailable on tier C.
`volume_ray_admission` returns `TierCUnavailable` before a sample is read and
writes no colour buffer. There is no CPU ray. That is D-07 applied to this
feature, not a new availability state.

ICC colour management is F-240's declaration. Tier C is full for the matrix
and tone-curve subset, through `ColorTransform::with_icc` and `map_into` in
`ocelli-pixel`. Tiers A and B are unavailable: `ColourLut::icc` still returns
`ColourLutError::Unavailable`, and a GPU route given a profiled frame reports
unavailable rather than drawing device RGB. The palette bake in
`ocelli-render` carries the frame's profile presence,
`IccProfilePresence`, and refuses a profile the subset accepted before any
texel is built, so no GPU route bakes device RGB beside a profile it cannot
apply. A profile the subset refused keeps the CPU route's own bytes on every
tier, which is deviation D-30, and is not a quiet second answer. The
refusals are named in `docs/lld/pixel-pipeline.md`.

The F-245 DICOMweb source path declares the same answer in every tier. QIDO
search, the WADO-RS instance fetch, bounded Part 10 UID reading and staging
run identically on the native parser in tier A, tier B and tier C, because the
path adds no pixel, geometry or render arithmetic and resolves no adapter.
Remote display is delivered through F-202's remote route in all three tiers:
Display draws the fetched instance through the browser decode and render
workers, the decode side stages, parses and decodes the body and transfers
the samples, and the render worker rasterizes on the CPU, and the route opens
no device and resolves no adapter, so the drawn answer is
the same one whatever tier the host resolves. The existing local
render path is unchanged, so its tier rows are whatever they were before this
story. No GPU fallback is introduced and no claim is made about unrunnable
hardware. The viewer's configured `connect-src` is an origin policy question,
not a tier question, and it is identical in every tier.

F-263 phase 1's measurement controls declare the same answer in every tier.
The circle ROI, height, spline ROI, livewire contour, ETDRS grid and drag
probe tools, and the saved kinds they add, run in the native process over
`ocelli-geom` and the held frame, so they resolve no adapter and are
available identically on tier A, tier B and tier C. The named unavailable
and refused answers: the plain angle's save is refused by name until a
cited plain angle code exists, the ETDRS grid and the drag probe are not
saved, spline and livewire save their evaluated ring and reload as freeform
marks, the B-spline refuses control point add and delete, and the
bidirectional group's withheld ruling stands, so on an image whose patient
spacing gate withholds the axes no group is written and the mark is counted
unsaved. The livewire cost follows the reference's rules. The P1-AC4 node
comparison against the pinned LivewireScissors was run and recorded in
`geometry.md`, and the queue and snapped-anchor divergence stays named, D14,
not measured.

F-284's eraser, sculptor and undo and redo controls declare the same answer in
every tier. The four are page JavaScript over the already-held frame and SVG
ink: the near test and sculpt push run client-side geometry on drawn points,
and the history store returns a new annotation state per call rather than
mutating the stored records in the page, so they resolve
no adapter and are available identically on tier A, tier B and tier C. They
are unavailable by name without the built `packages/core/dist`, the same
refusal the other F-263 controls declare, and the remote frame refuses them by
name, since a held remote frame carries no local mark document to edit.

The F-265 waveform route declares the same answer in every tier. The local
route reads and calibrates in the native process and draws on the page's 2D
canvas. For a remote waveform, the decode worker loads the waveform
module and sends it observations from the accepted parse. That module
produces the WFM1 record the render worker draws. A missing waveform
module produces a named load refusal. Neither path resolves an adapter, requests a GPU device or runs a
compute shader, so ECG display is available on tier A, tier B and tier C
alike, and the GPU-less CI browser job draws the same traces as an equipped
host. A waveform that the reader refuses is a named `waveform-` refusal,
not a tier answer. F-288 measured cornerstone3D 5.8.2's ECG viewport on the
same synthetic records. Its named differences are recorded in
`docs/lld/oracle.md`, section "ECG waveform comparison, F-288", and in the
More page's F-265 row, and the comparison adds no tier answer of its own.

F-257 study search is independent of the graphics adapter. Each reading
cell uses the existing DICOMweb stack renderer for the resolved tier. A
compatible local viewport can remain visible alongside a remote reading
cell. A group containing remote geometry has the existing positional-link
refusal.

F-260 Checks is available on tiers A, B and C. The Checks module reads
a local Part 10 file in a temporary worker or receives observations
from the DICOMweb image's retained parse in its decode worker. These
requests run without a graphics adapter. A released remote waveform
parse, missing worker or Checks assets, or an exceeded report limit
produces a named Checks refusal. The report's
scope and worker ownership are described in
[DICOM ingest](dicom-ingest.md#browser-checks).

F-241 uses the same CPU colour conversion on every tier. The browser
library relies on WebCodecs for H.264 and HEVC, with playback depending
on the codec and readable output formats the browser exposes. The macOS
folder viewer uses VideoToolbox hardware for eligible local sources,
including the observed Main 10 inputs, and the Linux folder viewer uses
direct VA-API VLD for eligible local sources, with an ordinary Linux build
reporting `none` when the libva development files are absent. Unsupported
native formats use
the portable worker route when it can supply the required planes. F-242
provides MPEG-2 through a Rust decoder. S50 still needs to verify
Main 10 frame identity in the browser library. The measured browser colour divergence
remains in `docs/lld/pixel-pipeline.md`.

F-283's four showcase controls declare the same answer in every tier.
Rotation and the magnify lens are page JavaScript over the already-held
frame and the page's own mapping: the wheel steps 10 degrees per notch and
the drag sets the absolute rotation from its drag-start state, and the lens
re-renders its disc from the drawn grey bytes with nearest sampling only,
radius 125 and factor list 1.5 to 5 in 0.5 steps, the reference's own
numbers at the 5.8.2 pin. Slice intersection and the overlay grid send one
`POST /link` body whose source lines carry the `cut` and `grid` purposes,
and the native process computes the segments through `ocelli-viewport`'s
link geometry, so none of the four resolves an adapter or runs a GPU pass
and all are available identically on tier A, tier B and tier C. The named
unavailable answers: the lens is not available on a remote frame, a
waveform, an MPR mode or tile mode, and in a Linear cell it refuses with the
named linear-unavailable sentence, hiding when its cell switches to Linear
and showing again on Nearest, and it never draws from the target raster.
The two link toggles are not available in an MPR mode, because the volume
worker draws the cell's plane, and a remote-owned cell refuses them by name
as a source. MPR cells rotate through the volume worker's camera, and a
turned plane is fitted whole in its cell.

F-203's orthographic and oblique MPR in the showcase declares its three tier
states on local and bounded DICOMweb series. Tier A and tier B are `Available`
through `RenderGraph::show_ortho` and the shared stack pass, the presence
mask beside the texture in the same upload. On wasm32 the device opens on a
fresh adapter the browser answers with, refused unless the fresh adapter's
facts, full limits and full feature set match the resolved candidate's, and
the tier resolves once per worker, so an MPR cell's bind never runs a second
detection. Tier C is `Available` through `present_cpu_plane` into the cell's
own slot, with the same named-plane and oblique answers the F-X004 contract
declares. A sheared or tilted stack is refused as a volume source before any
plane is read, on every tier, and so is a series carrying a VOI LUT Sequence,
`voi-lut-sequence`, F-314, because no tier applies a VOI LUT table to a
volume plane. A displayed single-frame DICOMweb image can
enter MPR through the same volume worker. The route validates complete
instance membership and each returned identity, keeps at most two upstream
operations live, and reuses the selected instance without fetching it again.
A malformed or over-budget series keeps the remote stack visible and permits
a new entry. The two bench subjects
`viewer.mpr_first_plane` and `viewer.mpr_plane_step` are registered in
`tools/bench/subjects.json`, and no timing is claimed.

F-252's linked patient-point cursor declares full on all three tiers. The
cursor's own geometry and drawing are attribute-only: they read no pixel,
create no device and resolve no adapter, and they draw the full-span lines and
the point on a DOM layer through `@ocelli/core`, so the answer is identical on
tier A, tier B and tier C, the reasoning the attribute-only paragraph above
states. A named MPR target's plane step is F-203's own route and inherits its
tier row unchanged, refusals included: on tier B a plane over
`max_texture_dimension_2d` refuses `OrthoError::Upload` by name and keeps the
last plane, and the cursor is then not drawn on that cell by the commit rule,
and on tier C the step runs through `present_cpu_plane`. The stack route
answers in the native process. Into the volume worker go a pixel index, a
patient point, a UID text and viewport numbers, and out come a patient point,
a UID text, per-target page positions, refusal names and indexes, so no pixel
crosses the boundary on any tier. A headless run resolves tier C, and the
browser rows in `examples/folder-viewer/tests/browser/cursor.mjs` record the
tier the run resolves and claim no other.

## What this contract does not build

- A CPU volume renderer. F-X003 draws the stack in `CpuRaster`. F-X004 presents an MPR plane through that raster from the existing reslice samples. Volume rendering on tier C stays unavailable and this file adds no CPU ray.
- A feature enum or registry for work that has not landed.
- Stable unavailable operands or numeric tier encodings.
- A `From<ComputeError>` conversion or a new crate dependency.
- Shell copy, a boundary event, a disabled control or its exact wording.
- Pixel, LUT or geometry arithmetic.

There is no fixture or code test in this story because it changes no executable
behavior. The conditional test rows in the approved plan apply only if stable
operands are introduced, and they are not introduced.

## Rendered image capture and grayscale presentation

F-258 gives the Documents menu one explicit rendered Secondary Capture
action. Local stack capture copies the settled image canvas, and a
remote stack or volume worker sends one completed DICOM document. Tier
A republishes its exact settled row in the same turn as its capture
copy, and refuses replay while another bound surface needs a draw.
Tier B copies the viewport's final per-cell bitmap. Tier C can capture
the stack and acquired or MPR planes, with slab and 3D unavailable.
The view's source and successful canvas extent must still match before
encoding. Video, waveforms, fused views, 3D segmentation surfaces and
unsettled views have named refusals. Volume capture retains bounded
source references beside the voxels. Ordinary construction can
release those references under residency pressure while keeping the
displayed image. Later explicit capture names the missing reference.
Detached fusion counts the previously held references toward its
combined cap and preserves existing owners on budget refusal.

Load document also accepts the scoped Grayscale Softcopy Presentation
State of the selected local grayscale frame. The same canvas rules
capture its applied crop, display values and pixel aspect when the exact
ratio fits DICOM integer storage. Pixel-coordinate graphic ink remains in
its separate display layer. Reopening a local single-frame grayscale
Secondary Capture uses its pixel aspect for display fit.

Export GSPS in Annotations writes the admitted window, polarity and
pixel aspect of one settled, fitted local grayscale frame through the
native writer. The browser checks the selected frame and display revision
again before publishing a download. The native path refuses padding and
manual inversion when reflecting quantised bytes would differ from
the GSPS presentation LUT for a stored sample.

The standing viewer browser gate runs these document controls with
independent pydicom readback. It exercises CPU volume capture by
default. Set `OCELLI_F258_TIER=A` or `OCELLI_F258_TIER=B` on an equipped
host to run that volume control on the actual GPU tier.

F-332 puts File timing and Custom FPS in the Playback ribbon beside the
speed control. File timing is the default. It is shown disabled when the
displayed step has no same-file Frame Time or same-stream video interval,
and the existing line names the slider. A cross-file, cross-viewport or
invalid-timing step uses the saved custom rate for that step without
changing the preferred mode or writing the preference. The preferred mode
is session-only and returns to File timing on reload. The saved play rate
keeps its document and legacy keys and its 10 fallback.

The View sidebar previews chunk cost for a complete 3D volume with a
ready pyramid on WebGPU and WebGL2. The estimate includes the selected
padded cells and indirection grid. Apply is subject to the resolved
device's usual admission rules. The CPU tier reports 3D volume
unavailable, with no estimate.

## Showcase workflow verification

Each More leaf declares a source and named action tied to its permanent
browser case. The preflight checks all declarations against the staged
allocations and exact registered scripts before launch. The inventory
then verifies the direct command log, before and after release assets,
enabled control and settled result, and reads the More page served by
the same release viewer.

The hosted Ubuntu scope runs CPU and tierless workflows and records
which named GPU outcomes remain unmeasured. It uses locally generated
MPEG-2 ES and TS fixtures with an independently verified 60-frame
manifest. Both equipped profiles require the complete set of physical GPU
cases, the approved Chrome stable identity for their platform and the
approved corpus for the MPEG-2 Scrubber input. The release viewer's
`--native-video-capability` line, checked against
`native-video-hosts.json`, picks the profile (F-310, D-38). The host table
names `videotoolbox` for Darwin, `vaapi` for Linux and `none` for Windows,
and an equipped Linux host refuses a viewer reporting `none`. The
`equipped-native` profile runs 62 commands on macOS and Linux and requires
a separate native AVC and Main 8 HEVC Scrubber receipt. F-311 still needs
Linux receipts for the two original 64 by 64 HEVC streams. The
`equipped` profile runs the 61 portable commands and seals
`video/native-scrubber` and its four cases as unavailable by name, so the
native workflows read as unavailable on that host rather than pending.
Browser-library Main 10 remains a separate open qualification.
