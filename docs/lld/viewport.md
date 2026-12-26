# Viewport

**F-IDs that contributed:** F-045, F-046, F-047, F-048, F-049, F-050, F-052, F-053, F-101, F-X003, F-X022, F-054, F-055, F-X004, F-209, F-224, F-274, F-280, F-203, F-252, F-246, F-283, F-253, F-255, F-254, F-256, F-251, F-261, F-257, F-300, F-301, F-305, F-323, F-324, F-325, F-328, F-127, F-136, F-137, F-138, F-154, F-155, F-156, F-157, F-147, F-148
**Last updated:** 2026-12-26

`View` in `crates/ocelli-viewport` is the stack camera. It does not draw.
`RenderGraph::set_view` uploads the CSS matrix `View::camera_matrix` returns
plus the device pixel ratio, twenty floats in one 80-byte uniform.
`Presentation` in the same crate holds the LUT chain and the
colormap. It does not draw either. `apply_placement` stores the
displayed spacing and the measured index shift on that view. It does
not draw.

## The types

| Type | What it is |
|------|-----------|
| `View` | Pan, zoom, rotation, the two flips, column and row millimetres, and the column and row index shift |
| `Zoom` | A scale about the fitted centre. Not a bare `f64` beside `Radians` |
| `Radians` | A clockwise angle on the y-down canvas |
| `ViewError::PanZ` | `Pt<Canvas>.z` was not zero. The stored pan is unchanged |

## The mapping

Image space origin is the top-left corner of texel `(0, 0)`. The centre is
`(columns / 2, rows / 2)`. A point moves in this order.

1. Spacing scales the offset from the centre. Column millimetres scale x.
   Row millimetres scale y. Zero is kept and is not replaced by 1.
2. Flip reflects about the centre.
3. Rotation is clockwise on the y-down plane. A quarter turn sends
   `(dx, dy)` to `(-dy, dx)`.
4. Scale is `fit_scale * zoom`.
5. Translation is the letterbox anchor, then the pan, then the index shift.
   The shift is axis-aligned in canvas pixels. It is
   `shift_col * column_mm * scale` and `shift_row * row_mm * scale`.

`fit` sets pan to zero and zoom to 1. It keeps rotation, flip, spacing and
the index shift. The scale is the largest one that places the axis-aligned
bounds of the transformed image inside the canvas. The leftover margin is
split equally on that axis. Before the first `fit`, the anchor is the image
centre and `fit_scale` is 1, so a default view at spacing 1 is the identity.

`camera_matrix` is the inverse of that map, column-major `f32`. The fragment
shader divides the device position by the device pixel ratio first, then
multiplies `(css_x, css_y, 0, 1)` by it and truncates with `i32` toward
zero. A zero spacing on one axis keeps the other axis and that axis's shift.
That axis is scaled before the squared length. A map with no extent writes the image centre. A coefficient that does not
narrow to a finite `f32` writes that same centre. A determinant that
overflows is inverted from the basis scaled by its largest entry. No path
writes a non-finite value. Narrowing `f64` to `f32` is ties-to-even.
It is not a Rust `as` cast.

## Canvas, index and world

`canvas_to_index` and `index_to_canvas` use the same f64 composition.
Image x and y are the index plus one half. DICOM PS3.3 C.7.6.2.1.1 puts
integer column `i` and row `j` on the pixel centre, and image space stores
the corner of texel `(0, 0)`. Index `(0, 0, 0)` stays Image Position Patient.
The half texel is not added in millimetres.

`canvas_to_world` reads rows and columns from the `ImagePlane` and then
applies `ImagePlane::index_to_world`. `world_to_canvas` is the inverse.
A display map that is not invertible returns `CoordinateError::Singular`.
The rank-one fallback inside `camera_matrix` is not a measurement.

`Pt<Canvas>` stays in CSS pixels. A device coordinate divides by the same
dpr as `device_extent` once, through `css_from_device`, before this mapping.
`View` does not store device pixels. The GPU camera uniform stores that CSS
map and the same ratio. The fragment shader divides a device-pixel position
by the ratio before the CSS multiply. The 96-byte state copy below keeps a
64-byte camera matrix and does not grow to match the GPU uniform.

In the packaged CPU stack, `petInterpolation: "linear"` lets a
monochrome PT frame use an effective raster DPR of
`min(requestedDpr, 1)`. The render worker selects the sampler and ratio
for the frame it presents. Fit, pan, zoom and overlay coordinates use the
same CSS extent at either raster resolution.

## Commands and the ring

`StackViewport::apply_commands` parses the whole little-endian buffer before
it writes. The envelope is `[u16 kind][u16 viewport_id][u32 payload_len]`
and then the payload. Kind 0 is invalid. Ids 1 to 11 are Fit, Pan, Zoom,
Rotate, FlipHorizontal, FlipVertical, SetWindow, ApplyPreset, SetInvert,
SetColormap and Scroll. A structural or semantic failure, including
`SetWindow` on a VOI sequence, leaves the view, the presentation and the
scroll unchanged. The limit is 64 commands and 4096 bytes.

`write_state` copies 96 bytes. Camera is at 0, centre at 64, width at 68,
slice at 72, count at 76, flags at 80, and three zero words at 84. Flag bit
3, value 8, means refining. `EventRing` keeps 256 events. Kind 6 is
Presented. Its payload is generation, drawn width, drawn height and flags.
The drawn extent is the reduced grid during interaction and the full device
on settle. A full ring drops the new event. `copy_pending` writes a 16-byte header whose
first word is the pending count, then the events in order, and advances.
Cache kinds 1 to 5 and 7 are not produced here.

## What the GPU stores

