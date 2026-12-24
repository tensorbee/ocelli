# Volumes

**F-IDs that contributed:** F-033, F-036, F-043, F-051, F-052, F-053, F-057, F-058, F-059, F-054, F-055, F-056, F-X004, F-197, F-119, F-222, F-203, F-252, F-253, F-276, F-255, F-254, F-261, F-120, F-296, F-314, F-121, F-122, F-123, F-124, F-129, F-132, F-133, F-134, F-135
**Last updated:** 2026-12-24

HLD section 19's volume, made into `crates/ocelli-volume`. Spacing comes from
`ImagePositionPatient` projected on the slice normal, DICOM PS3.3
C.7.6.2.1.1. `SpacingBetweenSlices`, `SliceThickness`, `SliceLocation`,
`InstanceNumber` and the gantry tilt tag are not read anywhere in the crate.

## Local temporal volumes

A selected timepoint assembles on the shared patient grid through the regular
spatial rules. The worker charges held members, pyramids and staged bytes.
Temporal admission reserves three times the largest decoded data-set length
and space for the addressed frame's conversion buffers beside the staged files.
The staging attempt owns its partial
files, allowing cancellation after a viewport retires. Each viewport keeps its
displayed member until a single candidate draw succeeds. The worker prepares
one ready adjacent member when the budget and viewport holds allow it.

## The types

| Type | What it is |
|------|-----------|
| `FrameOfReferenceUid` | The `FrameOfReferenceUID` string, compared and never parsed |
| `VoxelKind` | `U8`, `I16`, `U16` and `F32`. Assembly names only the first three |
| `SliceEvidence` | One `DecodedFrame` offered as a slice |
| `VolumeCandidate` | Slices that share a frame of reference and an orientation |
| `Volume` | Section 19's struct over one `VoxelStore` |
| `TiltedVolume` | The same cleared store, projected spacing, sort, origin and direction, plus one shared lateral step |
| `VoxelStore` | One contiguous `Vec<u8>`, x fastest, then y, then z |
| `Level` | Level 0 is full resolution at offset 0. Later entries are coarser levels on the same store, either caller bytes from `append_level` or a downsample of level 0 |
| `SlicePresence` | One bit per slice over `Vec<u64>`. Deviation D-25 |
| `VolumeKey` | The series id a cached volume is stored under |
| `VolumeCache` | Its own `Lru` on `CacheTier::Decoded`, with its own budget |
| `HeldPlane` | One plane held at an index. The anchor is the world point of index 0. `Volume` does not store this plane or the UID |
| `PlaneLocation` | Where a patient point sits against one plane: the fractional column and row, first pixel centre 0, and the signed distance along the plane's unit normal |
| `Follow` | What a follow asks of a held plane: `Kept`, or `Moved(u32)`, the whole index the plane moves to |
| `FollowRefusal` | Why a follow cannot name an index: `Edge`, the point beyond either face of the extent, or `Unavailable`, inputs that cannot define one |
| `PlaneRecord` | One slice's header-only evidence: frame of reference, `ImagePlane`, `StoredPixelDescription`, Rescale Slope, Rescale Intercept and Modality LUT form |
| `ModalityLutKind` | `Rescale` or `Sequence`, the form of one instance's Modality LUT |
| `PlaneCandidate` | The one grouped set of plane records, ready for `Volume::assemble_planes` |
| `PlaneName` | `Acquired`, `Axial`, `Sagittal` or `Coronal` |
| `NamedPlane` | One named plane's `OrthoImage` plus the origin, display row cosine and display column cosine of the plane equation |

## How a series becomes a volume

`group_volumes` splits on `FrameOfReferenceUID` and
`ImageOrientationPatient` together, in first-seen order. A localiser mixed
with axials is two candidates. A second frame of reference is a second
candidate. Assembly never re-checks the frame of reference, because slice
evidence does not carry one.

`Volume::assemble` then refuses a candidate that is not one volume.

- Fewer than two slices has no gap to measure.
- An orientation that disagrees with the candidate is `NotOneVolume`.
- Dimensions or voxel kind that disagree are `InconsistentDimensions`.
- In-plane spacing that disagrees, or more than one sample per pixel, is
  `InconsistentSpacing`. A multi-sample frame can never be placed whole into
  a one-sample store, and the refusal does not depend on which slice arrived
  first.
- A stored description other than unsigned 8-bit or signed or unsigned
  16-bit is `UnsupportedVoxelKind`. `VoxelKind::F32` exists on the enum and
  assembly does not produce it, because a 32-bit stored container here is an
  integer, not a float.

Surviving slices sort by `position_vector().dot(slice_normal())`. The normal
is the row cosine crossed with the column cosine. The direction matrix is
those two validated cosines and that normal, so spacing index 0 steps along
the row and index 1 along the column, which is PS3.3 C.7.6.2.1.1.

The origin is the `ImagePositionPatient` of the lowest projected slice,
copied exactly. That point is the centre of voxel zero. There is no half-voxel
offset.

## Spacing, duplicates and shear

Inter-slice spacing is the median of the projected gaps. On an even count the
median averages the two middle gaps. Any gap that departs from the median by
more than 0.5 per cent is `NonUniformSpacing`. At 3 mm that bound is 15
micrometres, below a reconstruction increment and above `f64` noise in a dot
product. The mean is not used, so one outlier cannot hide inside an average.

Two projected positions within 1e-9 mm are `DuplicatePosition`. A real
duplicate is exact, and dot-product noise sits far below a nanometre.

Shear is the part of the inter-slice vector that is not parallel to the
normal. A lateral step above 1e-6 mm is `ShearedVolume`. The tilt tag is not
consulted. A sheared series is a parallelepiped and `Volume::assemble`
refuses it rather than storing it as a box.

`TiltedVolume::assemble` keeps that same stack. The voxel store has the
source slice dimensions and is cleared, so the samples are not copied onto
another grid. Projected spacing is the same median gap. The stored lateral
step is the longest inter-slice lateral component, in millimetres. Equal
lengths keep the earlier step. A later step must agree with the first
within 1e-6 mm. The longest step at or under 1e-6 mm is `OrthogonalStack`,
so an orthogonal stack stays on `Volume::assemble`.
`order`, `origin` and `direction` are the projected sort, the lowest slice
position and the row, column and normal matrix. The 1e-9 mm duplicate bound
and the 0.5 percent spacing rule are the same checks. The gantry tilt tag
is still not read.

`order[n]` is the arrival index of the slice that landed at sorted position
`n`. `Volume::construct` copies each slice's stored samples to that position.
A later progressive caller uses the same index and does not project the
positions a second time outside this crate.

## Construction

`Volume::construct` is the caller of `place`. It borrows the candidate for
the checks above, then writes each slice's stored samples at sorted
position `n`. `order[n]` is that slice's arrival index. The returned volume
has every slice present.
`Volume::assemble` still returns the cleared store with `present_count` 0.
`construct` applies no modality or VOI LUT and does not insert into
`VolumeCache`. A failure drops the local volume.

## The store and progressive fill

Slice `n` starts at `n * dims[0] * dims[1] * bytes_per_voxel` inside the one
allocation made at assembly. `place` copies one slice into that range and
sets its presence bit. Writing the same slice again replaces the bytes and
counts it once. A write of the wrong length is `SliceSizeMismatch` before
any range check. `Budgeted::bytes` is the store length. The level axis and
the presence set are not counted again.

`Volume::cut_ready_brick` copies one brick `ready_bricks` lists, from the
level 0 prefix only. A coordinate that list omits is
`VolumeError::BrickNotReady` and nothing is copied.
`Volume::present_slice_f32` returns one present slice as little-endian
container values in `f32`. A clear presence bit, including an index at or
past the slice count, is `VolumeError::SliceNotPresent`. Bits Stored is not
applied again. The bytes `FD FF` of an `I16` voxel stay `-3`.

`VolumeCache` does not share `ImageCache`'s budget. One volume admitted
against the frame budget would evict every frame a viewer is holding.
Admission, eviction and pressure are `Lru`'s, on the decoded tier.

## The level axis

Level 0 is full resolution at offset 0. `Volume::append_level` copies
caller-supplied bytes onto the end of the same store and pushes the next
`Level`. It does not downsample. Appended and generated levels use the same
spacing calculation.

`Volume::downsample_level` builds one coarser level and
`Volume::generate_pyramid` builds all of them. Both require an explicit
`PyramidSource::Raw` or `PyramidSource::Dicom`. Every generated level
reads level 0 with the exact-overlap box filter. Integer means round to
nearest with ties away from zero. F32 means accumulate in f64 and narrow
once. Level k has `max(1, ceil(D0 / 2^k))` on each axis. Generation ends
at the first one-brick level.

DICOM callers supply one `PyramidSlice` per level zero slice in spatial
order. When facts come from retrieval order, use `Volume::order` to
permute them before generation. A Modality LUT Sequence refuses.
Each child slab requires all covered source slices to agree on the
affine coefficients, bit for bit, per the volume's existing agreement
rule. Slabs that sample disjoint slices can keep different rescales.
PS3.3 C.11.1 gives the affine transform under which filtering the
stored values is equivalent before output rounding. Any downstream
modality transform for a derived slice must use the agreed coefficients
for that slice's source slab.

The DICOM source also carries each slice's inclusive padding bounds in
stored units, as in PS3.3 C.7.5.1.1.2. Either endpoint order is accepted.
A padding sample and its overlap weight are both left out of the mean.
An integer box with no usable sample returns `PyramidError::AllPadding`.
An empty F32 box retains its canonical NaN. Derived samples can equal an
input padding code and should be consumed without reapplying the
source padding tags.

An incomplete source returns `PyramidError::Volume` carrying
`VolumeError::SliceNotPresent`. Metadata, shape and sample refusals leave
the prior axis and its bytes usable. `generate_pyramid` stages a
complete coarse suffix before replacing any prior coarse levels. A
successful `place` drops those levels so they never outlive the samples
they came from.