Registration writes an 80-byte `DeviceCamera` at group 0 binding 2. The
first 64 bytes are the identity CSS matrix. The next four floats are the
scale. `.x` is the device pixel ratio `1.0` and the rest is padding.
`set_view` takes the CSS matrix and a ratio, replaces those 80 bytes, and
sets `Dirty.camera`. It does not write the VOI uniform, the colour uniform,
the stored texture or a brick. `uploads`, `lut_uploads` and `brick_uploads`
stay put. The shader divides the fragment by the stored ratio before the
CSS multiply. A fragment outside `[0, columns)` by `[0, rows)` writes
`(0, 0, 0, 1)` and does not run `lut_chain`. A negative coordinate is
rejected before `i32` truncation, so it does not select texel 0.

The vertex shader stays the full-target triangle. The pipeline is compiled
at graph creation. There is no mid-frame compile. Device-loss recovery drops
the uniform and keeps the CSS matrix and the ratio. `rebind` writes them
into the new 80-byte buffer. The viewport state readback stays 96 bytes.
Its camera field stays the 64-byte CSS matrix at offset 0.

## Tiers

Tier A and tier B sample through the same fragment module. `RenderGraph::new`
returns `TierCUnavailable` and does not draw on CPU. `CpuRaster` draws tier C
with `View::canvas_to_index` and `LutChain`. Grey and Stops use the existing
preset tables. Palette and RGB use `ColorTransform` when the decoder reports
a supported space. ICC and any other unsupported space report unavailable.
Interactive and idle cost are unmeasured. No representative GPU-less host
was available.

## Presentation

`Presentation` holds a `LutChain` and a `Colormap`. A preset or `set_window`
rebuilds stage 2 through `VoiTransform::new` and keeps the modality transform,
the presentation evidence and the output range. `soft_tissue` is centre 40
and width 400, `LINEAR`. `lung` is centre -600 and width 1500. `bone` is
centre 300 and width 1500. Both of those are `LINEAR` as well. None of the
three adds a formula.

A preset on a modality LUT sequence returns `PresentationError::Sequence`.
A manual window keeps that modality sequence, because the rebuild clones it.
A preset or `set_window` on a VOI LUT sequence returns the same error before
a new window is built. The chain, photometric interpretation, evidence and
colormap stay as they were. `set_invert`
stores an explicit `PresentationLutEvidence::Shape` and rebuilds the chain.
An explicit shape is not combined with `MONOCHROME1`. `set_colormap` stores
`Grey` or `Stops`. A window change does not change it.

One match in `ocelli-render`, `colour_lut_for`, maps `Colormap` to `PresetId`
and calls `ColourLut::preset`. This crate does not depend on `ocelli-render`
and does not call `set_voi` or `upload_stored`.

Tier A and tier B consume the rebuilt chain through the existing VOI uniform.
Tier C runs the same `LutChain` inside `CpuRaster`. A colormap indexes the
same preset bytes through `map_preset_into`. The display value is not clamped
before that index. ICC stays unavailable.

## Window choice ownership in the folder viewer shell