`Volume::cut_level_brick` cuts a brick from any stored level against that
level's own grid, and level 0 still goes through `cut_ready_brick`.
`Volume::level_voxel_to_level0` maps a level voxel centre to level 0
coordinates as `(c + 0.5) * D0 / Dk - 0.5` on each axis, and returns its
input unchanged on an axis whose dimension equals level 0's. A level 1
voxel 0 sits at level 0 index 0.5. The F-120 selector shares the mapping
through `level_centre`. The F-121 ray worker calls `cut_level_brick`,
`brick_grid_at` and `level_voxel_to_level0` for the selected level's bricks,
grid, spacing and voxel-zero patient origin. An F32 coarser level leaves NaN and both
infinities out of each mean and divides by the overlap weight of the retained
finite samples. A box with no retained finite sample is written as the NaN `0x7fc0_0000`,
and a mean that narrows to negative zero is written as positive zero.
`level_voxel_to_level0` takes no mean, so a non-finite centre follows IEEE
arithmetic. Opacity correction is F-121's ray, described in
[render-graph.md](render-graph.md#volume-ray).
`Volume::ray_scratch_capacities` returns level 0's step count and the
admitted atlas cell capacity, so the F-121 worker reserves both per-request
scratch vectors once at row registration and a coarse-to-finer zoom
refills them without growing either. F-122 replaces the former compiled
slot count with the budget and device bound `Residency::max_cells`.

Spacing on the new entry is level 0 spacing times level 0's dimension
divided by the child dimension, on each axis. The ratio is baked at append
time from level 0.

`Volume::level` and `Volume::brick_grid_at` return
`VolumeError::LevelAbsent` when the index is missing. They do not substitute
level 0. A zero axis, an axis larger than level 0, a grid that is not
smaller on at least one axis, or a buffer whose length is not the child
voxel count times the voxel width, is `VolumeError::LevelShape`. The store
does not grow on that refusal.

`Volume::brick_grid` stays level 0. `brick_grid_at` builds `BrickGrid::new`
for that level's dimensions and then sets `level`. There is no second edge
table. `Volume::level_bytes` returns the entry's span in the store.

Assembly and `construct` still write one level. `SlicePresence` stays the
level 0 slice set. `Volume::pyramid_bytes` reports what `generate_pyramid`
would add, from the same level dimensions and stop rule. The volume worker
measures it once when it builds the residency, generates the pyramid on the
residency's first ray, inside its residency budget, and reports the
selected level. `RenderGraph::sync_volume` uploads level 0 only. The ray
worker uploads a selected level's bricks through `cut_level_brick` when
that level is drawn.

### Adaptive level drawing, F-121

The ray draws the level `Volume::select_level` chooses, not level 0. The
worker feeds that level's brick keys, dimensions, spacing and voxel-zero
patient origin to `bind_volume_ray`, and re-expresses the level-0 camera in
that level's index space by inverting the half-voxel map,
`c = (u + 0.5) * Dk / D0 - 0.5`. The camera's patient centre, device pixel
size, view box and ray diameter do not move, so level selection stays a pure
function of the same physical view. The shader's gradient differentials use
the drawn level's spacing. The composite corrects each segment against
level 0's minimum spacing, never against the drawn level's own minimum, so
adjacent levels keep the same apparent opacity. The first ray bind reserves
the residency row up to level 0's longest axis, capped at the device
`max_texture_dimension_2d`, so a coarse first draw leaves room for a finer
level. A later bind above that capacity refuses before uploading. F-122
replaces the direct slot count with a byte-admitted atlas: each ready brick
holds a padded cell in its format bank, the level's indirection grid maps a
brick coordinate to a cell, and the budget admits the complete visible set or
returns resource pressure while keeping the previous image. A
progressive volume without generated levels reports its readout as
unavailable and keeps level 0. An incomplete volume cannot generate a
pyramid, so no coarse key is bound against level-zero dimensions.

## View selection

`ViewBox` is an orthographic box in patient millimetres.
`VolumeRayCamera::view_box` returns the hull of its rays, with half extents
`(width - 1) * mm / 2` and `(height - 1) * mm / 2` and the enclosing
sphere's radius in depth. `Volume::select_level` picks the coarsest level
whose longest voxel edge, projected on the view plane, is at most one
device pixel, compared with `<=`, the lower index on a tie, and level 0
when none qualifies.

`Volume::select_bricks` keeps a brick unless one of the fifteen separating
axes of the two boxes shows a strictly positive gap. A brick's region is its
cells, `[o - 0.5, o + e - 0.5]` at its level, for `Footprint::Cells`. For
`Footprint::Gradient` it is widened by one cell, `[o - 1.5, o + e + 0.5]`,
because diffuse shading reads a sample's six neighbours, including those in
another brick, F-296. The volume worker uses `Gradient` only while the
cell's diffuse weight is above 0, and rebinds a held view when that weight
crosses 0. The region maps through `level_centre` and is widened again by
`F32_GUARD_VOXELS`, a sixteenth of a level 0 voxel, because the shader walks
the same rays in `f32`. Keys come back in brick index order into a
caller buffer, which a pre-sized caller never reallocates.

F-122. `VolumeRayCamera::depth_view_box` narrows the same view box to the
Depth band: the forward half extent becomes half the band width and the
centre moves along the camera forward axis. The band width is one third of
the volume's projected depth, and the position maps the first and last band
that fit inside that projected interval. Brick selection intersects the view
hull with that slab, and the shader clips the ray interval to the same two
patient millimetre bounds.

## Orthographic planes

`Volume::reslice` samples one plane from level 0. `Axial` holds the slice
index and steps along both in-plane cosines. `Sagittal` holds the column
index and steps along the column cosine and the slice normal. `Coronal`
holds the row index and steps along the row cosine and the normal. The
names are this volume's axes.

`Volume::voxel_world` is the patient point of a continuous index
`(i, j, k)`. The origin is the centre of voxel `(0, 0, 0)`. The point is
the origin plus `i * spacing[0] * direction.col(0)` plus
`j * spacing[1] * direction.col(1)` plus
`k * spacing[2] * direction.col(2)`. `spacing[0]` is column millimetres
along the row cosine. That is DICOM PS3.3 C.7.6.2.1.1 with the volume's
third axis.

An index on the fixed axis outside `[0, dim - 1]`, including a non-finite
index, is `VolumeError::PlaneOutOfRange`. Nothing is allocated. On a voxel
centre the sample is that voxel's container value. Off centre the weights
are trilinear in `f64` and then narrowed to `f32`. A corner with non-zero
weight on an absent slice is `PlaneSample::Absent`. A zero weight does not
read that corner. Decode is little-endian `U8`, `I16`, `U16` or `F32`.
Bits Stored is not applied again. An appended coarser level is not a
sample source.

Output size is the two stepped axes. Axial spacing is `spacing[0]` by
`spacing[1]`. Sagittal spacing is `spacing[1]` by `spacing[2]`. Coronal
spacing is `spacing[0]` by `spacing[2]`.

## Oblique planes

`Volume::reslice_oblique` samples one arbitrary patient plane from level 0.
`ObliquePlane` carries the origin, the row cosine, the column cosine, the
output size and the two millimetre steps. Pixel `(c, r)` is
`origin + c * column_mm * row + r * row_mm * column`. That is DICOM PS3.3
C.7.6.2.1.1. `column_mm` multiplies the row cosine. `row_mm` multiplies the
column cosine. The cosines are not renormalised. `origin` is the centre of
pixel `(0, 0)`.

The patient point minus the volume origin is `delta`. `i` is the dot of
`direction.col(0)` with `delta`, divided by `spacing[0]`. `j` and `k` use
columns 1 and 2 the same way. Each pixel is one `sample_at` call. An absent
contributing slice, or a corner outside the grid, is `PlaneSample::Absent`.
It is not a stored zero. A zero-weight corner is not read.

A non-finite field, a zero direction, a zero output dimension, or a spacing
that is not strictly positive is `VolumeError::ObliquePlane`. Nothing is
allocated. `PlaneOutOfRange` stays the fixed-index error for `OrthoPlane`.
Axial, sagittal and coronal stay `OrthoPlane`. `reslice` is unchanged.

`ObliquePlane::locate(point)` is the inverse of `pixel_world`, PS3.3
C.7.6.2.1.1. It builds the three columns `row * column_mm`,
`column * row_mm` and the unit `row x column`, the construction
`ImagePlane::index_to_world` uses for a stack plane, and applies the inverse
of that three-by-three matrix to `point - origin`. The first two components
are `column` and `row`, and the third is `distance_mm`, the signed distance
`unit_normal . (point - origin)` a display threshold compares. It is `None`
for a non-finite point, a zero or non-finite `row x column`, a determinant
that is zero or not finite, or any result that is not finite.
`pixel_world` stays the one forward equation and is not rewritten, so a
patient point crosses between a held plane and a reslice through one pair of
functions.

Display on tier A and tier B reuses `show_ortho`. That path adds no second
upload, but the plane now carries a presence mask beside its texture,
written in the same upload and applied after the LUT in the shared stack
fragment shader. A named plane passes `Background::Refuse`, so an absent
sample is still `PlaneIncomplete` and the previous texture stays. An
oblique plane passes `Background::Mask`, so the absent texels are uploaded
with the route's placeholder value and mask byte 0, and the shader draws
display byte 0 there under any window and under invert. The placeholder is
a value inside the route's accepted range, because the stack's content
decision checks every sample the plane hands it, placeholder included: a
declared `Tabled` route takes its own `first` container value and every
other route takes 0.0. A non-orthographic upload binds an all-present mask,
and rewrites it only when the slot's mask is not already all-present.
`present_plane` still returns
`TierCUnavailable` before a sample is read.

Tier C MPR is `present_cpu_plane`. It copies each `PlaneSample::Present`
value from `Volume::reslice` or `Volume::reslice_oblique` into `Stored`
and draws that slice with `CpuRaster`. It does not resample. Under
`Background::Refuse` an absent sample or a raster refusal writes nothing.
Under `Background::Mask` the absent texels enter the raster as the
placeholder value, and the background is applied after `raster_into` from
the raster's own source-to-device mapping, so each mapped absent texel
draws display byte 0. The pass builds the raster's Canvas-to-Index map once
and skips the pass when no texel is absent. Measured in release on the fix
round's host, a 512 by 512 plane into a 1024 by 1024 canvas,
`RasterQuality::Interacting`, mean of five draws per row: Refuse 31.3 ms
and Mask 62.9 ms per draw. There is no CPU volume ray.
SIMD timing is not measured on a host whose `SimdSupport` is
`NotApplicable`. The scalar copy is the sample lock.

## Header-only planes and the plane-only path

`frame_plane` builds one `ImagePlane` from already-extracted header values,
DICOM PS3.3 C.7.6.2.1-1. It takes the three Image Position (Patient)
numbers, the six Image Orientation (Patient) numbers, the two PixelSpacing
numbers in DICOM's row-then-column order, Table C.7-10, Rows, Columns, the
Frame of Reference UID string and the `StoredPixelDescription`, and it
parses no DICOM, because `ocelli-volume` links no `ocelli-dicom` edge. Rows
and Columns must agree with the description's own dimensions, because both
are extracted from the same header and a disagreement means the extraction
is broken. A non-finite position, orientation or spacing, or a
zero spacing on a non-singleton dimension, is
`VolumeError::FrameAttributes` carrying the named pixel refusal. An empty
Frame of Reference UID is `VolumeError::MissingFrameOfReference`. Disagreeing
Rows and Columns are `VolumeError::DescriptionMismatch`.

`group_planes(inputs: Vec<PlaneRecord>, budget_bytes: u64)` groups the
records into one `PlaneCandidate`. Every record must share one
`FrameOfReferenceUID` and one `ImageOrientationPatient`, because the result
is one candidate and a split set is not one volume, so a split set is
`NotOneVolume`. A record carrying a Modality LUT Sequence (0028,3000) refuses
`ModalityLutSequence`. The worker reads the sequence through
`ocelli_dicom::frame_has_modality_lut_sequence`, so an X-Ray Angiographic,
X-Ray Radiofluoroscopic, Enhanced XA or Enhanced XRF instance's sequence is
not applied and does not refuse, F-314 and deviation D-39. Until F-314 the
worker read (0028,3010), the VOI LUT Sequence, under that name, so a real
Modality LUT Sequence drew rescale-only and a VOI LUT Sequence refused under
the Modality LUT's name. Since F-314, by the operator's decision of
2026-12-09, the worker refuses a slice carrying a VOI LUT Sequence
(0028,3010) by its own name before construction, `voi-lut-sequence`, code
100, because the volume route does not apply a VOI LUT table, PS3.3 C.11.2,
and a window pair in its place would draw a quietly wrong plane. It reads the
sequence where the Modality LUT check reads, the Frame VOI LUT functional
group (0028,9132), the shared item, then the top level, and the XA and XRF
rule of D-39 does not reach it. Records disagreeing on Rescale Slope or Rescale
Intercept refuse `ModalityDisagreement`, compared bit-exactly, because
interpolating stored units through one slice's transform would be a quietly
wrong value. The assembled byte size Rows * Columns * slice count * bytes
per voxel is computed from the records alone and refuses
`VolumeError::ResidencyExceeded { bytes, budget }` before any decode runs.
A description whose kind `VoxelKind` cannot name skips that size check and
is refused by `Volume::assemble_planes` instead.

`Volume::assemble_planes(candidate: PlaneCandidate)` assembles the grouped
candidate into a cleared volume over the same `prepare`, now generic over
each slice's plane and stored pixel description, so `Volume::assemble`,
`Volume::construct`, `VolumeCandidate` and the `Volume` struct are unchanged
and both paths refuse by the same names. Slices decode one at a time after
it returns and are placed through `Volume::place` in the public `order`, so
the decoded series is never held whole.

## Named planes

`named_plane(volume, name, index)` resolves a `PlaneName` and returns a
`NamedPlane`, the `OrthoImage` plus the origin and the two cosines of the
plane equation, so pixel `(c, r)` sits at
`origin + c * image.column_mm * row + r * image.row_mm * column`, the same
equation `ObliquePlane` states. `row` and `column` are the volume axes the
pixels were sampled along, signed by the display flips, and not the camera
vectors themselves, so the equation names the sampled patient point on an
obliquely acquired volume too. On an axis-aligned volume the two agree
exactly.

`Acquired` is the volume's own slice plane, served by `Volume::reslice` with
`OrthoPlane::Axial`. Axial, sagittal and coronal name patient axes, with the
view up and view right of cornerstone3D 5.8.2's
`MPR_CAMERA_VALUES` (`mprCameraValues.js`), so superior is at the top of a
sagittal or coronal plane and a coronally acquired series shows its axial
plane correctly under `Axial`. The still axis is the volume axis whose unit
direction is nearest the name's patient axis, held at `index` along that
axis, so an obliquely acquired volume shows its nearest volume plane. The
display row runs along the volume axis nearest view right and the display
column along the volume axis nearest the negated view up, reversed where the
volume axis opposes the display direction. The output index of each display
axis is the exact index along that volume axis and no index is recomputed in
floating point, so a complete volume has no `Absent` sample on any named
plane. A volume-axis plane served under a patient name reads a transposed or
flipped voxel and cannot pass the coronal-acquisition fixture. An `index`
outside the resolved still axis, or a zero dimension there, is
`VolumeError::PlaneOutOfRange`. The index is a `u32`, so a negative, fractional
or non-finite index cannot reach this function.

The plane equation is public as `ObliquePlane::pixel_world(column, row)` in
`crates/ocelli-volume/src/ortho.rs`, the patient point of output pixel
`(c, r)`, PS3.3 C.7.6.2.1.1. It is the one home of the equation: the volume
worker's probe reads it for the pointer readout's patient position, and
nothing re-derives the equation across the wasm boundary.

`named_hold(volume, name, index)` is the held still plane of one named plane
and that axis's extent, the cursor's hold on an MPR cell. The still axis
resolves through the same resolver `named_plane` uses, so the axis a named
cell holds and the axis it follows cannot disagree. The hold's anchor is
`volume.voxel_world` of still index 0, its normal
`volume.direction.col(still)`, its spacing `volume.spacing[still]` and its
index the held index, and the extent is `volume.dims[still]`. The direction
columns are the orientation's row and column and the unit slice normal, so
the hold's normal is unit length. An `index` outside `[0, dim - 1]` on the
resolved still axis, or a zero dimension there, is
`VolumeError::PlaneOutOfRange`, the same range authority `named_plane`
applies, so a hold and a reslice of the same named cell accept the same
indexes.

## Acquired spatial planes

`acquired_plane_at(volume, index)` accepts an f64 on the physical slice axis.
It uses the acquired orientation and trilinear reslice. A missing neighbour
with nonzero weight yields an absent sample. The volume worker's private
plane mode 5 preserves that index through windowing, resize and recovery.
The worker commits when the requested residency and draw stamp match the
CPU or GPU publication. Its separate fixed f64 record carries the applied
spatial index, patient origin and projection onto the slice normal. Modes
0 through 4 keep their existing units. The facts and ring records keep
their existing layouts.

## Full-resolution WebGPU reslice

The browser volume worker uses one path for eligible standalone Folder and
DICOMweb named and oblique planes. The level-0 grid keeps the same patient
origin, orientation, dimensions and millimetre spacing as the CPU route.
Oblique presence uses the CPU patient-space geometry to classify each row's
valid column span. The shader combines integer and 24-bit fractional
coordinate parts before sampling across atlas cells. It applies the
modality rescale before VOI. The viewport retains the plane across canvas
changes. A window too narrow for the compute error bound rebuilds the
same plane through the CPU reslice before applying that window.

The GPU route admits a complete integer source lattice and output dimensions
and resource use that fit the current device. Incomplete and over-budget
sources, composite requests and tiers B and C use the established CPU
reslice where applicable. The probe evaluates its one patient point from
the host volume. Recovery rebuilds the held plane through its CPU reslice,
and the next eligible standalone request can use the replacement device.

## The user oblique

`oblique_plane(volume, base, horizontal_degrees, vertical_degrees)`
builds one `ObliquePlane` from two angles in degrees. The base plane names
the rotation frame, the cell's current named plane, axial by default. The
first rotation turns the base plane's view up about the base plane's
horizontal axis, the view right, by `horizontal_degrees`, right-handed. The
second turns the display row, the view right, about that rotated view up by
`vertical_degrees`. The display column direction is the negated rotated view
up, because the vertical axis is view up, screen up. The centre is the
volume centre whatever the base plane, and the rotation stays centred
there: stepping an oblique plane is not part of this story. The output
spacing is the smallest of the volume's three spacings. The extent is the
projection of the volume's bounding box corners on the two display
directions, and the sample count along each display axis is that extent
over the output spacing plus one, rounded up to an odd count, so the grid
keeps the projected bounding box and its centre pixel is the volume centre.
Samples outside the volume are `PlaneSample::Absent`. A non-finite angle, a
zero dimension, or a spacing that is not strictly positive is
`VolumeError::ObliquePlane`.

## Thick slab

`named_slab_frame` shares the named plane's still axis, display axes and
flips. It puts the origin at the integral index of output pixel (0, 0)
and signs the still-axis direction to agree with the patient row crossed
with the column. `oblique_slab_frame` maps the oblique plane's origin and
spaced display axes into volume indices and keeps its output grid.

`Volume::slab_samples` walks along the patient normal. A normal that matches
a signed volume axis bit for bit uses its spacing times the direction's
length and a signed unit index step. For other normals, `M` has columns
`spacing[i] * direction.col(i)`, and `d` is the inverse of `M` times the unit normal. The step in
millimetres is `1 / length(d)`, and the index step is `d / length(d)`.

Integer `t` is included when `abs(t * step_mm)` is within half the
thickness. `t = 0` is the centre. Thickness 0 is that one sample.
`Volume::slab_sample_count` uses the same inclusion rule before reading
any voxel. `Volume::slab_thickness_for` gives twice the step count on one
side times the step in millimetres. For a named slab, `named_slab_reach`
is the lesser of the distances in index steps from the still index to
either end. The worker refuses a named slab that exceeds that reach.

A non-finite or negative thickness, or a sample count that does not fit in
`u32`, is `VolumeError::SlabThickness` and allocates nothing. A zero
normal, a non-finite normal, a non-positive spacing, or a singular `M` is
`VolumeError::SlabNormal`.

Each included index is one `sample_at` call. A pixel with any absent
sample is `PlaneSample::Absent` in every slot of its column. It is not
stored zero and it is not a reduction of the samples that did land.

Composite display loads the centre sample. MIP, MinIP and average reduce
modality values after the graph stages them, then apply the existing VOI
once. `RenderGraph::show_slab` draws the column and uses the same LUT chain
as the other image passes.

## One patient point on a held plane

`HeldPlane::index_through_point` names the index of a `Pt<World>` on one
plane. The plane origin is the anchor plus the stored index times
`spacing_mm` along the normal. DICOM PS3.3 C.7.6.2.1.1 places that origin.
The offset is the point minus that origin, dotted with the stored normal.
The new index is the stored index plus that offset divided by `spacing_mm`.
For a unit normal this is the point minus the anchor, dotted with the
normal, divided by `spacing_mm`. The caller passes the stored direction
column. This function does not normalise it. Identity columns are already
unit, and assembly already normalises the slice column.

The call does not write the plane and does not read a voxel. It does not
read a UID. `Volume` still does not store `FrameOfReferenceUid`. It does
not call `reslice`. An index is not rounded and not clamped.

Spacing that is not finite and greater than zero, a normal whose length is
not finite and greater than zero, or a non-finite anchor, normal, index or
point is `PlaneSyncError::Unavailable`. A non-finite result is the same
error. There is no tolerance on the length. The same index is the result
on tier A, tier B and tier C. The function has no tier argument and creates
no device.

F-252's follow rule sits beside it. `HeldPlane::offset_from_plane` is the
signed millimetre offset of `point` from the plane's current origin, the
anchor plus the stored index times spacing along the normal, and
`index_through_point`, `follow` and the volume worker's draw distance all
call it, so they cannot disagree about where the plane sits or how far the
point is from it.

`HeldPlane::follow(point, extent)` names what the plane does for `point`, in
this order: the signed offset, then the dead zone, then the rounding. The
dead zone compares the offset itself, not a product rebuilt from an index.
An offset whose absolute value is below `DEAD_ZONE_MM`, 0.5 mm, is
`Follow::Kept`. Outside the dead zone the fractional index is
`index + offset / spacing_mm`, exactly what `index_through_point` returns,
rounded by `nearest_index` over `extent`. A rounded index equal to the held
index is `Follow::Kept`, otherwise `Follow::Moved(index)`. A
`FollowRefusal::Edge` refusal keeps the plane where it is, so the caller
reads it as "stay". `FollowRefusal::Unavailable` covers the same inputs
`index_through_point` refuses. The follow does not write the plane and does
not read a voxel or a UID, like `index_through_point`.

`nearest_index(fractional, extent)` is the rounding rule. The edges are
symmetric: a fractional index from `-0.5` to `extent - 0.5` inclusive maps
to the nearest whole index inside `0` to `extent - 1`, an interior tie goes
to the higher index, and a tie at either edge resolves inward, so `f = -0.5`
names 0 and `f = extent - 0.5` names `extent - 1`. A fractional index below
`-0.5` or above `extent - 0.5` is `FollowRefusal::Edge`, a non-finite
fractional index or a zero extent `FollowRefusal::Unavailable`. It is not
`(f + 0.5).floor()`, which maps `0.49999999999999994` to 1, and not
`f64::round`, which maps `-0.5` to `-1`. Its interior step is
`round_half_up_nonneg`, the one rounding step of the crate, shared with the
reslice sampler's `voxel_nearest`, so the cursor and the nearest-neighbour
reslice cannot round differently. `f - floor` is exact for every finite
non-negative `f64`, so the comparison with 0.5 is exact.

The display threshold and the page-pixel convention are the same module's
plain functions and constants, re-exported through `ocelli_viewport::link`
beside `HeldPlane`, so the rule exists once and no caller restates it:
`DISPLAY_THRESHOLD_MM`, 5.0 mm, cornerstone3D 5.8.2's `ReferenceCursors`
`displayThreshold`, with `within_display_threshold` its one comparison, which
is strict, `distance_mm.abs() < DISPLAY_THRESHOLD_MM`, so a point exactly 5 mm
from the plane is hidden,
`PAGE_PIXEL_CENTRE` with `page_from_index` and `index_from_page`, page pixel
`c` covering `[c, c + 1)` with its centre at `c + 0.5`, and `page_inside`,
`0 <= x <= width` and `0 <= y <= height`, edges included, a non-finite
coordinate outside. The arithmetic is `f64` CPU arithmetic, so tiers A, B
and C give the same answers, and none of it allocates.

## Two volumes on one patient plane

`Volume::sample_world` takes a `Pt<World>` and calls `sample_at`. The delta
is the point minus the volume origin. The column index is
`direction.col(0)` dotted with that delta, divided by `spacing[0]`. The row
index uses column 1 and `spacing[1]`. The slice index uses column 2 and
`spacing[2]`. DICOM PS3.3 C.7.6.2.1.1 stores `PixelSpacing` as row then
column, so `PixelSpacing[0]` is `spacing[1]`. A point outside the grid is
`PlaneSample::Absent`. It is not stored zero. A zero spacing makes the
quotient non-finite and the sample is absent for the same reason.
`sample_at` is the only sample kernel. `Volume::reslice`,
`Volume::reslice_oblique`, the slab column walk and `Volume::sample_world`
call it.

`FusionPlane` names the shared output. Pixel `(column, row)` is the origin
plus `column * column_mm` along `row_dir` plus `row * row_mm` along
`column_dir`. `plane_from_ortho` builds that plane for an axial, sagittal
or coronal index. Axial steps are `spacing[0]` and `spacing[1]`. Sagittal
steps are `spacing[1]` and `spacing[2]`. Coronal steps are `spacing[0]` and
`spacing[2]`. An index outside the volume, or a zero width or height,
returns no plane. The directions are stored as given. The presenter
accepts a direction whose length differs from 1 by at most the
image-orientation tolerance of 2e-6 and does not renormalise it. A
direction of length 2 is refused.

Two volumes are drawn together only when the caller passes the same
`FrameOfReferenceUID` string for both and neither string is empty. A
trailing space is a different string. The volume still does not store the
UID. There is no SUV and no patient weight.

## Orthographic volume camera

The renderer fits the physical voxel box to the device extent and keeps
the fitted scale across orbit angles. The volume basis maps the camera
right, down and forward axes to patient millimetres. Pan uses the first
two axes in millimetres. Every device pixel starts its own parallel ray
at the pixel centre. Its parameter stays in patient millimetres after
the conversion to continuous voxel indices.

The volume worker starts this route from the immutable F-203 residency.
It binds only the selected-level bricks the camera's ray hull meets, or the hull's
intersection with the F-122 Depth band, and checks that count against the
admitted atlas cell capacity before uploading. A camera that sees none of
the volume binds the first ready brick, which no ray reaches. A first entry
whose complete visible set the budget cannot admit reports resource pressure
and keeps the previous image, or leaves the cell. Subsequent requests advance
GPU residency, and the camera only samples complete bricks that the graph
has bound. A signed Depth step prepares one adjacent brick-width of lookahead
after the mandatory union, and a reversal, orbit, reset or level change
releases the stale speculative cells before the next mandatory admission.
The worker's applied facts report resident and total bricks separately, and
the hit and miss counters move at the accepted bind rather than at upload.

The View sidebar can price a proposed zoom for a settled 3D cell. The
worker selects from the ready pyramid using the fitted camera and Depth,
then counts the same keys the ray would bind at the selected level. The
summary leaves the drawn camera, level and frame in place. Changing the
source, camera, extent, Depth or appearance invalidates the proposal.
Apply sends the proposed controls through the regular ray request.

## Tiers A, B and C

Not applicable for A and B as a device path. The volume is host memory and
this crate creates no device. `Volume::resident` runs on the host on tier A,
tier B and tier C. The brick upload in `ocelli-render` refuses an axis
longer than the device's reported 3D limit. The pinned tier B floor for that limit is
256, which is the size a brick edge of 128 is guaranteed to fit. This crate
does not clamp the reported limit and does not apply the check. Tier C
assembles the same volume, because there is no device path to diverge from.

## Live fusion volume ownership

The folder viewer pairs two monochrome volumes whose nonempty Frame of
Reference UIDs agree. It samples each provider at the patient position of
the base plane independently. A detached folder overlay is admitted through
a claimed staging lease. A DICOMweb overlay uses bounded membership and
instance staging with encoded source identity checks. The fusion worker
checks the top-level Frame of Reference UID on every staged member before
volume geometry or pixel decode. An already held volume supplies its
admitted frame identity without another staging pass.

The worker pins the exact resolved pair for the live viewport and checks
the generation and ticket on updates, probes and release. Pending detached
work can be canceled independently of the committed pair. An absent
sample retains its own mask and yields no stored value in a probe. A
present stored zero applies the source's own LUT chain.

## What this does not do

A volume enumerates bricks through `BrickGrid` from `ocelli-cache`, via
`Volume::brick_grid`. It does not keep a second decomposition.
`Volume::ready_bricks` lists brick coordinates whose slices have all landed,
in `index_of` order, x fastest. A brick whose z range includes an absent
slice is left out, because uploading it would invent zeros.
`Volume::resident` is true when `brick_of` succeeds for that voxel and
`brick_is_ready` is true for its brick. A voxel outside the dimensions is
false. The check does not build the ready list and does not read a coarser
level. This crate still creates no texture. `RenderGraph::sync_volume` in
`ocelli-render` uploads a ready brick. `RenderGraph::show_ortho` uploads one
orthographic plane, complete under `Background::Refuse` and carrying absent
texels under `Background::Mask`. `RenderGraph::show_slab` uploads one thick slab from
`slab_samples`. `RenderGraph::show_fusion` samples both volumes through
`sample_world` and does not publish a fused CPU image. Pixels stay in the
store and do not cross the worker boundary.

## Worker-local model input and output

The direct inference API takes a fixed-shape float32 input, output and
their ONNX names. The volume worker checks the live cell generation
before binding and again after runtime work and cleanup. It rejects
expired generations, incompatible tensor metadata and an occupied
destination. The provider and its matching Asyncify runtime are fetched
from the viewer's own origin as needed. The page sends prompt coordinates,
a local file and the addressed viewport identity to the volume worker.

The worker can prepare an input from a fully resident level-zero voxel box.
The explicit XYZ origin and extent address the held volume and its timepoint.
All intersecting atlas cells must exist at their true extents. Missing cells
return a refusal before submission. The compute pass loads the atlas texels
and applies the volume's agreed modality rescale once, before any VOI or
display transform would apply. It writes dense float32 in
`[1, 1, depth, height, width]` order with x contiguous. The cell must hold the addressed source
whenever it submits the prepared lease for inference.

### Local point and box prompts

The Acquired MPR route uses the held stack position to resolve the seed's
spatial z coordinate. The fitted display transform is reversed before
mapping the pointer to a source column and row. The renderer admits and
pins the level-zero atlas cells through the pack submission. The packer
resolves the whole volume on the current device and applies modality
rescale before the model reads the tensor.

A compatible single-file ONNX model receives `samples` and `prompt` and
writes `scores`. Volume tensors use `[1, 1, depth, height, width]`. The
prompt is eight float32 values in the order kind, the two inclusive XYZ
corners, and the propagation flag. A point repeats both corners. Masks
apply to the seed slice or the matching acquired slices of the volume.

The worker reads at most one model file and prepares one tensor set at a
time. Each prompt is checked against its viewport, generation, held source,
display revision and attempt. GPU mask preparation finishes before the
worker switches bindings. Release and source replacement drop the mask.

Prompted SEG export holds the GPU texture attached to a successful prompt
publication. On request the volume worker checks the viewport, generation,
residency and publication. It reads back the mask within the export budget
and maps the seed or propagated layers to the original spatially ordered
source records. The same owner is checked again before returning the
complete Part 10 artifact for download.