The folder viewer page commits every window choice through one entry point,
`chooseWindow`, which owns the per-viewport choice epoch `windowChoice`, the
commit rule, and the linked copy. The commit rule is the viewport's load
token, the choice epoch and no live draft, taken after the entry point's
reply passes its staleness check. The image-identity and view-index terms
are deliberately absent: a window choice belongs to the viewport, as
cornerstone3D 5.8.2 keeps VOI as a viewport property across the stack index
(`StackViewport._getInitialVOIRange` returns the viewport's own range before
the new image's window is read), so a choice held across an image move
commits onto the image the viewport shows now. This holds on a local cell.
On a remote cell, the frame relay re-applies each accepted frame's own
window at the frame, so the cell draws each frame at that frame's window
and a window drag there lasts only until the next frame step. The routed
setters are the
W/L drag commit, a preset or file row, Reset's window part, a linked copy
and the region window. The pump and the pooled series window are declared
setters rather than routed callers, because the pump's draw is not a choice
and the series window is a pooled answer with its own shared job. Every
window-field write outside the entry point's commit block is a declared
reset tied to a load token, an image change, or, for the draft the remote
activation clears, the remote activation itself, and the page contract's
census test counts them. A refused choice leaves the state and the shown
image alone and names the refusal in the sentence line of the active cell
only, and the drag path alone repaints a refused commit from the committed
state's cached grey. The remote window choice is folded into the same entry
point: on a viewport whose remote field holds, the entry point dispatches
F-202's packed batch and the choice commits at the dispatch, never on a
worker acknowledgement. One epoch governs the window choice: the batch
carries the entry point's `windowChoice`, captured at queue time, and the frame
flush drops the batch when that captured epoch no longer matches the
viewport's, so the entry point's bumps are what the flush gate reads.
F-202's own per-batch `choice` stays the retirement identity of the dispatch
mechanics beside it and compares no window state. Invert is not a window
choice: it bumps no epoch and travels with no copy.

## Interpolation mode ownership in the folder viewer shell

The folder viewer page owns the display interpolation mode per viewport,
F-246. The committed mode is `0` Nearest and `1` Linear, with the trial
choice a successful current draw commits beside it. A remote owner carries
the mode through F-202's batch as an `interpolation` and
`interpolationGeneration` pair: the page increments a per-owner interpolation
generation, the trial waits to ride a batch, and the batch records the trial
it actually sent, so a terminal worker refusal restores the selector from the
failed generation alone and never rolls back a newer intent. The render
worker applies the mode through the CPU raster's interpolation setter and
publishes once through its owned canvas. The mode joins the page's grey
cache key as its tail word, the mode and the unrotated target extent, so a
mode change cannot serve the other mode's reply. The selector hides on an
F-203 MPR cell whose plane the volume worker draws and returns on Stack with
the committed mode. A Linear target above the preview's own cap, 8192 by 8192
device pixels, refuses before the geometry changes: the zoom that would
exceed the cap is not applied, the cell keeps its last usable frame, and the
named refusal is shown. A view that derives no display request, a Nearest
among them, is never refused by that cap. On the native route the mode rides
the `/preview` request's three optional display headers, all three present or
all three absent, and the display reply reports the target extent beside the
source extent, which `FrameFacts` never overwrites. F-246 changed nothing on
the GPU route: the stack pass takes its mode from F-194's
`RenderGraph::set_stack_interpolation`, written into the camera uniform's
spare lane `scale.y`, and the folder viewer's display route does not drive
that setter.

A DICOMweb reading cell owns its selected instance and worker pair by
viewport identity. The workspace admits two committed cells and one staged
replacement. Replies resolve against the pair that produced them. The
commit swaps the surface after its matching physical presentation. The
other cell retains its camera, window, selected frame and remote MPR
residency. Closing a reading cell retires its own generation. The ordinary
workspace release retires every remote source. Position linking keeps the
existing compatible-local-geometry requirement.

Two rules beside the commit block complete the record. The tile rule stated
beside the page's AC15 skip paints a settled tile once: a tile whose drawn
key already names the state it would draw is left alone, and that invariant
is re-established at every canvas reset, of which the page has three, the
two inside `paintTiles` and the fault path's `showFault`, which clears the
drawn key and image beside its 1 by 1 resize. A window trial carries its
own abort controller rather than the pump's signal, because every
`showIndex` aborts the pump's signal and an invert press or a newer
choice's own draw must not drop a trial the commit rule still owns.

## Scroll

`StackSequence` holds `FrameKey` values in the order the caller stored them.
It does not read image position, instance number or slice location.
`scroll_by` adds a signed delta and clamps to the list. It does not wrap.
An empty sequence has no index. `samples_for_upload` calls `ImageCache::get`
for the selected key only, with the `FrameSource` of the bytes and metadata
the caller now holds. A hit returns the frame's own samples. A miss is
`NotResident` and returns no neighbour bytes. A frame held under the key from
other bytes or other metadata is `Stale` and has been removed by the lookup.
An empty sequence is `Empty`.

Prefetch radius is one. `prefetch_keys` is the index minus one and the index
plus one, when those indices exist. It does not decode and it does not
upload. `ImageCache::contains` is the probe that does not refresh a
neighbour. A prefetch insert does not set `Dirty.slice`. This module does
not edit the render graph.

Tier A and tier B upload the selected samples through the existing stored
texture path. This module does not draw. Tier C selects from the host
cache. `CpuRaster` is the draw. This module still does not call it.

## Placement

`frame_shift` places the displayed frame on the reference image position.
The reference is the first frame of the stored sequence. Image position
does not reorder that sequence. Orientation, spacing and dimensions come
from the displayed frame. The column shift is the inverse `x` of
`ImagePlane::index_to_world`. The row shift is the inverse `y`. The `z`
component is not a canvas translation.

PS3.3 C.7.6.2.1.1 is that existing function. This module does not write a
second dot product. A zero spacing on a singleton axis contributes no
shift. The `1.0` that keeps the matrix invertible is not a pixel size.

`apply_placement` stores the displayed column and row millimetres through
`set_spacing`, and the two shifts through `set_index_shift`. Imager pixel
spacing is not an argument. Gantry tilt is not an argument. A sheared
stack still returns a shift, because the positions already carry it.
`Volume::assemble` is not called.

Tier A and tier B upload the shift inside the camera matrix F-045 already
writes. This module does not draw and does not edit the render graph.
Tier C computes the same two numbers. `CpuRaster` samples with that view.

## Snapshot

F-050 stores the camera inputs, the display area and the presentation as
versioned UTF-8 JSON. The magic is `OCS1` and the only version this crate
reads is `1`. A reader refuses every other version and every field that
version does not name. The record does not store the inverse camera matrix.
`View::camera_matrix` remains the only derivation. Scroll, the selected
slice, the loading, error and refining flags, the generation and the device
pixel ratio are runtime state. A restore leaves them where it found them.

`StackViewport::snapshot` returns the bytes. `StackViewport::restore`
decodes the whole record, rebuilds the chain through `LutChain::new`, and
then assigns the view, the presentation and the CSS grid. A refusal assigns
nothing. An unfitted record uses the image centre and a fit scale of one.
A fitted record keeps the stored anchor and fit scale and does not call
`fit`.

A modality or VOI LUT sequence is stored as that sequence. It does not also
carry the rescale or the window the sequence overrode. A declared LUT entry
count of zero means 65,536 entries, DICOM PS3.3 C.11.2.1.1, and `values`
carries the resolved entries. Presentation evidence stays absent, an
explicit shape, or a sequence. Absent on `MONOCHROME1` is not stored as an
explicit inverse. DICOM PS3.3 C.11.6 names the two shapes.

F-300 names one optional version 1 field, `voiBinding`, written only beside
a VOI LUT Sequence item. It records the frame the item belongs to, the stack
`index`, the stack `epoch` and the frame's `content` identity, and the window
kept under the item, `center`, `width` and `function`. `content` is a `u64`
carried as canonical decimal digits, because a JSON number is exact in
JavaScript only to 2^53, and a reader refuses a sign, a leading zero, any
other character or a value past 2^64 - 1. The Rust reader and the TypeScript
`parseSnapshot` both name the field and still refuse any field version 1
does not name. `StackViewport::snapshot_bound` writes it and
`StackViewport::restore_bound` reads it. The session installs the item on
restore only when the named frame, by index, epoch and content, is the one
displayed, and keeps it on that frame's cache entry. Otherwise it strips the
item and puts the recorded window in its place. An item with no binding names
no frame, so it is stripped to the window on screen, and the restore refuses
`ChainUnavailable` when there is none. A table no frame owns is never
installed.

`Presentation::install_voi_lut` makes a VOI LUT Sequence item stage 2, PS3.3
C.11.2, replacing a window or another item and keeping stage 1, the
photometric interpretation, the evidence and the colormap. The chain's
output range becomes the item's declared `0 ..= 2^bits - 1`, so stage 3
reflects about it. While an item is installed `set_window` and
`apply_preset` refuse `Sequence`. `remove_voi_lut` puts a caller's window
back, normally the one the item replaced, and does nothing when no item is
installed. The render session's `accept_voi_lut` installs a wire only for
the displayed commit, by index, epoch and content, keeps the table on the
cache entry that answers for that frame's content id, columns and rows,
leaves an entry a prefetch replaced under the same key untouched,
reinstalls it on a resident show and drops the
installed table at every commit and at a show of a frame without one. A stale
identity, a wrong ticket or length, or a refused wire leaves stage 2, the
bitmap and the readback as they were.

The wasm exports are `snapshot`, `snapshot_error` and `restore_snapshot`.
`snapshot` copies a byte vector and returns an empty vector on refusal.
`snapshot_error` is the last encode code. Zero means the last snapshot
succeeded. `restore_snapshot` returns zero on success and the error code
otherwise. `packages/core/src/snapshot.ts` reads the magic, the version and
the codes from `generated.ts`.

The record is the same on tier A, tier B and tier C. Taking it does not
open a device and does not upload a texture.

## Orthographic planes

`RenderGraph::show_ortho` takes a host `OrthoImage` from `Volume::reslice`
or `Volume::reslice_oblique`. It does not sample the volume. `present_plane`
walks the samples. Tier C
returns `OrthoError::TierCUnavailable` before that walk and before a buffer
is allocated. Under `Background::Refuse` an `Absent` sample returns
`PlaneIncomplete`, and `upload_stored` is not called, so `uploads` and the
previous texture stay. Under `Background::Mask` every texel is uploaded,
the absent ones with the route's placeholder value, a value inside the
route's accepted range, and a presence mask of one
byte per texel rides the same upload, at group 1 binding 2 beside the
stored texture and the colour table. The shared stack fragment shader
applies the mask after the LUT, so an absent texel draws display byte 0
under any window and under invert. A non-orthographic upload binds an
all-present mask. A complete plane uploads its `Present` `f32` values
through the existing stack pass. Windowing stays `VoiParams` and the
existing VOI shader. `show_ortho` adds no pass variant and no sampler in
WGSL, and the mask is read with `textureLoad`.

Tier A and tier B share that upload. The stored format stays the existing
choice. `show_ortho` does not draw a plane on tier C. `present_cpu_plane`
copies the same `reslice` and `reslice_oblique` samples into `CpuRaster`.
It does not upload and it does not resample. Under `Background::Refuse` an
absent sample or a raster refusal writes nothing. Under `Background::Mask`
the absent texels enter the raster as the placeholder value, and the
background is applied after `raster_into` from the raster's own
source-to-device mapping. The mask is not a second GPU upload.

The showcase consumer is the folder viewer's Images page. Its volume worker
owns each MPR cell's canvas. On the GPU tier a cell's plane and slab rows
take turns binding that same canvas as the reader changes thickness. For a
plane request the GPU arm uploads and draws through
`show_ortho` on tier A and tier B, with the plane fitted to its cell from its
first draw through the plane camera the cell's facts aspect names, and the
tier C arm draws `present_cpu_plane` into the cell's own slot and publishes
the presented bytes into the cell's canvas. The worker's module loads lazily
at the first MPR mode. On wasm32 the device opens on a fresh adapter the
browser answers with at bind time, refused by name unless the fresh adapter's
facts, full limits and full feature set match the resolved candidate's, and
the tier resolves once per worker, the adapter `resolvedTier` kept stored for
the open, so a GPU bind never runs a second detection.

Local and DICOMweb series use that same worker. A remote cohort is shared
by its waiting cells, independently of their canvas generations. The selected
instance's retained multipart snapshot is staged once, and missing instances
are retrieved against the complete bounded inventory. Every body carries its
expected Study, Series and SOP Instance UID through the bulk adapter. The
worker validates those identities before geometry and decode. A remote stack
remains visible until the matching first presented plane, and a failed entry
returns to that stack. Leaving the final recipient aborts retrieval and drops
only that cohort's pending bytes. A new remote Display retires a previous local
MPR hold before its plane controls can target the new source.

## Between-slice acquired MPR

A cell holds the ordinary acquired stack index while its Between slices
control sends an independent spatial index in half-slice steps. The worker
supplies the seed from the shown acquired plane. Inputs share the existing
plane send slot. The readout takes its index, patient origin and projected
position from the matching worker reply. The ordinary index comes back
when the control is cleared. A source handover clears both the pending
request and the displayed snapshot. Stack interpolation retains its own
selector and lifetime.

## Thick slab

`RenderGraph::show_slab` takes a host `SlabImage` from
`Volume::slab_samples`. It does not sample the volume. `present_slab`
refuses tier C before it reads the image. An uncompiled blend, including
labelmap edge, returns `BlendUnavailable` before the image is read and
does not draw composite. A dimension above the device 3D limit returns
`ExtentUnavailable` and does not upload a clipped image.

A present pixel is drawn by one of the four slab pipelines. An absent
pixel discards. A bound surface clears to black. An unbound pass keeps
the previous colour at an absent pixel when it loads the attachment, as a
later pass on a shared target does. Tier A and tier B share that
shader, and slab staging leaves the stack upload counter alone.

The showcase offers MIP, MinIP and average at a nonzero thickness. At
zero it draws the ordinary MPR plane. Tier C refuses a slab by name and
keeps the last drawn plane. The page restores the drawn snapshot and its
planar turn when the newest plane or slab request is refused.

## Segmentation display in the folder viewer

The local acquired path keys its overlay to the stack view and uses the
selected frame's source identity and affine. The local MPR path keys
the selection to the cell generation, resident source and overlay
revision. A fetched DICOMweb overlay binds the same revision with its
requested Study, Series and SOP Instance UIDs. Raster labels use the
categorical grid in patient space.
Contour and mesh intersections use the displayed patient plane. The
3D mesh uses the local volume cell's orbit, pan, zoom and resize
controls. A refused or stale replacement preserves the accepted view.

## Volume camera in the folder viewer

The 3D row shares the volume worker's cell and source generation with the
plane and slab. A request carries azimuth and elevation in degrees,
image-plane pan in millimetres and a positive zoom. The worker fits the
camera at the current device extent. The visible surface moves only
after the ray row and its initial brick set have been staged. A refused
draw restores the prior surface owner. Camera facts name the applied
residency and frame. The viewport uses that identity to discard a late
reply after the source changes.

**3D appearance** belongs to the committed 3D cell. Its volume worker
request carries the cell generation, series and residency plus one
tagged change. The page keeps the previous controls until the
matching worker reply confirms presentation. The worker holds the full
applied set and restores it before a subsequent draw if a staged
change is refused. Resize and device rebind use that same set for the
retained cell and residency. A new residency or **Reset appearance**
starts with Flat opacity, Grayscale, ambient 1, diffuse 0 and no clips.
A camera reset leaves appearance alone. Stack and MPR own their own
display controls and window state.

## Fusion pane

A settled acquired or named MPR plane can own the single fused row. It
keeps the base plane's spatial grid and fits the output by physical
spacing. The base and overlay controls each have a window, function,
invert, opacity and palette. Only a reply for the current generation,
source pair and ticket can publish controls and readiness. Its result
includes each source's absent-sample count and the fitted device rectangle.

A pointer probe maps its fitted output pixel to a patient position and
reports the available stored values independently. Named refusals keep the
last applied controls. A refused resize retains the committed extent for
retry. Close releases the pair and re-shows the base plane. If a local
member file is found changed and forgotten, the page releases the exact
pair, withdraws its probes and retires the affected plane owner. A
detached overlay's retirement leaves the ordinary base available.

## Slice sync

`SyncScene` keeps one patient point across viewports that share a
`FrameOfReferenceUID`. The UID is the existing `FrameOfReferenceUid` string.
Comparison is `link::same_frame_of_reference`, described below, so the rule
lives in one function. A trailing space is a different UID. The scene does
not parse it and does not trim it.

`register` stores one slot, or replaces the slot with the same `u16`. It
does not move a peer. `set_point` looks up the source. A missing source or
a missing source UID is `SyncError::Unavailable`, and no slot is written.
Every slot whose UID equals the source UID receives
`HeldPlane::index_through_point`. A different UID stays. A missing peer UID
stays, and that case is not an error. Any same-UID plane that refuses the
point refuses the call before a slot is written.

The change list is registration order. An index that compares equal under
`==`, including the two zeros, is omitted and is not rewritten. `Ok` of an
empty list is a successful no-op. The anchor stays the world point of index
0. The normal and the spacing stay. The geometry is the volume function, so
tier A, tier B and tier C store the same index. This crate creates no
device.

## Linked viewports

`link` holds the geometry of linked scroll and reference lines over a list of
planes that need not be uniformly spaced, which `SyncScene`'s `HeldPlane`
cannot describe, and the stack cursor a patient point drives: its projection
`point_on_plane` into patient space, its inverse projection `locate_on_plane`
back onto a plane, and the nearest-slice scan `nearest_slice_to_point` that
picks the slice the point names. F-209 added the link geometry and F-252
added the cursor. The module is `no_std` with `alloc`, holds no state
and creates no device.

The folder viewer copies the source's numeric window pair and resolved VOI
function, as cornerstone3D 5.8.2's `voiSyncCallback` sends `voiRange`.
If a monochrome source's record names no usable pair, the other viewports
keep their window.

- `same_frame_of_reference(Option<&FrameOfReferenceUid>,
  Option<&FrameOfReferenceUid>)` is true only when both are `Some` and equal
  as strings. PS3.3 C.7.4.1.1.1 says the UID uniquely identifies a Frame of
  Reference for a Series, that several series in a study may share one, and
  that all images in a series that share the same UID are spatially related.
  The sentence on spatial relation is scoped to a series. Linking two series
  rests on the UID identifying one Frame of Reference, as cornerstone3D
  5.8.2's `getFrameOfReferenceUID()` equality does. A missing UID links
  nothing, not even to another missing one. `FrameOfReferenceUid` is
  re-exported here so a caller needs no dependency on `ocelli-volume`.
- `closest_coplanar(source, shown, stack)` is the index into `stack` whose
  Image Position (Patient) is nearest the source's, by Euclidean distance in
  millimetres, with a strict `<` so a tie keeps the lower index. It is
  `LinkError::NotCoplanar` when `abs(dot)` of the source normal and the shown
  target normal is not above `COPLANAR_DOT`, 0.9, and `LinkError::Degenerate`
  when no distance is finite, which includes an empty stack.
- `reference_segment(source, target)` is where the source plane cuts the
  target, as two `Pt<Index>` in the target's index space, column `x` and row
  `y`, with the first pixel centre at 0. The source corners are the centres
  of its four corner pixels through `index_to_world`. When the source's
  top-bottom edge is perpendicular to the target normal within
  `PLANE_EPSILON`, 1e-3, the top and bottom edges are cut, otherwise the left
  and right. It is `LinkError::Parallel` when `abs(dot)` of the normals is
  above `1 - PLANE_EPSILON`, and `LinkError::Degenerate` for a non-finite
  point or for a target with a zero spacing, which PS3.3 10.7.1.3 allows only
  on a single row or column and where `index_to_world` puts a unit extension.
- `point_on_plane(plane, index)` is the patient point of an index point on
  `plane`, PS3.3 C.7.6.2.1.1. It is `LinkError::Degenerate` when either
  spacing is zero, the same singleton-axis case, because `index_to_world`
  substitutes 1.0 there and the point would be wrong, or when the answer is
  not finite. It is where a stack cursor source turns its page point into
  patient space.
- `locate_on_plane(point, plane)` is the inverse projection: a `PlaneLocation`
  whose `column` and `row` are the fractional index of `point` on `plane`
  through `index_to_world().inverse()`, first pixel centre 0, and whose
  `distance_mm` is the signed millimetres `slice_normal . (point - IPP)`.
  That signed distance is read through one private helper shared with
  `nearest_slice_to_point`, so the plane distance has one home. It is
  `LinkError::Degenerate` for a non-finite point or projection and, before
  projecting, for a zero spacing on either axis, for the same reason
  `point_on_plane` refuses one. No decision here reads the sign of
  `distance_mm`: the display threshold and the nearest-slice scan both take
  its absolute value.
- `nearest_slice_to_point(point, stack)` is the index into `stack` whose
  plane is nearest `point`, each slice measured against its own
  `slice_normal`, ties to the highest index. The entries are
  `Option<ImagePlane>` because a page list can carry an image without plane
  metadata, and a `None` entry is skipped. This is the scan, not
  cornerstone3D 5.8.2's `getClosestStackImageIndexForPoint` walk from the
  shown index, which breaks on the first increase and so assumes spatial
  order that a page list need not have, and the tie rule is the walk's own
  replacement rule, which over an ascending scan keeps the highest index of a
  tie. It is `LinkError::Degenerate` when no entry has a finite distance, an
  empty list included. Its tie rule deliberately differs from
  `closest_coplanar`'s, which keeps the lower index, because that function
  answers a different question, IPP-to-IPP distance from a source plane.

The cursor's threshold, dead-zone and page-pixel rules live in `ocelli-volume`
and are re-exported here, beside the `FrameOfReferenceUid` and `HeldPlane`
re-exports, so a caller of this module needs no dependency on `ocelli-volume`
and no second copy of any rule exists here: `DISPLAY_THRESHOLD_MM`, 5.0 mm,
`DEAD_ZONE_MM`, 0.5 mm, `PAGE_PIXEL_CENTRE`, `PlaneLocation`,
`within_display_threshold`, `page_from_index`, `index_from_page` and
`page_inside`. `within_display_threshold` is strict, its comparison
`abs(distance_mm) < DISPLAY_THRESHOLD_MM`, so a point exactly 5 mm from the
plane is hidden. The rules themselves are described in `docs/lld/volumes.md`
beside `HeldPlane::index_through_point`.

`COPLANAR_DOT` is cornerstone3D 5.8.2's `areViewportsCoplanar` threshold and
`PLANE_EPSILON` its `EPSILON`, used by `isParallel` and `isPerpendicular` in
`ReferenceLinesTool`. The intersection is that tool's `linePlaneIntersection`
with `showFullDimension: false` over the whole source image. Registration
across frames of reference is not done.

The normal is `ImagePlane::slice_normal`, `X cross Y`. PS3.3 C.7.6.2.1.1
spans the image plane with the row cosine `X` and the column cosine `Y` and
requires them orthogonal and of unit length, so that cross product is a unit
normal of the plane. The section does not name a normal, and no rule here
reads its sign, because every comparison takes the absolute value of a dot
product. The index is `index_to_world().inverse()`, the pattern
`placement::frame_shift` uses. The arithmetic is `f64` CPU arithmetic, so
tiers A, B and C give the same answer.

The folder viewer's `POST /link` and `POST /cursor` are the callers of the
geometry functions today, and `SyncScene` also calls
`same_frame_of_reference`. `POST /cursor`, F-252's
`examples/folder-viewer/src/cursor.rs`, projects the source page point into
patient space with `point_on_plane`, picks the slice with
`nearest_slice_to_point`, reads the projection back with `locate_on_plane`
and filters with `within_display_threshold` and `page_inside`, and computes
no normal, distance or intersection of its own. Both routes send each plane
as a token of thirteen numbers written by the local process and rebuild it
through the `ocelli-pixel` constructors. The page draws the `/link` route's
returned line in image pixel units, one half pixel from index space. The
`/cursor` route converts its answer to page coordinates with
`ImagePoint::from_index` over the re-exported `PAGE_PIXEL_CENTRE` rule
inside `cursor.rs` itself, and the page places that point through
`imageToClient` without shifting it.

The body grew from one `source` line to one or more
`source <cell> <purpose> <uid> <token>` lines followed by the
`target <cell> <shown> <scroll> (<uid> <token>)*` lines as they were. The
purpose is `ref` for the outlined viewport's displayed image, the one pair the
page draws the reference line from and the only pair whose answer moves a
target, `cut` for the displayed image of a viewport that cuts a toggled one,
and `grid` for an overlay-grid source image. A body carries at most one `ref`
source line and at most `LINK_SOURCES`, 65536, source lines. A target whose
cell equals a source's is not refused: the self pair is skipped, so the
outlined cell can be a target when it holds a toggle. The reply is
`{"sources":[{"cell":..,"purpose":"..","uid":"..","targets":[..]}]}` with one
entry per source line in body order, each target entry carrying the cell,
index, line and reason the one-source reply carried. The process builds each
target's plane stack and its single Frame of Reference once per body and
checks each source against that one UID, and `answer` computes an index only
when the target's scroll field holds and the source's purpose is `ref`, so a
`cut` or `grid` entry always answers a null index. A body over
`LINK_BODY_CAP`, `LINK_SOURCES * 385 + 9 * 23724049` bytes, is refused from
its declared length before any of it is read.

On the page the two toggles are per-viewport state outside `TOOLS`. Slice
intersection sends one `cut`-marked source line per shown viewport, each
cutting viewport once however many viewports hold the toggle, a viewport that
is the only one holding the toggle is not a source, and the page draws a `cut`
entry only on a target whose toggle holds. The overlay grid sends one
`grid`-marked source line per image of the other shown viewports' series and
refuses its lines past `LINK_SOURCES` with the count named, while the `ref`
and `cut` sources of the same body still send. A `ref` entry draws only while
the reference lines hold and the target does not hold slice intersection, so
no entry draws in a viewport that did not ask for its kind. The cut and grid
nodes are new pairs on the `.ref-lines` layer each cell already owns, and
`drawLine` and `clearLine` set the display of the reference pair only, the
layer's own display holding while any cut, grid or reference node in it is
visible. A cell in an MPR mode and a remote-owned cell are excluded as
sources, both refusing the toggles by name.

## Display filters

One viewport owns one optional filter. Nearest samples a filtered
source texel before placement. The neighbourhood uses the existing
display chain including inversion. Outside the image, padding and
mask hits contribute the centre value. Excluded centres keep their
own display value. A filter never writes to the source samples.

Local preview keys include operation and strength. The image corner
names the painted setting. A newer choice supersedes outstanding
previews and stale window trials. Remote commands carry the choice
on the current frame and intent, including resident returns. The
remote owner retains its own setting until release. Show local
returns to the local choice.

## The stack view's CPU canvas, F-301

`createStackView`'s render worker draws every frame on the CPU raster. Five
things here are its.

- **Clear.** `clearCpuCanvas` calls `clearRect` once over the bound
  context's extent and calls `Session::clear_cpu_source`, which drops the committed source and zeroes
  the drawn and presented bytes. A later resize or settle therefore draws
  nothing back, and `clearCpuCanvas` never assigns the canvas's `width` or
  `height`. A frame shown afterwards draws again.
- **Present.** `blit_presented` builds one `Uint8ClampedArray` view over the
  session's pre-sized presented buffer and one `ImageData` wrapper for each
  presented frame, calls `putImageData` immediately after the draw, and retains
  neither. The view is rebuilt from the current `WebAssembly.Memory.buffer`
  every time, never cached, because a memory growth detaches the previous
  buffer. It allocates a JS wrapper object, never pixel storage, recorded as
  deviation D-40.
- **Readback.** Every presented, resident shown, displayed and resized
  reply for a frame on screen carries a copy of the 96-byte state and the
  display batch it reflects. The view's `imageToCanvas`, `canvasToImage`
  and `fitScale` read that copy only, through the camera's closed-form
  inverse. The view holds no second copy of "The mapping". F-305's
  `pixelMap()` is the same inverse written as an affine, image pixels to
  canvas CSS pixels, and moves only when a reply with a readback arrives,
  never when a display is requested.
- **Refit.** Every commit, resident show and resize applies `Fit` at the
  current CSS box first, then the caller's `Zoom` and `Pan`, then the
  frame's `SetInvert`, then the window, as one batch. A changed box, ratio,
  extent or aspect therefore keeps the image centred and keeps the caller's
  zoom and pan, and `fit()` after pan and zoom reads the fresh camera back
  exactly.
- **Colour invert.** `Session::draw_cpu_rgb` draws through D-29's
  `ColourWindow` at centre 128 and width 256 with the presentation's
  explicit inverse. With invert off that window is the skipped identity, so
  the stored bytes draw unchanged whatever window the caller set. With it on,
  LINEAR 128 and 256 is exact on `0 ..= 255` and the inverse gives `255 - v`
  per channel, PS3.3 C.11.6.1, so stored `(10, 128, 250)` draws `(245, 127,
  5)`. The fixture is `rgb_invert_draws_255_minus_each_stored_channel_and_ignores_the_window`
  in `session.rs`. This holds only once `set_colour_invert(1)` has turned
  it on, which the stack render worker does at bind. The session's default
  draws colour as stored under any invert, so the folder viewer's remote
  route, which refuses colour invert by name and never calls it, keeps its
  colour bytes when an earlier MONOCHROME1 frame left the invert set.

The present path retains no `ImageData` and changes neither the readback nor
the refit rule above.

The stack session is told no photometric interpretation, and `set_invert`
is absolute, as "Presentation" says. The render worker therefore packs
`SetInvert(inverse)` for a frame exactly when the caller's `invert` differs
from the frame's MONOCHROME1 fact, so MONOCHROME1 draws minimum white.

`cache_frame` is the session export a prefetched frame takes. It checks the
ticket, length, viewport, epoch, stack key and shape as a commit does,
inserts the frame into the frame cache, and touches nothing displayed. A
prefetch that re-caches a resident entry with the same content id and
extent keeps that entry's mask and table. A budget of 0 keeps nothing.

## What this file does not own

The TypeScript names are F-100. This crate does not depend on wgpu.
Volume assembly and measured shear stay in `docs/lld/volumes.md`. Scroll
does not read them. `SyncScene` calls `HeldPlane::index_through_point` and
does not assemble a volume. Volume brick prefetch in HLD section 30 is
not the scroll module.

## Viewer window placement

F-136 uses the Window Management permission on a user click in Compare.
The browser supplies display work areas and a current screen for each
window. Images confirms that a new popup reached the chosen display
before handing it the active local stack frame. The opener identifies
the popup by its WindowProxy and discards the one-time handoff when the
source changes or the confirmation expires. The child retains the existing
File objects and opens them under its own native page token. Either
window can leave while the other continues to read the folder.

The saved browser-profile record has version 1, a sorted topology and
one rectangle per saved display. It stores monitor descriptions and
geometry. Restoring one window requires a click, permitted popup and a
matching topology. The persisted rectangle uses CSS screen coordinates
and the popup's inside dimensions. A user can save a position within
the display selected for that window. Closing or reloading a viewer leaves each detached reader's file ownership
intact. When Link viewer windows is enabled, F-137 joins admitted local
grayscale stack viewports to an ephemeral same-origin channel. The F-136
handoff passes an opaque room name, the composed presentation for the first
paint, and F-154's versioned replica state. Each window resolves the file
ordinal against the shared list it opened. The first file and frame of the
series scope the effective window and polarity. Rust merges frame selection,
window and polarity independently by logical clock and actor. Center, width
and function stay together. If a register names a different series, the
selected frame supplies the fallback for that field.

The Compare adapter loads a separate metadata-only Wasm module on linked join.
Only bounded presentation metadata enters the replica. A successfully painted
local edit supplies the changed groups. A paint from an incoming state updates
the local baseline without echoing. The local baseline can lag the replica
when a peer preview is refused. A later local change can prompt a retry of
compatible peer state. Replacing the source or leaving a page frees the
replica and closes its channel. A fresh popup takes the live replica from a
surviving reader. Each viewport owns its normal rendering and camera.

F-155 adds a separate, opt-in annotation channel keyed by the admitted
local room. New manual marks that the annotation codec can serialize
send the tracking UID, file and frame ordinals and their SR content
group. The receiving window admits the frame against its own source,
validates the group and rebuilds its own geometry and measurements. The
32 KiB operation limit includes the group and its version. The metadata
Wasm replica orders edits to each tracking UID by logical clock and actor.
An accepted removal defeats later or delayed puts for that UID. Joining
replays individual winning operations and removals from live participants.

The viewer overlays shared groups onto the private annotation state for
drawing. Undo, Redo and the Save marks and Load document lifecycle use the
private state. Leaving or replacing the source closes
the channel and removes the shared overlay. The shared replica exists in
memory while a window participates.

F-156 adds opt-in presence to Compare's linked local room. An independent
browser channel carries a participant's latest locally authored
presentation and acquired-frame cursor. A receiver admits a peer through
a fresh reply, then accepts ordered snapshots while the peer is live.
A participant ID is scoped to one enablement. The roster expires silent
peers and does not use the presentation or annotation replicas for history.

The cursor uses the same image projection as the local mark tools. Its
position is visible only while the receiver displays the admitted frame
from the cursor record. Follow uses a selected participant's painted frame,
window and polarity. The receiver's camera remains local. While following,
the usual presentation replica still merges room changes, and its paint
is suppressed. A followed paint does not become an authored presence edit.
Stopping Follow aborts its pending preview. Leaving the room or replacing
the source removes the overlay and closes the presence channel.

F-157 adds an optional remote transport beside the same-origin channels.
The native viewer validates an exact room service origin and includes
it in the image page's connection policy when configured. Compare fetches
that origin when a reader opens Remote collaboration. Each reader opens
an admitted local grayscale stack. The browser sorts its distinct files
by their SHA-256 digests and hashes that ordered manifest. Only indexed local
grayscale images supply files for admission. Each series uses its earliest
canonical file and frame as its identity. The actual selected frame must
admit a scalar window. The service
checks the resulting digest before it consumes an invitation. That order
also defines the shared file ordinals. Viewers keep their own file objects.

The Node service keeps room state, pending invitations, member credentials
and bounded relay queues in memory. The owner can issue a single active,
single-use invitation. Joining consumes it and issues a fresh bearer
credential bound to the viewer origin. Each exchange checks membership
before admitting messages or refreshing liveness. Annotation and presence
subscriptions use fresh epochs. A replaced subscription discards old
queued records and rejects old in-flight replies. The relay sends a
presence departure on opt-out and coalesces queued
cursor snapshots, and the browser paces annotation history replay.
The service stops delivery
on explicit departure, 30 seconds of silence or the four-hour room limit.
The owner leaving ends the room. Each browser still validates the records
through the existing display, annotation and presence adapters. Source
replacement, an expired membership or leaving closes those adapters and
cancels pending work. A new invitation starts fresh membership. The viewer
uses its own selected source throughout.

F-138's Inspect report reads ScreenDetails on request in each window. It
reports the current display label, CSS dimensions, pixel ratio, colour
depth and extended arrangement. The report follows changes to the current
screen and its properties, and clears on permission revocation or page
exit. [DICOM PS3.14 D.1.1](https://dicom.nema.org/medical/dicom/current/output/html/part14.html)
describes emissive luminance measurements. The browser report leaves Part
14 unassessed.


### Mixed slide and volume scenes

The Folder viewer posts a bounded, row-major layout to `/viewport-scene`.
The Rust viewport model admits Stack, Volume and Pyramid placements.
Each placement has a cell identity and a revision that changes when the
source changes or moves. A repeat retains its revision. The browser
applies the current reply, binds the slide panel to its admitted cell
and keeps cell selection local. The existing volume worker owns its
canvas and generation. The slide controller owns its camera, request
identities and deferred tile publication.

Patient and slide frames have distinct coordinate conventions. The
scene retains a common volume frame UID where available and the
admitted slide Frame of Reference UID supplied by the whole-slide
session. The mixed display requires no transform between the two.

The point-correlation control in Annotations creates a source-qualified
point in mixed Compare. Its manual mode pairs two explicit locations.
An imported affine is scoped to both Frame of Reference UIDs and
projects slide millimetres to patient LPS millimetres in either direction.
The native route admits finite invertible transforms for the current
source frames. Volume point observation, target projection and slice
selection use the current acquired geometry through the existing
worker cursor command. Derived locators are local to the active source
pair, selection, and presented geometry.
