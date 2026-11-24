# F-203, Orthographic and oblique MPR in the single showcase viewer

**Status**: draft
**Epic ref**: E38.13
**Sprint**: S49
**Estimate**: 6w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md:20`, section 7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders,
storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's
downlevel profile: fragment shaders only, no compute, no storage buffers, a
conservative 3D-texture floor of 256. Every feature declares the tier it
needs; the tier resolves once at startup.
```

`docs/hld/16-volume-representation.md:19-27`, section 19, the normative
volume struct this story consumes:

```rust
pub struct Volume {
    pub dims: [u32; 3],
    pub spacing: [f64; 3], // mm
    pub origin: Pt<World>, // IPP of the first slice
    pub direction: glam::DMat3, // derived from ImageOrientationPatient
    pub voxel: VoxelKind, // U8 | I16 | U16 | F32
    pub data: VoxelStore, // one contiguous allocation, x fastest
    pub levels: Vec<Level>, // multiscale; level 0 is full resolution
    pub present: bitvec::BitVec, // per-slice, for progressive assembly
}
```

`docs/hld/23-performance-rules.md:20-28`, section 26:

```text
- No allocation in the render loop.
- One queue.submit() per frame.
- Prefer a uniform update to a texture update. Window/level is thirty-two
  bytes, not a re-upload.
- Batch pointer events into one command buffer per animation frame. Never
  cross the boundary per event.
- Measure with the benchmark harness before optimising anything. The
  intuitions that work in JavaScript do not transfer.
```

`docs/hld/B-parity-surface.md:24`, Appendix B, the row this story touches:

```text
| Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR,
VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
```

D-11 (`docs/hld/DEVIATIONS.md:28`) pins the parity reference to
cornerstone3D 5.8.2, because v5.8.9 does not exist. D-07
(`docs/hld/DEVIATIONS.md:24`) requires every tier-gated feature to declare
its CPU answer.

DICOM PS3.3 C.7.6.2, Image Plane Module, transcribed from the current
standard text at dicom.nema.org:

```text
Pixel Spacing (0028,0030), Type 1: "Physical distance in the patient between
the center of each pixel, specified by a numeric pair - adjacent row spacing
(delimiter) adjacent column spacing in mm. See Section 10.7.1.3 for further
explanation."

Spacing Between Slices (0018,0088), Type 3: "Spacing between adjacent slices,
in mm. The spacing is measured from the center-to-center of each slice."

C.7.6.2.1.1: "Image Position (Patient) (0020,0032) specifies the x, y, and z
coordinates of the upper left hand corner of the image; it is the center of
the first voxel transmitted. Image Orientation (Patient) (0020,0037)
specifies the direction cosines of the first row and the first column with
respect to the patient."

Equation C.7.6.2.1-1 maps an integer pixel location (i,j) to the patient
coordinate system as Pxyz = Sxyz + Xxyz * (delta-i) * i + Yxyz * (delta-j) * j,
where, in the standard's own words:
  Sxyz  "The three Values of Image Position (Patient) (0020,0032)."
  Xxyz  "The Values from the row (X) direction cosine of Image Orientation
         (Patient) (0020,0037)."
  Yxyz  "The Values from the column (Y) direction cosine of Image
         Orientation (Patient) (0020,0037)."
  i     "Column integer index to the image plane. The first (entire) column
         is index zero."
  delta-i  "Column pixel resolution of Pixel Spacing (0028,0030) in units of
            mm."
  j     "Row integer index to the image plane. The first (entire) row index
         is zero."
  delta-j  "Row pixel resolution of Pixel Spacing (0028,0030) in units of mm."

"Additional constraints apply: The row and column direction cosine vectors
shall be orthogonal, i.e., their dot product shall be zero. The row and
column direction cosine vectors shall be normal, i.e., the dot product of
each direction cosine vector with itself shall be unity."
```

So the first PixelSpacing value is the distance between adjacent rows and
rides the column cosine. The second value is the distance between adjacent
columns and rides the row cosine. This ordering is the exact place where the
sprint's non-square-pixel defect lives.

The sprint's defect class, `docs/sprints/CURRENT_SPRINT.md:61`, quoted as two
separate sentences of one paragraph (the ellipsis joins them, and the second
sentence names F-252 and F-254's cases, not F-203's):

```text
F-203's MPR, F-253's slabs and F-254's fusion resample a source volume, and
the quietly wrong case is sampling it in voxel index order while calling the
result patient space, which shows a shifted or sheared copy of the anatomy.
...
the quietly wrong cases are scaling the column direction with
PixelSpacing[1] instead of PixelSpacing[0], which stretches positions along
the column direction by the ratio of the two spacings on non-square pixels,
and is invisible on square ones, and taking slice spacing from a
SpacingBetweenSlices tag instead of from consecutive projected IPPs, which
misplaces every slice when frames overlap or gap.
```

The refusal rule this plan's refusals follow, `CURRENT_SPRINT.md:61`, quoting
F-242's plan there: "A corrupt slice refuses the frame by name and keeps the
last good frame. No error concealment is applied".

## What the specification does not cover

The HLD specifies the `Volume` struct (section 19) and the tier rule
(section 7) but says nothing about MPR controls, plane production routes or
viewer layout. Grep over `docs/hld/` for MPR, reslice, orthographic,
sagittal and coronal returns only the tier paragraph, the migration order
("stack viewports first ... then MPR, then 3D",
`docs/hld/09-migration.md:24`) and the Phase 1 scope line
(`docs/hld/01-purpose-and-scope.md:24`). This plan therefore decides, and a
reviewer should challenge, the following:

1. The wire route and its request and reply fields. The reply reuses the
   `Preview` field vocabulary (`examples/folder-viewer/src/preview.rs:141-191`)
   plus plane geometry facts. Exact JSON keys are implementation detail.
2. Control placement in `page.html`. An orientation mode per viewport cell
   (stack, acquired, axial, sagittal, coronal, oblique), a slice or index control per
   cell and an oblique angle input join the existing viewport controls next to
   the tile-mode vocabulary (`examples/folder-viewer/src/page.html:1266`).
   Stack is the way back out of MPR: it returns the cell to the acquired
   frame, where the per-frame tools work again. The named planes are
   patient-space planes resolved in Rust (Lead ruling for
   D2 below and the Scope section).
3. Per Lead ruling 2, MPR is an orientation mode of each viewport cell, chosen
   per cell, and the page's layout picker already offers 1 by 1 up to 3 by 3
   cells (`page.html:898-908`, help text `page.html:1265`). An MPR preset sets
   the 3 by 1 arrangement, one row of three cells, `data-columns` 3 and
   `data-rows` 1 (`page.html:901`, where the picker's "1 by 3" button at
   `page.html:905` is one column of three rows and is not the preset), whose
   three cells show the patient-space axial, sagittal
   and coronal planes of the outlined cell's series, sharing
   one cached volume. The one-viewport story of the earlier draft is
   superseded. A separate MPR-only layout is still not built. Tile mode stays
   out of scope.
4. A folder holding slices of more than one frame of reference or more than
   one orientation group refuses MPR by name instead of picking a candidate,
   because `group_volumes` returns one candidate per group
   (`crates/ocelli-volume/src/lib.rs:148-164`, `docs/lld/volumes.md:30-34`)
   and choosing one silently would draw a partial volume.
5. The remote route is named unavailable in this story. See Scope and Open
   question 1, which now carries a third option beside the two cuts.
6. No tolerance, error bound or deviation is changed by this plan.

## Problem and reproducer

At the current source tree, open the folder viewer, open a local folder of
axial CT slices, and look for a way to view the series as sagittal or
coronal or an oblique plane. There is none. `more.html` records the gap:
"Orthographic and oblique MPR are built in the library"
(`examples/folder-viewer/src/more.html:356`) and the F-203 row reads
"No MPR viewport on Images" (`more.html:166`). The library capability exists
and is tested in the crates. The showcase viewer cannot reach it.

The reproducer is concrete. `Volume::reslice`,
`Volume::reslice_oblique`, `present_plane` and `present_cpu_plane` all exist
and pass their crate tests. The viewer's local route draws a stack by
posting each file to `POST /file` (`examples/folder-viewer/src/page.html:4680`)
and painting per-frame grey replies from `POST /preview` into a 2D canvas
(`page.html:7302-7330`). Nothing server-side ever assembles a `Volume` for
the viewer, and nothing page-side offers a plane.

This is a story because the capability is split across the boundary between
the library and the user-facing application, which is exactly what the
backlog row and the More audit record.

## Scope, API and compatibility

In scope, local route end to end:

- A new `POST /mpr` route in the server's route table
  (`examples/folder-viewer/src/serve.rs:593-668`, where every data route is
  declared). The request names the held files of one series by their file
  ids (the page received them from `POST /file`, whose route calls
  `insert_posted` at `serve.rs:2587`, defined `held.rs:1582`), the viewport
  cell, the orientation mode (acquired, axial, sagittal, coronal or oblique),
  the still index or, for oblique, the two angles, plus the window selection
  and invert flag the preview route already carries. The window selection is
  a preset or a numeric window only. A file window index on a plane is
  refused by name, because the file's window pairs are per frame
  (`preview.rs:178-184`) and a plane is not one frame.
- A DICOM-to-frame conversion, designed here because the viewer's decode path
  produces `HeldFrame` (`preview.rs:761-799`), which carries no
  `ImagePlane`, no IPP and no frame of reference. One named function,
  `frame_plane`, in the new viewer module
  `examples/folder-viewer/src/mpr.rs` reads Image Position (Patient), Image
  Orientation (Patient),
  PixelSpacing, Rows, Columns and Frame of Reference UID from each accepted
  file and builds `ImagePlane::new` through `PixelSpacing::new(row_mm,
  column_mm)` (`crates/ocelli-pixel/src/image_plane.rs:82-87`, whose
  parameter order is DICOM's row-then-column) and `DecodedFrame::new`
  (`crates/ocelli-cache/src/image.rs:315-319`), in the style of
  `crates/ocelli-volume/tests/construct.rs:48-66`. Its refusals are named:
  missing or non-finite IPP, IOP or PixelSpacing, a zero spacing on a
  non-singleton dimension, and a missing Frame of Reference UID. The
  conversion is the only place in F-203 where the two values of `0.8\1.6`
  can be swapped, and it is pinned by a route test over real DICOM bytes.
  `ocelli-volume` joins `examples/folder-viewer/Cargo.toml`, which does not
  depend on it today (`Cargo.toml:13-28`).
- Server-side plane production: check the candidate's slices agree on the
  modality transform, group with `group_volumes`
  (`crates/ocelli-volume/src/lib.rs:148-164`), check the assembled byte size
  against the volume budget, assemble with `Volume::construct`
  (`lib.rs:605`), cache with `VolumeCache`
  (`lib.rs:1113-1146`, keyed by `VolumeKey { series }`, `lib.rs:1104-1107`),
  reslice with `Volume::reslice` (`crates/ocelli-volume/src/ortho.rs:120`)
  for named and acquired planes and `Volume::reslice_oblique` (`ortho.rs:165`)
  for the user oblique. A series whose
  slices disagree on Rescale Slope, Rescale Intercept or the modality LUT
  type refuses by name before construction, because `construct` applies no
  modality or VOI LUT (`docs/lld/volumes.md:99`) and interpolating stored
  units through one slice's slope would be a quietly wrong value. A series
  whose slices carry a Modality LUT Sequence refuses by name before
  construction too, because `ModalityTransform::apply` then reads the
  sequence's table (`crates/ocelli-pixel/src/lut.rs:251-254`) and
  `LutDescriptor::lookup`'s index is the last table input at or below the
  sample (`lut.rs:185-188`), which floors a fractional sample onto a table
  step, and interpolating stored values before a non-linear table is not
  the table of the interpolated anatomy. The byte
  size is `dims[0] * dims[1] * slice count * VoxelKind::bytes_per_voxel()`
  (`lib.rs:63`), computed from the prepared candidate before `construct`
  allocates the store, and a volume over the budget refuses
  `VolumeOverBudget` by name and keeps the last drawn plane. The budget is
  a field of the viewer config whose default is a named constant beside the
  route, as `ViewerConfig.cache_bytes` defaults to `held.rs:31`'s constant
  (`held.rs:56-58,74`), so a route test can set a small budget and one test
  pins the constant's default. `VolumeOverBudget` is a viewer error beside
  the route, not a `VolumeError` variant (`lib.rs:169-290`'s enum has no
  such variant), so `docs/lld/volumes.md` stays unchanged.
- Construction is single-flight per cache key in the shared viewer state.
  Each connection runs on its own thread (`serve.rs:363`), so the preset's
  three cells can each send a first `/mpr` for one uncached series, and
  without single-flight up to three `Volume::construct` calls would run and
  allocate at once, two of them displaced at `VolumeCache::insert`, while
  the byte-size check admits each one alone. A constructing marker makes
  later requests for the same key wait inside the round permit or refuse
  busy by name, the construction runs inside one `acquire_round` permit
  (`held.rs:1531`, taken at `serve.rs:2893`), and after `construct` returns
  the route re-checks that every id is still held and owned before
  `VolumeCache::insert`, dropping the volume otherwise, so a `/forget`
  during construction cannot leave an entry for ids that no longer exist.
  The route's decodes are not stored, as `/series-window`'s doc states
  (`serve.rs:2873`), because the held LRU accounts posted bytes and decoded
  frames in one budget (`held.rs:3-8`) and the route's own decodes could
  otherwise evict later files of the series it is assembling. A series
  whose files cannot all be held together under that budget is refused by
  name, not answered with a 410 loop.
- Named planes are patient-space planes, resolved in Rust by `named_plane`
  in the new viewer module `examples/folder-viewer/src/mpr.rs` against the
  volume's direction cosines. "Acquired" is the volume's own slice index,
  served by `Volume::reslice` with `OrthoPlane::Axial` (`ortho.rs:43-46`),
  which is the acquired plane whatever the acquisition. Axial, sagittal and
  coronal name the patient axis: the still axis is the volume axis whose
  unit direction is nearest that patient axis, so on an obliquely acquired
  volume the named plane is the nearest volume plane, not the exact patient
  plane cornerstone draws, and the two display axes take
  their directions from cornerstone3D 5.8.2's `MPR_CAMERA_VALUES`
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/constants/mprCameraValues.js:3-17`:
  axial `viewUp` `[0,-1,0]` and `viewRight` `[1,0,0]`, sagittal `viewUp`
  `[0,0,1]` and `viewRight` `[0,1,0]`, coronal `viewUp`
  `[0,0,1]` and `viewRight` `[1,0,0]`), so superior is at the top of a
  sagittal or coronal plane and a coronally acquired series shows its
  axial plane correctly under "axial". Each named plane is produced from
  `Volume::reslice` (`ortho.rs:120`) on the resolved still axis plus an
  exact integer index mapping, never through `reslice_oblique`
  (`ortho.rs:165`), which stays for the user oblique only: `fill_oblique`
  recomputes every index as `dot(direction, patient - origin) / spacing`
  (`ortho.rs:188-192`) and `sample_at` floors it and reads the `+1` corner
  whenever the fraction is not exactly zero, with `container_at` returning
  `None` past `dims` (`ortho.rs:236-284`, `ortho.rs:287-289`), so one
  multiply and divide in floating point can put a far edge past `dims` and
  every pixel beyond it comes back `Absent` (on the AC1 coronal plane,
  column 3 sits at `3 * 1.6` = `4.800000000000001` and the recomputed index
  is `3.0000000000000004`, so corner i = 4 leaves `dims[0]` = 4). The
  display row direction is `viewRight` and the display column direction is
  `-viewUp`: each display axis runs along the volume axis its direction is
  nearest, the output index for that display axis is the exact index along
  that volume axis, reversed where the volume axis opposes the display
  direction, and the extent and spacing along each display axis are the
  extent and spacing of the volume axis it runs along. No index is
  recomputed in floating point. `Volume::reslice` does not have this
  failure, because `voxel_of` (`ortho.rs:356-364`) passes integer indices
  straight to `sample_at`.
- A user oblique is built by
  `oblique_plane`, a Rust function in the new viewer module
  `examples/folder-viewer/src/mpr.rs` (see Dependencies and write ownership),
  with the stated signature
  `oblique_plane(volume, base_plane, horizontal_degrees, vertical_degrees)
  -> Result<ObliquePlane, VolumeError>`, from two angles in degrees: a first
  rotation of the base plane's `viewUp` about the base plane's horizontal
  axis, then a second rotation of the display row direction about that
  rotated `viewUp`, both right-handed. The vertical axis is `viewUp`, screen
  up, so the display column direction is the negated rotated `viewUp`. The
  base plane is the cell's current named plane, axial by default, and the
  centre is the volume centre whatever the base plane, so the centre pixel
  is the volume centre. The output spacing is the smallest of the volume's
  three spacings and the extent is the projection of the volume's bounding
  box: the sample count along each display axis is that extent in
  millimetres divided by the output spacing, plus one, rounded up to an odd
  count.
- Windowing: plane samples are windowed per sample through the one
  `LutChain` the preview builds (`preview.rs:1749-1750`) with
  `LutChain::apply` on the sample's `f32` value, never through
  `stored_sample_table` (`crates/ocelli-pixel/src/lut.rs:662-679`), which
  has one entry per integer bit pattern and would need an unstated rounding
  of a fractional sample. The windowed display value becomes a byte through
  `display_index` (`crates/ocelli-render/src/colour.rs:554`), the nearest
  byte with an exact tie sent up, which is the named byte rule. The plane's
  initial window is the series' sorted slice 0's file window (the volume
  origin slice, `lib.rs:1039-1042`) when present, otherwise the automatic
  window the stack route already uses. The same PS3.3 C.11 rules as the
  stack route. An `Absent` sample (`ortho.rs:59-66`), which a user
  oblique's corners can produce on an in-extent plane and which a named
  plane must never produce (AC14), paints as the empty background and the
  reply names its count.
- The `/mpr` reply gets its own Rust post-pass, not `finish_preview`
  (`preview.rs:1790`), because `finish_preview` fills width, height, facts
  and calibration from the acquired `HeldFrame` and applies that frame's
  overlay and shutter mask. The plane post-pass supplies width and height
  and the spacing facts from the `OrthoImage` itself
  (`ortho.rs:70-80`), so a sagittal plane of the AC1 fixture reports
  `column_mm` 0.8 and `row_mm` 10.0 and not the acquired slice's 0.8 and
  1.6, and the page's existing aspect path
  (`page.html:5521-5525`, applied at `page.html:6463-6466`) paints the plane
  at its own aspect. Edge letters come from the plane's own display row and
  column cosines through the existing `direction_letter`
  (`preview.rs:3218-3232`) and `opposite` (`preview.rs:3234`) in the
  `orientation_letters` pattern (`preview.rs:3187-3210`, which orders the
  four letters left, right, top, bottom). On the AC1 fixture the sagittal
  reply reads left A, right P, top H, bottom F and the coronal reply reads
  left R, right L, top H, bottom F, and the sagittal reply's aspect through
  `greyAspect` (`page.html:5521-5525`) is `aspectX` 1 and `aspectY` 12.5.
  The post-pass and the pointer provider live in the new `mpr.rs` module
  and reuse `direction_letter` and `opposite`, which are private to
  `preview.rs` today (`preview.rs:3218,3234`), so `preview.rs` joins the
  write set. Overlays and
  display shutters are named not applied on a resliced plane: PS3.3 C.9.2
  and C.7.6.11 describe the acquired image. Pixel arithmetic exists once,
  in Rust. No formula is re-created in JavaScript and no pixel crosses a
  boundary as a formula.
- Series identity and revalidation, following the `/series-window`
  precedent (`serve.rs:2867-2877`: every id checked before any is decoded,
  a 410 naming every gone id inside one decode permit, and that route's own
  statement "This process keeps no series state"): `/mpr` is the first
  series state in this process, and says so beside the route. The cache key
  is derived from the request's sorted file id set and the
  page token. A repeated id in the request body refuses by name before any
  decode, so the key's id set is duplicate-free by construction, and
  `DuplicatePosition` stays for two distinct ids holding one file's bytes.
  The id set and the owning page token are stored beside the
  cached volume. Both `/forget` forms invalidate (`serve.rs:2831-2865`, the
  id list form and the `page <token>` form). A gone id is refused with 410
  naming every gone id before any decode (`serve.rs:2919` names them all at
  once, so one round of posts covers them), the page reposts once and
  retries as it already does for `/preview` (`page.html:4709-4712`), and
  because the repost returns fresh ids the id-set key misses and the volume
  is rebuilt. The request's page token must
  own every named id.
- Page controls per cell: the orientation mode (stack, acquired, axial,
  sagittal, coronal or oblique), the still index or angles,
  and the MPR preset that sets the 3 by 1 layout (`data-columns` 3,
  `data-rows` 1) with the three orthogonal
  planes of the outlined cell's series, three cells sharing one cached
  volume. Stack returns the cell to the acquired-frame stack view, where
  the per-frame tools work again, and a pending `/mpr` reply at the moment
  of the switch is discarded by generation. Plane requests ride the same
  one batched request per animation
  frame discipline the preview uses (`page.html:1133-1136`) and paint
  through the existing `paintGrey` path (`page.html:7302`). In an MPR cell
  the value and the patient position under the pointer come from a Rust
  plane provider served beside the route, computing the patient point of
  plane pixel `(c, r)` from the `ObliquePlane` equation
  (`ortho.rs:15-20`), with the pointer fixture row in Tests as its
  hand-computed values. Measure, region, histogram, marks, display shutters,
  overlays and F-209 links refuse by name in an MPR cell, each keeping the
  cell's plane, with a test each.

Explicit non-goals:

- Linked cursor, slab modes, volume rendering and fusion slices. They move
  to F-252 cursor, F-253 slabs, F-254 fusion, F-255 and F-256 volume
  rendering, and F-257 prior-study reading, per the allocation note
  (`docs/sprints/allocation.json:2693`) and the backlog rows
  (`docs/sprints/BACKLOG.md:440-445`). F-209's link refuses by name when
  either cell is in MPR mode and is not extended
  (`docs/sprints/BACKLOG.md:358`, `crates/ocelli-viewport/src/link.rs:51,113`),
  because its reference lines read per-frame plane tokens and an MPR cell
  shows no acquired frame. The synced window is reused unchanged.
- The remote route. The F-202 render worker owns the DICOMweb display and
  draws through the wasm CPU raster on every tier, never requesting an
  adapter (`examples/folder-viewer/src/render-worker.js:7-11`). The wasm
  boundary exposes no volume or reslice surface today (the crate sources are
  `canvas.rs`, `cpu_resize.rs`, `lib.rs`, `panic.rs`, `remote.rs`,
  `remote_waveform.rs`, `session.rs`, `tier_label.rs`, `video.rs` and a
  `video/` directory under `crates/ocelli-wasm/src/`, and grep finds no
  reslice or volume export). Producing an MPR plane on the remote route
  needs new wasm exports for volume assembly and reslice. F-203 names
  remote MPR unavailable rather than drawing a second, weaker copy of the
  feature. Open question 1 holds this cut, its wasm-surface option and the
  native-assisted option for the operator.
- Tilted stacks as MPR sources. `TiltedVolume` has no reslice. Grep shows
  `reslice`, `reslice_oblique` and `reslice_nearest` exist only on `Volume`
  (`ortho.rs:83 impl Volume`). A sheared stack is refused by name. Drawing
  its samples straightened would be the defect this sprint exists to catch.

Compatibility: existing S46 to S48 viewer workflows remain reachable and
unchanged. The stack route, window presets, links, marks and conformance
controls are not modified. A series that refuses MPR keeps its stack view.
The per-frame tools keep their stack behaviour everywhere. In an MPR cell
they refuse by name and the cell keeps its plane.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Page orientation controls per cell, `page.html` | New `POST /mpr` route, `serve.rs` route table at `serve.rs:593-668` | One batched request per animation frame, generation checked on reply, mode chosen per cell | Plane grey painted via `paintGrey` (`page.html:7302`), plane facts and refusals named |
| DICOM-to-frame conversion | `frame_plane` in the new `mpr.rs` module, through `PixelSpacing::new(row_mm, column_mm)` (`image_plane.rs:82-87`) and `DecodedFrame::new` (`image.rs:315-319`) | Runs per accepted file before grouping. Refusals named in Scope | `DecodedFrame` per file, or a named refusal |
| `POST /mpr` route | Modality agreement check, Modality LUT Sequence refusal, byte-size check, `group_volumes` (`lib.rs:148-164`), `Volume::construct` (`lib.rs:605`) single-flight per cache key inside one `acquire_round` permit, `VolumeCache` (`lib.rs:1113`) | Refuses a folder that is not one volume, a modality disagreement, a Modality LUT Sequence, a repeated id, an over-budget volume, a gone id and a multiframe source, by name, before reslicing. Re-checks every id after `construct`, before insert | Grey reply or named error, last usable view kept |
| Named-plane resolution | `named_plane` in the new `mpr.rs` module, Rust resolution against the volume's direction cosines and `MPR_CAMERA_VALUES` (`mprCameraValues.js:3-17`) | "Acquired" is `Volume::reslice` with `OrthoPlane::Axial` (`ortho.rs:43-46`, `ortho.rs:120`). Named planes are `Volume::reslice` on the nearest still axis plus an exact integer index mapping against `viewRight` and `-viewUp`, superior at the top, never `reslice_oblique` | `OrthoImage` with the plane's own `column_mm` and `row_mm` (`ortho.rs:70-80`) and zero `Absent` samples (AC14) |
| Plane post-pass | Own Rust post-pass beside the route, never `finish_preview` (`preview.rs:1790`) | Width, height and spacing facts from the `OrthoImage`, edge letters from the plane's cosines through `direction_letter` (`preview.rs:3218`) | Reply facts the page's aspect path consumes (`page.html:5521-5525`) |
| Windowing | One `LutChain` (`preview.rs:1749-1750`), `apply` per sample on the `f32` value, bytes through `display_index` (`colour.rs:554`) | Sorted slice 0's file window when present, otherwise the automatic window. Preset or numeric only. Same PS3.3 C.11 rules as the stack route. A Modality LUT Sequence refuses before construction | Grey bytes windowed per sample, no rounding of the sample, the byte from `display_index` |
| Pointer value and patient position in an MPR cell | Rust plane provider beside the route, from the `ObliquePlane` equation (`ortho.rs:15-20`) | Served for the plane's cell, one request per batched move like the drag probe (`page.html:1246`) | Modality value and patient point of plane pixel `(c, r)` |
| Measure, region, histogram, marks, shutters, overlays, F-209 link in an MPR cell | Refused by name beside the route and in the page | Stack cells unaffected, the MPR cell keeps its plane | Named refusal per tool, each with a test |
| Tier A and tier B library path | `present_plane` (`crates/ocelli-render/src/ortho.rs:49-65`) through `RenderGraph::show_ortho` (`docs/lld/viewport.md:277-287`) | Tier C refused as `TierCUnavailable` before the image is read (`ortho.rs:54-56`) | Crate tests. Note: the showcase route does not use this path on any tier |
| Tier C library path | `present_cpu_plane` (`ortho.rs:108-136`), F-X004 (`docs/lld/feature-availability.md:36`) | Linear raster refused as `SecondInterpolant` before the image is read (`ortho.rs:116-118`) | Crate tests. Note: the showcase route does not use this path either |
| Showcase local route, every tier | Server-side Rust reslice, per-sample `LutChain`, plane post-pass, page `paintGrey` | Identical answer on tiers A, B and C, because no GPU and no wasm surface is involved | The same plane on every tier |
| Showcase remote route | None. Refused by name on tiers A, B and C | Open question 1 holds the cut and its third option | Named refusal, stack frame kept |
| More matrix and user docs | `more.html:166,232,354-356`, `use.html:957` | Status moves from not-yet to the actual reachable workflow | Single-viewer inventory names local available, remote unavailable, and names each per-frame tool as not yet available on MPR planes |

The owner of units is the provider. Millimetres are f64 end to end in
`ocelli-volume` and `ocelli-pixel`. The page receives final grey bytes and
never rescales a spacing or reprojects a point.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Stack view of a local series in one cell | User selects an orientation mode in that cell | That cell enters MPR mode, one plane drawn, plane facts shown. Other cells unchanged | Series with fewer than two slices refuses `TooFewSlices` (`lib.rs:897-899`), stack view stays |
| MPR cell, plane requested | Mode or still-index change | Next plane drawn from the cached volume, one request per frame batch | Out-of-range index refuses `PlaneOutOfRange` (`crates/ocelli-volume/src/ortho.rs:225-231`), current plane stays |
| MPR cell, oblique requested | Two angles in degrees | Plane built by the Rust oblique constructor, base plane the cell's current named plane, axial by default, centred at the volume centre, drawn through `reslice_oblique` | Non-finite or unsampleable plane refuses `ObliquePlane` (`ortho.rs:180`), last plane stays |
| MPR cell, per-frame tool used (measure, region, histogram, marks, link, shutter or overlay toggle) | Tool activation in the MPR cell | Named refusal, the cell's plane and the stack cells stay as they were | No tool reads the acquired slice at the plane's pixel position |
| MPR preset chosen | Preset activation | The 3 by 1 layout (`data-columns` 3, `data-rows` 1), three cells show the patient axial, sagittal and coronal planes of the outlined cell's series from one cached volume | Any cell's refusal keeps that cell's last view |
| Folder is not one volume | MPR requested | Refusal names the reason (frame of reference or orientation split, shear) | Stack view stays, no partial volume is drawn |
| Candidate slices disagree on rescale slope, intercept or type, or carry a Modality LUT Sequence | MPR requested | Refused by name before construction | Stack view stays, no volume assembled |
| Assembled byte size over the configured volume budget | MPR requested | Refuses `VolumeOverBudget` by name after the size check, before `construct` allocates | Last drawn plane stays |
| Source is a multiframe object | MPR requested | Refused by name | Stack view stays |
| `/mpr` request body names one id twice | MPR requested | Refused by name before any decode, so the key's id set is duplicate-free by construction | Stack view stays, no decode runs |
| Two posts of one file, two distinct ids | MPR requested | `group_volumes` holds two slices at one position, `Volume::assemble` refuses `DuplicatePosition` (`lib.rs:951-952`) | Stack view stays. The page posts each file once (`page.html:4677-4684`) |
| `/forget` arrives, either form | Id list or `page <token>` (`serve.rs:2831-2865`) | The series' cached volume and its id set are invalidated | Next request reassembles or refuses |
| `/forget` arrives while construction runs | Id list or `page <token>` during a single-flight construction | The finished construction re-checks the ids, finds them gone and drops the volume | No cache entry for ids that no longer exist, the next request reassembles or refuses |
| Three cells' first `/mpr` requests race on one uncached series | Preset activation on a cold cache | One construction counted, the other two requests wait on the constructing marker inside one round permit | Not three constructions with two displaced at `VolumeCache::insert` |
| `/mpr` names a gone id | MPR requested | 410 naming every gone id, before any decode, per the `/series-window` precedent (`serve.rs:2867-2877`) | Last usable view stays |
| A held file of the series is evicted, then a plane step | Plane requested after eviction | 410 names every gone id, the page reposts once and retries (`page.html:4709-4712`, the `/preview` path), the fresh ids miss the id-set key and the volume rebuilds once, then the plane draws | One repost round, one rebuild, no 410 loop |
| The series' files cannot all be held together under the held budget | MPR requested | Refused by name before assembly, as a viewer refusal beside `VolumeOverBudget` | Not a 410 loop, stack view stays |
| Source or series changes while `/mpr` pending | Reply arrives late | Reply's generation no longer matches, discarded before paint. A `/forget` from another cell's page token invalidates before reuse | No stale plane paints over the new source |
| MPR cell returns to stack mode | Stack mode chosen in that cell while its `/mpr` request is pending | The cell returns to the acquired-frame stack view, where the per-frame tools work again, and the late reply is discarded by generation | No stale plane paints after the switch |
| Server process restart | Volume cache empty | Volume reassembles on the next request | No cross-restart cache identity is claimed |

Invariants spanning consumers: a plane's samples are patient-space samples of
the one assembled volume, and a named plane's display axes follow
`MPR_CAMERA_VALUES` (`mprCameraValues.js:3-17`), so superior is at the top of
sagittal and coronal. In an MPR cell the only position and value consumer is
the plane provider beside the route. F-209's reference lines refuse in an MPR
cell rather than reading the acquired frame's geometry, and F-252's later
cursor is to read positions from the same volume geometry, never from a
page-side copy.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Posted file bytes | `insert_posted` (`held.rs:1582-1610`, called from the `/file` route at `serve.rs:2587`) into the held LRU | File id returned to the page | Bytes visible in the LRU after inspection | Repeat post of the same file gets a fresh id and a second hold of the same bytes until eviction or `/forget`. Nothing de-duplicates by content (`held.rs:1582-1610`). If `/mpr` receives two ids of one file, `Volume::assemble` refuses `DuplicatePosition` (`lib.rs:951-952`) |
| Series identity of a cached volume | Route-assigned `SeriesId` keyed by the request's sorted id set (a repeated id refuses before any decode) and page token | The id set and owning page token stored beside the cached volume | Key assigned when every named id is owned, present and decoded | Both `/forget` forms invalidate (`serve.rs:2831-2865`), a gone id refuses 410 before decode (`serve.rs:2867-2877` precedent) |
| Assembled volume | `VolumeCache` (`lib.rs:1113-1146`) under the viewer config's volume budget field, whose default is the named constant beside the route (as `cache_bytes` defaults to `held.rs:31`'s constant, `held.rs:56-58,74`) | `VolumeKey { series }` (`lib.rs:1104-1107`) | Byte-size check passed, then `Volume::construct` returned complete (`lib.rs:605`) inside one `acquire_round` permit, single-flight per key | Over budget refuses `VolumeOverBudget` before `construct` allocates. Every id is re-checked after `construct` and before `insert`, so a `/forget` during construction leaves no entry. Cache eviction reassembles on demand through the page's one repost round (`page.html:4709-4712`), wrong-length place refuses `SliceSizeMismatch` (`lib.rs:638-653`) |
| One plane reply | `/mpr` route, own post-pass, staged grey plus plane facts | Request generation held by the page | Page paints the reply, `paintGrey` (`page.html:7302`) | Stale generation discards before paint, retry re-requests |
| Viewport cell mode | Page state, per cell of the layout picker (`page.html:898-908`) | Cell, series and mode pair | First successful plane paint in that cell | Refusal preserves that cell's stack mode and its last frame |

Inputs that determine a cached volume's validity: the exact set of file ids
in the series, their decoded geometry and the assemble refusals. Any change
to the set, through either `/forget` form (`serve.rs:2831-2865`), invalidates
the entry. Validation happens before reuse, because `VolumeCache::get`
(`lib.rs:1135`) keys on the series id alone, so the route revalidates the id
set, the page token's ownership of every id and each id's presence against
the request before reusing an entry. Construction is single-flight per key,
so the three cells' first requests share one `Volume::construct` inside one
`acquire_round` permit (`held.rs:1531`), and the id set is re-checked after
`construct` returns and before `insert`, so a volume for ids a `/forget`
removed is dropped, not cached. The route keeps no decodes of its own
(`serve.rs:2873`'s `/series-window` statement is the route's rule too), and
a gone id is answered by the page's one repost round and retry
(`page.html:4709-4712`). A refused MPR request never replaces
the last usable plane or the stack view, matching the sprint rule that a
refusal keeps the last good frame (`docs/sprints/CURRENT_SPRINT.md:61`).

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Non-square pixel stack, axial reslice. Fixture N below. `voxel_world([2,1,1])` is exactly `(3.2, 0.8, 10.0)` and the axial image reports `column_mm` 1.6 and `row_mm` 0.8 | New crate test in `crates/ocelli-volume/tests/`, built through `group_volumes` and `Volume::construct` from frames made with `PixelSpacing::new(0.8, 1.6)` in the style of `crates/ocelli-volume/tests/construct.rs:48-66`, so `prepare`'s spacing write (`lib.rs:1034-1037`) is under test, citing PS3.3 C.7.6.2.1-1 | PixelSpacing[0] and PixelSpacing[1] swapped, which reports `(1.6, 1.6, 10.0)`, `column_mm` 0.8 and stretches the plane along the column direction, invisible on a square-pixel fixture | implementation, ocelli-volume |
| AC2 | Patient-space oblique sampling over the AC1 volume. Fixture O below. Output pixel (2,1) carries voxel (2,0,1) value 102, and the fractional row's origin `(0.8, 0, 10)` expects 100.5 at pixel (0,0) | Same crate test, hand-computed table in the file header | Treats output pixel `(c, r)` as voxel `(c, r, 0)` and reads voxel (2,1,0) = 12 at pixel (2,1). The 100.5 second plane rejects a sampler that snaps to the nearest ortho plane, which pixel (2,1) alone cannot, since it coincides with coronal row `j = 0`. The shifted copy named in `CURRENT_SPRINT.md:61` | implementation, ocelli-volume |
| AC3 | Slice spacing from consecutive projected IPPs. Fixture S below. `spacing[2]` is 10.0 with a SpacingBetweenSlices tag of 5.0 in the bytes | New route test in `examples/folder-viewer/tests/mpr.rs`: the fixture files are written as DICOM bytes with PixelSpacing text `0.8\1.6`, IPP gaps of 10.0 and a SpacingBetweenSlices element of 5.0, posted through `/file`, and the `/mpr` replies assert axial `column_mm` 1.6 and `row_mm` 0.8 and coronal `row_mm` 10.0. The AC1 crate row stays as a regression row pinning the crate's spacing order, and the crate spacing row is a regression row pinning `spacing[2]` 10.0 from IPP gaps alone | Reading (0018,0088), which the crate must never do (`docs/lld/volumes.md:5-8`, `lib.rs:6-7`), producing 5.0 and sampling every off-plane row from the wrong slice. The crate test alone cannot catch this, because `ImagePlane` holds only position, orientation, spacing and dimensions (`image_plane.rs:131-141`) and has nowhere to put the 5.0, so the conversion in the viewer is where the wrong value would enter | implementation and route, ocelli-volume and folder-viewer |
| AC4 | Reversed stack. Fixture N's files arrive in order slice 2, 1, 0. The assembled volume has origin `(0.0, 0.0, 0.0)` and axial 0 shows slice 0's values | Same crate test over a candidate built in reversed arrival order. Route twin in `tests/mpr.rs`: slices 0 and 2 carry different window pairs and the `/mpr` reply's initial window is sorted slice 0's file window, which rejects reading the first slice in arrival order | Appending in arrival order, which puts the origin at `(0.0, 0.0, 20.0)` and draws the stack flipped. The sort is `lib.rs:937-941`, the origin the lowest projected slice `lib.rs:1039-1042`, placement through `order` `lib.rs:1043` and `lib.rs:609-623` | implementation, ocelli-volume |
| AC5 | Gantry-tilted stack. Fixture T below. `Volume::assemble` refuses `ShearedVolume` with cosine approximately 0.99955, and `TiltedVolume::assemble` keeps it with lateral `(0.3, 0.0, 0.0)` | Crate test in `crates/ocelli-volume/tests/tilted.rs` style | Ignoring the lateral step and drawing a straightened or sheared plane, or consulting the gantry tilt tag, which is not read anywhere in the crate (`docs/lld/volumes.md:6-8`). The bound is `LATERAL_BOUND_MM` 1e-6 (`lib.rs:878`, refusal `lib.rs:960-966`), and `lateral_length()` returns the kept step (`lib.rs:510-512`) | implementation, ocelli-volume |
| AC6 | Named planes are patient-space planes. On the AC1 axial fixture the sagittal and coronal replies show superior at the top (row 0 is the largest patient z of the two ends), with the display axes of `MPR_CAMERA_VALUES` (`mprCameraValues.js:8-17`), the sagittal edge letters left A, right P, top H, bottom F and the coronal letters left R, right L, top H, bottom F (`preview.rs:3187-3232`'s `direction_letter` and `orientation_letters` order), and the sagittal reply's aspect is `aspectX` 1 and `aspectY` 12.5 through `greyAspect` (`page.html:5521-5525`). On a coronally acquired fixture (IOP `1\0\0\0\0\-1`, Fixture P below) the "acquired" mode shows that acquisition's plane, reading voxel (2,0,1) = 102 at pixel (2,0) of slice k = 1, and the patient-space sagittal plane reads pixel (2,1) = voxel (2,1,2) = 212 per the Fixture P table | New route test in `examples/folder-viewer/tests/mpr.rs` over posted DICOM bytes, plus one browser row in `mpr.mjs` asserting the page's `aspectX` 1 and `aspectY` 12.5 for the sagittal reply (`page.html:5521-5525`) | A volume-axis plane served under a patient name, which reads 122 where the patient plane reads 212, or a sagittal or coronal plane drawn feet up because row 0 was inferior | implementation and route |
| AC7 | Viewer workflow: open a local folder of the fixture slices, choose the MPR preset (`data-columns` 3, `data-rows` 1, `page.html:898-908`, asserted in `mpr.mjs`), see the three orthogonal planes of the outlined cell's series from one cached volume, change one cell's orientation mode per cell, and read the value and patient position under the pointer from the plane provider, matching the pointer fixture row in Tests for one named pixel of each plane | New permanent browser case `examples/folder-viewer/tests/browser/mpr.mjs`, fixture files built with `shortEl` and `longEl` (`tools/bench/src/viewer_work.mjs:185,198`) as `tests/browser/window.mjs:78,229-232` builds its fixtures, opened through the folder input (`page.html:1064`) | A text panel, a library-only demo, a preset that sets `data-columns` 1 and `data-rows` 3 (one column of three rows, `page.html:905`), a preset that sets three volumes instead of three cells over one, or a readout disconnected from the provider counted as MPR. The planes must come from the `/mpr` route and paint through `paintGrey` | integrated browser |
| AC8 | Refusals in the viewer: a single-image folder refuses by name, a sheared folder refuses `ShearedVolume` by name, a modality-disagreeing series refuses by name, a series carrying a Modality LUT Sequence refuses by name, an over-budget volume refuses `VolumeOverBudget` by name keeping the last plane, with the route test setting a small budget in the viewer config and one test pinning the budget constant's default, a multiframe source refuses by name, a gone id refuses 410 naming every gone id, a request body naming one id twice refuses by name before any decode, two posts of one file refuse `DuplicatePosition`, an out-of-range index refuses, and each keeps the last usable view | Same browser case negative section plus the route test in `tests/mpr.rs`, refusal text asserted, the budget pin test in the viewer's config tests | A partial commit, a silent substitution with another plane, a sheared stack drawn straightened, a repeated id accepted into the id set, or an over-budget volume allocated before the refusal (`Admission::refused` returns the entry only after `Lru::insert` is offered it, `crates/ocelli-cache/src/lru.rs:177-184`) | integrated browser and route test |
| AC9 | Lifecycle: change plane while a request is pending, switch series mid-flight, change another cell's series while this cell's plane is pending, `/forget` through either form while a plane is pending, a `/forget` landing during construction leaving no entry afterwards, three cells' first requests racing on one uncached series producing one construction counted through the route's construction counter, a held file evicted then a plane step producing one 410, one repost round, one rebuild and a drawn plane, a series too large for the held budget refused by name, a cell switched back to stack mode mid-request discarding the late reply, retry after refusal. Late replies never paint | Same browser case, lifecycle section with injected reply delay, and route test rows for the concurrent-first-request counter, the `/forget`-during-construction case and the held-budget refusal | A settled reply bypassing generation validation, a duplicate request double-painting, three constructions for three first requests, an entry cached for forgotten ids, a 410 loop instead of a named refusal, or a cross-cell invalidation missed | integrated browser |
| AC10 | Oblique control: the Rust constructor turns two angles in degrees into an `ObliquePlane` (a first rotation of the base plane's `viewUp` about its horizontal axis, then a second rotation of the display row about the rotated `viewUp`, both right-handed, base plane the cell's current named plane, axial by default, centred at the volume centre, output spacing the smallest of the three spacings). The hand table is the AC10 fixture row in Tests: 30 and 30 degrees over the AC1 volume with named pixels and trilinear values, plus the base k = 0 row that pins the centre | Route test asserting the fixture table's pixels, plus the browser oblique section | Degrees passed as radians, rotation sign reversed, the vertical axis read downward, the centre following the base plane, row and column cosines swapped, or a page-side bilinear reproject of an axial image | implementation and route test |
| AC11 | Per-frame tools refuse by name in an MPR cell: `/value` and the patient-position readout are served by the plane provider, while `/measure`, `/region`, `/histogram`, marks, the display shutter toggle, the overlay toggle and F-209 link each refuse, each keeping the cell's plane and the stack cells untouched | Route test per refusal in `tests/mpr.rs`, one route or browser row each for the display shutter toggle and the overlay toggle, and browser rows in `mpr.mjs` | A tool that reads the acquired slice at the plane's pixel position, a shutter or overlay mask applied from the acquired frame, or a link that compares an MPR cell as if it showed an acquired frame (`link.rs:51,113`'s inputs are per-frame planes) | implementation, folder-viewer |
| AC12 | Existing workflows still work: window presets, links, marks, conformance, colour, video and the S46 to S48 suites pass unchanged | Existing permanent suites, `tests/browser/window.mjs`, `marks-tools.mjs`, `link.mjs`, `conformance.mjs` and the Rust `tests/*.rs` | A new control or route breaking another source kind or viewport mode | integration |
| AC13 | More matrix and docs name the actual state: local MPR available with its limits, remote MPR unavailable by name, tilted stacks refused, and each per-frame tool named as not yet available on MPR planes | `more.html:166`, `more.html:232`, `more.html:354-356`, `use.html:957` updated, plus a browser observation in `mpr.mjs` that choosing MPR on a DICOMweb source names the refusal and keeps the stack frame | Library-only status passed off as viewer availability, remote availability claimed without a provider, or a documentation-only check with no viewer observation | integration |
| AC14 | Named planes have no floating-point edge: every named plane of the AC1 fixture and of Fixture P has zero `Absent` samples, and the AC1 coronal plane at j = 1 pixel (3,0) holds voxel (3,1,2) = 213 | Route test in `examples/folder-viewer/tests/mpr.rs` over the named planes of both fixtures, asserting the reply's `Absent` count is zero and the far-corner value | Producing the named planes through `reslice_oblique`, where the AC1 coronal plane's column 3 recomputes `3 * 1.6 / 1.6` to `3.0000000000000004`, corner i = 4 leaves `dims[0]` = 4 (`ortho.rs:287-289`) and every pixel of the last column paints as background | implementation and route, folder-viewer |

## Approach

The smallest implementation in terms of the transcribed source:

1. Write the AC1 to AC5 fixture tests first against the existing
   `ocelli-volume` API. If any hand-computed row fails, the defect is in the
   plan or the crate, and the plan stops for review before any viewer code.
   No tolerance changes and no new numeric rule is introduced.
2. Design and implement the viewer's DICOM-to-frame conversion `frame_plane`,
   the named-plane resolver `named_plane` and the oblique constructor
   `oblique_plane` in the new module `examples/folder-viewer/src/mpr.rs`,
   adding `ocelli-volume` to `examples/folder-viewer/Cargo.toml`, each with
   its fixture.
3. Add the `/mpr` route to `serve.rs` with its own post-pass, the series
   identity and revalidation, the modality-agreement, Modality LUT Sequence
   and byte-size checks, the single-flight construction inside one
   `acquire_round` permit with the id re-check before insert, the plane
   provider and the named per-frame tool refusals. The route holds
   no decode logic of its own beyond the conversion.
4. Add the per-cell page controls, the MPR preset and the paint path in
   `page.html`.
5. Add the browser case `mpr.mjs` with its negative, lifecycle, per-cell and
   remote-refusal sections.
6. Define the two bench subjects in `tools/bench/subjects.json` with their
   runners, before any timing claim: `viewer.mpr_first_plane` and
   `viewer.mpr_plane_step`. Each definition names the workload (the corpus
   series the other viewer subjects use), the start event (the `/mpr`
   request issue), the end event (the plane reply's `paintGrey` commit,
   `page.html:7302`), the clock (`performance.now()` in the page, named in
   each definition, the pattern `subjects.json:26` uses for the page-timed
   wasm subject), the release build requirement and no
   threshold, measured in the end-of-sprint batch, per
   `.claude/commands/design.md:293-295`'s timing requirements. Each row
   carries the registry's `$fields` (`tools/bench/subjects.json`, the
   `$fields` block): `unit` in milliseconds, `dimensions` `["host",
   "profile", "series"]`, `tiers` `["C"]` as the other viewer subjects do,
   because the route is CPU on every tier and the answer is identical,
   `subject_story` `F-203` and `feeds` `["F-203"]`, with the sample validity
   the timing requirement asks for stated in each definition.
7. Update `more.html`, `use.html`, `docs/lld/cache.md` and
   `docs/lld/benchmarks.md`.

Rejected alternatives:

- Building the volume in the browser through new wasm exports. This touches
  the wasm boundary, grows the module against the size budget, and duplicates
  the route the server already owns for local data. It stays rejected unless
  Open question 1 changes the remote-route cut.
- Drawing MPR through the F-202 render worker's CPU raster with a page-side
  plane computation. This would re-implement plane arithmetic in JavaScript,
  which the pixel arithmetic rule forbids.
- Reusing `finish_preview` for the plane reply. Rejected because it stamps
  the acquired frame's width, height, facts, calibration, overlay and
  shutter onto a plane whose geometry differs, the sprint's defect class
  (`preview.rs:1790-1794` reads them from `HeldFrame`).
- A separate demo page. Refused by the operator's one-viewer ruling.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:430`: F-202, F-245,
F-197, F-052, F-053, F-X004. Status at planning: F-202 and F-245 are
in-progress in S49 (`BACKLOG.md:429,433`), F-052 done (`BACKLOG.md:205`),
F-053 done (`BACKLOG.md:206`), F-X004 done (`BACKLOG.md:216`), F-197 done
(`BACKLOG.md:339`). Same-sprint dependencies must be done before the
consumer starts, as `/start-feature` requires.

Source-level dependencies: the route reuses the preview decode machinery in
`examples/folder-viewer/src/preview.rs`, the volume assembly in
`crates/ocelli-volume`, and the LUT chain in `crates/ocelli-pixel` through
`preview.rs:1749`. `ocelli-volume` is added to
`examples/folder-viewer/Cargo.toml` for the conversion and grouping.

Files that cannot have concurrent writers: `serve.rs` (route table, route
body, plane provider, tool refusals), the new
`examples/folder-viewer/src/mpr.rs` (`frame_plane`, `named_plane`,
`oblique_plane`, the plane post-pass and the pointer provider),
`examples/folder-viewer/src/preview.rs` (`direction_letter` and `opposite`
are private to it today, `preview.rs:3218,3234`, and the post-pass reuses
them), `examples/folder-viewer/src/held.rs` (the shared `VolumeCache`, the
constructing marker and the volume budget field live in the viewer state
`held.rs` owns, as the held LRU does), `examples/folder-viewer/src/lib.rs`
(the new module is declared there, as `series_window` is at `lib.rs:25`),
`page.html` (per-cell controls, preset,
paint), `more.html`, `use.html`, `examples/folder-viewer/Cargo.toml`,
`tools/bench/subjects.json` (two new subject rows with runners),
`docs/lld/cache.md` (the viewer's `VolumeCache` budget joins the budgets that
section records, `docs/lld/cache.md:182-187`), `docs/lld/benchmarks.md`
(the two new viewer subjects join the folder viewer list,
`docs/lld/benchmarks.md:691-698`), the new crate test file, the new route
test file and the new browser case. F-202 and F-245 both touch
`page.html` and `serve.rs` in this sprint, so the implementation order and
the shared-page rule of the sprint plan apply. No ledger, shader or GPU
resource is written by this story. No browser or GPU exclusive slot is
needed, because the showcase path is CPU on every tier.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check` and
`bin/ocelli.sh test` for `ocelli-volume`, `ocelli-render` and
`ocelli-folder-viewer`, whose new `tests/mpr.rs` covers the route, and
`node examples/folder-viewer/tests/browser/mpr.mjs` for the viewer.

Final required profile: the sprint gate set on the final staged integration
tree, per `.claude/WORKFLOW.md`. Record exact source, selected tests, direct
exit codes and observations.

Evidence reuse: the AC1 to AC5 fixture tables are the permanent hand-computed
record, following the header style of `tests/browser/window.mjs:1-20`, which
states its fixtures and grey values in the file. The library tier refusals
reuse `docs/lld/feature-availability.md:36`'s F-X004 contract, recorded as a
library note under Boundary and tier, not as a showcase tier row.

Performance: F-203 claims one new performance axis, the `/mpr` plane path,
measured by two new subjects per ruling 5. `viewer.mpr_first_plane` times
one series' first `/mpr` request to its plane's `paintGrey` commit, and
`viewer.mpr_plane_step` times one still-index step of an MPR cell to the
same commit. Both runners are defined in Approach step 6, registered in
`tools/bench/subjects.json` with the definition fixed before the runner
exists, per the registry's own rule that the row exists when the measurement
is defined (`subjects.json` `$about`, third paragraph). Both are measured in
the end-of-sprint batch with no threshold, because a new axis needs its
instrument before any claim. The stack route's hot path is unchanged, so the
existing subjects `viewer.open`, `viewer.first_image`, `viewer.scroll_rate`,
`viewer.window_step` and `viewer.resident_memory`
(`tools/bench/subjects.json:164,176,188,200,212`) are re-run only if the
shared decode path changes. A measurement needing an idle host is recorded
as open evidence and is never passed on a busy machine, matching
`docs/sprints/CURRENT_SPRINT.md:65`.

What invalidates evidence: any later change to the route's reply fields, the
fixture values, the page control vocabulary or the volume assembly inputs.

## Boundary and tier

- wasm-bindgen: not touched. The local route needs no new export, and the
  remote route is out of scope.
- Pixels across the boundary: no. The server returns final grey bytes, the
  page paints them.
- Render-loop allocation: none. Plane requests are one per animation frame
  batch, and the reply is one allocation server-side outside any render
  loop. `Volume::reslice` starts from `Vec::new()` (`ortho.rs:135`) and
  `fill_oblique` pre-sizes with `Vec::with_capacity` (`ortho.rs:182`). The
  route is not a render-loop call.
- unsafe: none. No file in this story is one of the two permitted.
- Showcase tier rows, for the route this story ships:
  - Tier A (WebGPU): local MPR available, the same answer as the other
    tiers, because the plane is produced server-side in Rust with no GPU
    and no wasm surface involved. Remote MPR refused by name, observed by
    AC13.
  - Tier B (WebGL2): local MPR available, the same answer, for the same
    reason. Remote MPR refused by name.
  - Tier C (CPU): local MPR available, the same answer, for the same
    reason. Remote MPR refused by name.
  - The remote unavailability does not come from the tier. It is a provider
    cut, held as Open question 1.
- Library note, not a showcase row: `present_plane` refuses tier C before
  reading the image (`crates/ocelli-render/src/ortho.rs:54-56`) and treats
  every tier above Cpu alike, and `present_cpu_plane`
  (`ortho.rs:108-136`, F-X004, `docs/lld/feature-availability.md:36`)
  refuses a linear raster before reading the image
  (`ortho.rs:116-118`). The showcase route calls neither on any tier, and
  the F-202 render worker binds no GPU device and never requests an adapter
  (`render-worker.js:7-11`), which is F-202's landed posture. No CPU ray and
  no slab on tier C (`docs/lld/viewport.md:306`).

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 non-square pixels. Four columns, three rows, three slices, IOP `1\0\0\0\1\0`, IPP of slice k `(0, 0, 10k)`, PixelSpacing `0.8\1.6` (adjacent row spacing 0.8, adjacent column spacing 1.6, PS3.3 Table C.7-10). Stored value of voxel (i,j,k) is `100k + 10j + i`. Frames built with `PixelSpacing::new(0.8, 1.6)`, through `group_volumes` and `Volume::construct`, as `crates/ocelli-volume/tests/construct.rs:48-66` builds frames. Expected volume `dims [4,3,3]`, `spacing [1.6, 0.8, 10.0]` (`lib.rs:1034-1037` orders it column, row, median gap). `voxel_world([2,1,1])` = `(1.6*2, 0.8*1, 10*1)` = `(3.2, 0.8, 10.0)`. `reslice(Axial { slice: 1.0 })` returns width 4, height 3, `column_mm` 1.6, `row_mm` 0.8 (`crates/ocelli-volume/src/ortho.rs:121-134`) and its pixel (column 2, row 1) holds 112. Cites PS3.3 C.7.6.2.1-1 | `crates/ocelli-volume/tests/`, new file |
| fixture | AC2 patient-space oblique sampling over the AC1 volume. `ObliquePlane { origin (0,0,0), row (1,0,0), column (0,0,1), columns 4, rows 3, column_mm 1.6, row_mm 10.0 }`. Output pixel (c,r) sits at `origin + c*1.6*row + r*10.0*column` = `(1.6c, 0, 10r)` (`crates/ocelli-volume/src/ortho.rs:15-20`). `reslice_oblique` inverts that point against the volume's own axes in `fill_oblique` (`ortho.rs:178-192`), giving index `(c, 0, r)`, so pixel (2,1) holds voxel (2,0,1) = 102. The transposed read, voxel (2,1,0), holds 12. Second plane: `origin (0.8, 0, 10)` puts pixel (0,0) at index `(0.5, 0, 1)`, whose trilinear value is `(100 + 101) / 2` = 100.5. Cites PS3.3 C.7.6.2.1-1 and the oblique equation in `ortho.rs:15-20` | same file |
| fixture | AC3 spacing from projected IPPs. The AC1 metadata carries SpacingBetweenSlices (0018,0088) = 5.0 while consecutive IPP projections are 10.0 apart. Expected `spacing[2]` = 10.0, the median gap (`lib.rs:988-996`, `lib.rs:1034-1037`), and `reslice(Coronal { row: 1.0 })` reports `row_mm` 10.0 (`ortho.rs:130-133`). Cites PS3.3 C.7.6.2 Table C.7-10 and `docs/lld/volumes.md:5-8`. The 5.0 is exercised where it can enter, through the route test over real DICOM bytes (AC3), and the crate row is a regression row | same file, route twin in `examples/folder-viewer/tests/mpr.rs` |
| fixture | AC4 reversed arrival. The AC1 slices arrive in order k=2,1,0. Expected origin `(0.0, 0.0, 0.0)` (`lib.rs:1039-1042`), axial 0 pixel (column, row) holding `10*row + column` | same file |
| fixture | AC5 tilt. IPPs `(0,0,0)`, `(0.3,0,10)`, `(0.6,0,20)`, same IOP and PixelSpacing as AC1. `Volume::assemble` refuses `ShearedVolume` with cosine `10 / sqrt(10^2 + 0.3^2)` = approximately 0.99955 (`lib.rs:960-966`). `TiltedVolume::assemble` returns Ok with `lateral` `(0.3, 0.0, 0.0)` and `lateral_length()` 0.3 (`lib.rs:510-512, 526-528`). Cites `docs/lld/volumes.md:73-90` | `crates/ocelli-volume/tests/tilted.rs` or the new file |
| fixture | AC6 named planes. Fixture P: coronal acquisition, IOP `1\0\0\0\0\-1`, three slices with IPP `(0, 10k, 0)`, same PixelSpacing. The slice normal is row cross column, `(1,0,0) x (0,0,-1)` = `(0,1,0)`, so the IPP step lies along the normal and the positions are distinct. With IPP `(0, 0, 10k)` every slice would project to 0 on that normal and `Volume::assemble` would refuse `DuplicatePosition` (`lib.rs:951-952`). Voxel `(i,j,k)` sits at `(1.6i, 10k, -0.8j)` and holds `100k + 10j + i`, `spacing [1.6, 0.8, 10.0]`. Patient sagittal at i = 2: still axis 0, display row along the normal (`viewRight` `(0,1,0)`), display column along the column cosine (`-viewUp` `(0,0,-1)`), width 3, height 3, `column_mm` 10, `row_mm` 0.8, pixel (2,1) = voxel (2,1,2) = 212 at `(3.2, 20, -0.8)`. A volume-axis `OrthoPlane::Sagittal { column: 2 }` instead reads voxel (2,2,1) = 122, which rejects a volume-axis plane served under a patient name. Patient axial at j = 1: still axis 1, display row `(1,0,0)` on axis 0, display column `(0,1,0)` on axis 2, width 4, height 3, `column_mm` 1.6, `row_mm` 10, pixel (2,0) = voxel (2,1,0) = 12. "Acquired" at k = 1 reads voxel (2,0,1) = 102 at the same pixel. Cites PS3.3 C.7.6.2.1-1 | route test in `examples/folder-viewer/tests/mpr.rs` over posted DICOM bytes. The AC1 fixture's sagittal and coronal replies put superior (larger patient z) at the top |
| fixture | AC10 oblique at 30 and 30 degrees. `oblique_plane` on the AC1 volume with base axial at k = 1: the first rotation turns axial `viewUp` `(0,-1,0)` about `viewRight` `(1,0,0)` by 30 degrees to `(0, -0.866025, -0.5)`, so the display column direction, the negated rotated `viewUp`, is `(0, 0.866025, 0.5)`, and the second rotation turns the display row `(1,0,0)` about that rotated `viewUp` by 30 degrees to `(0.866025, -0.25, 0.433013)`. Output spacing 0.8, half extents 6.6086 mm along the row and 5.6928 mm along the column, so 19 columns and 17 rows. Centre pixel (9,8) at the volume centre `(2.4, 0.8, 10.0)` value 111.5, pixel (10,8) at `(3.092820, 0.6, 10.346410)`, index `(1.933013, 0.75, 1.034641)`, value 112.8971, pixel (9,9) at `(2.4, 1.492820, 10.4)` value 124.1603. The stored value is linear in the index, `100k + 10j + i`, so the trilinear sample equals that expression exactly inside the volume. Second row, base axial at k = 0: the identical plane and centre, pinning the centre at the volume centre against one that follows the base plane's centre `(2.4, 0.8, 0.0)`. Cites `ortho.rs:15-20` and `mprCameraValues.js:3-7`. Wrong implementations rejected: the vertical axis read downward gives 110.9689 at pixel (10,8), degrees passed as radians give column `(0, 0.154251, -0.988032)`, a reversed first rotation gives column `(0, 0.866025, -0.5)`, and the base k = 0 row rejects a centre that follows the base plane. The implementer verifies the table against a run, as exact geometry, not a tolerance | route test in `examples/folder-viewer/tests/mpr.rs` |
| regression | Existing `ocelli-render` library regression, not F-203's code: tier refusals keep prior output: `present_plane` on tier C, `PlaneIncomplete` on an absent sample, `present_cpu_plane` on a linear raster | `crates/ocelli-render` tests, existing suite |
| fixture | AC7 and AC11 pointer readout. The plane provider computes the patient point of plane pixel `(c, r)` as `origin + c * column_mm * row + r * row_mm * column` (`ortho.rs:15-20`) and reads the volume there. On the AC1 volume the three planes meet at voxel (2,1,1), the cross-check: the axial plane at k = 1 has pixel (2,1) at `(3.2, 0.8, 10.0)` value 112, the sagittal plane at i = 2 has origin `voxel_world([2,0,2])` = `(3.2, 0, 20)`, display row `(0,1,0)`, display column `(0,0,-1)`, `column_mm` 0.8, `row_mm` 10.0, so pixel (1,1) is `(3.2, 0.8, 10.0)` value 112 and pixel (1,0) is `(3.2, 0.8, 20.0)` value 212, and the coronal plane at j = 1 has origin `voxel_world([0,1,2])` = `(0, 0.8, 20)`, display row `(1,0,0)`, display column `(0,0,-1)`, `column_mm` 1.6, `row_mm` 10.0, so pixel (2,1) is `(3.2, 0.8, 10.0)` value 112. Wrong implementations rejected: the PixelSpacing swap reads `(1.6, 1.6, 10.0)` on the axial plane, a feet-up sagittal reads `(3.2, 0.8, 0.0)` and value 12 at pixel (1,0), and a provider that reads the acquired slice instead of the volume reads the axial value at the plane's pixel | route test in `examples/folder-viewer/tests/mpr.rs` and browser rows in `mpr.mjs` |
| route | `/mpr` reply shape, the plane post-pass's own spacing facts (sagittal 0.8 and 10.0, coronal 1.6 and 10.0), edge letters from the plane's cosines with the expected values left A, right P, top H, bottom F on the sagittal reply and left R, right L, top H, bottom F on the coronal reply, the sagittal reply's `aspectX` 1 and `aspectY` 12.5, per-sample windowing through `LutChain::apply` on the f32 value with the windowing fixture: slope 1, intercept 0, numeric window centre 101, width 5, LINEAR, PS3.3 C.11.2.1.2.1's `c' = c - 0.5` = 100.5 and `w' = w - 1` = 4, `y = ((x - 100.5)/4 + 0.5) * 255`, so at the AC2 fractional sample 100.5, `y` = 127.5 and the byte through `display_index` is 128, a floor to 100 gives 95.625, byte 96, and a round to 101 gives 159.375, byte 159, the plane's initial window taken from sorted slice 0's file window when present and from the automatic window when not, with slices 0 and 2 carrying different window pairs per AC4's route twin, the modality-disagreement refusal with one fixture whose two slices carry different slopes, the Modality LUT Sequence refusal by name, refusal names including `VolumeOverBudget`, the repeated-id refusal and `DuplicatePosition`, the multiframe refusal and the 410 for gone ids, one construction counted for three concurrent first requests through the route's construction counter, no entry after a `/forget` during construction, the held-budget refusal by name, generation discard, per-frame tool refusals in an MPR cell including the display shutter toggle and the overlay toggle, the plane provider's value and patient position per the pointer fixture row, cache reuse and invalidation after both `/forget` forms | `examples/folder-viewer/tests/mpr.rs`, new |
| browser | AC7 to AC9 and AC13, the canonical viewer workflow over the same fixture values, including the per-cell preset and the remote refusal observation | `examples/folder-viewer/tests/browser/mpr.mjs`, new |
| regression | AC12 suites | existing permanent suites |

## Parity surface covered

The Appendix B "Viewport types" row, `docs/hld/B-parity-surface.md:24`, the
ORTHOGRAPHIC entry. The reference pin is cornerstone3D 5.8.2, whose
`ViewportType.ORTHOGRAPHIC = "orthographic"` is
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/enums/ViewportType.d.ts:3`,
and whose current-slice extraction for volume viewports is
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getCurrentVolumeViewportSlice.d.ts:2`.
This story establishes that an orthographic plane of a constructed volume
renders in the showcase viewer with correct patient-space sampling, with the
named planes' display axes taken from `MPR_CAMERA_VALUES`
(`mprCameraValues.js:3-17`). A named plane's still axis is the volume axis
nearest the patient axis, so on a volume acquired off axis the named planes
are the nearest volume planes, departing from cornerstone's exact
patient-plane camera vectors by the acquisition's angular departure from
the axes (20 degrees on a volume acquired 20 degrees off axis). No
cornerstone pixel comparison is made in this
story: the acceptance inventory pins internal consistency against
hand-computed fixtures, which is not external parity against the reference.
It does not establish the PERSPECTIVE or VOLUME_3D entries, which are F-255.

## Deviations

none. D-07's tier C answer for MPR already exists as F-X004 and is declared
in the tier rows above. The remote-route cut is a scope decision recorded
under Open questions, not a deviation row.

## LLD impact

`docs/lld/viewport.md` gains the showcase consumer paragraph under its
orthographic planes section. `docs/lld/feature-availability.md` gains the
F-203 feature declaration row with its three tier states. `docs/lld/cache.md`
gains the viewer's `VolumeCache` budget beside the other budgets its
external-consumer section records (`docs/lld/cache.md:182-187`).
`docs/lld/benchmarks.md` gains the two new viewer subjects beside the folder
viewer list (`docs/lld/benchmarks.md:691-698`). `docs/lld/volumes.md` is
unchanged, because the volume contract does not move.

## User-facing documentation impact

`examples/folder-viewer/src/more.html`: the F-203 row at line 166, the nav
mark at line 232 and the MPR section at lines 354-356 move from not-yet to
the actual state, naming local availability, the refusal rules, remote
unavailability, and each per-frame tool as not yet available on MPR planes
(ruling for D5). `examples/folder-viewer/src/use.html`: the tier C paragraph
at line 957 gains the MPR sentence the feature now justifies. `README.md`
only if its feature list names MPR, which is checked at implementation.

## Open questions

1. Remote route cut. F-203 delivers MPR on the local route and names remote
   MPR unavailable, because `ocelli-wasm` exposes no volume or reslice
   surface today (the crate sources are `canvas.rs`, `cpu_resize.rs`,
   `lib.rs`, `panic.rs`, `remote.rs`, `remote_waveform.rs`, `session.rs`,
   `tier_label.rs`, `video.rs` and a `video/` directory under
   `crates/ocelli-wasm/src/`, and grep finds no reslice or volume export)
   and adding one is a boundary change F-202's landed adapter-free worker
   design does not anticipate. Affects AC13 and the More row. Options:
   - Confirm the cut. Remote MPR stays unavailable by name.
   - Schedule the wasm volume surface inside F-203: new wasm exports for
     volume assembly and reslice, drawn through the F-202 worker's CPU
     raster. Trade-off: a boundary change against the wasm size budget and
     a second, weaker copy of the route the server already owns.
   - Native-assisted remote MPR, two variants:
     - The page posts the remote instance bodies it already fetches: the
       page already sends fetched remote instance bodies to
       `/dicweb/instance` (`serve.rs:781-792`, which dispatches the instance
       route to `dicomweb::instance_reply`), so remote MPR could be served
       through the same `/mpr` route over bytes the native process already
       holds, with no native network role. Trade-off: it moves remote decode
       and assembly into the native process, departing from F-202's posture
       that remote frames are decoded and drawn in the browser workers.
     - The native process fetches the remote series' bytes itself over the
       network and serves remote MPR through the same `/mpr` route as local
       data. Trade-off: the F-202 posture departure above, plus a
       byte-fetch role over the network for the native process that no
       route has today.
   Decision owner: operator, at design review, consolidated with the other
   volume stories' drafts. Consequence of deferral: F-203 stays draft on
   this point alone.
2. Settled by ruling 2 and the pass 2 preset ruling: MPR is an orientation
   mode of each viewport cell, with the preset layout of one row by three
   columns, `data-columns` 3 and `data-rows` 1, asserted. Carried into the
   body.
3. Settled by ruling 3: oblique angles about the volume's own axes, one Rust
   constructor, two angles in degrees. Carried into Scope and AC10.
4. Settled by ruling 4 and the pass 2 budget ruling: the `VolumeCache`
   budget is a field of the viewer config whose default is a named constant
   beside the route, over-budget refuses `VolumeOverBudget` by name and
   keeps the last drawn plane, with one test pinning the constant's default.
   Carried into Scope, the state table, Ownership and AC8.
5. Settled by ruling 5: two bench subjects with runners are registered in
   `tools/bench/subjects.json` and measured in the end-of-sprint batch.
   Carried into Approach and Verification.

## Lead rulings on the open questions, 2026-11-23

Questions 2 to 5 are settled locally as routine design choices. Question 1
is a scope cut that other volume stories in this sprint share, so it is
held for one consolidated operator question once their drafts are in, and
the plan stays draft on that point alone.

2. **Mode and layout.** MPR is an orientation mode of each viewport cell:
   acquired, axial, sagittal, coronal or oblique, chosen per cell over the
   same volume. The page's existing layout picker already offers 1 by 1 up
   to 3 by 3 cells (`page.html:898` to `:908`, the help text at `:1265`).
   An MPR preset sets a 1 by 3 layout with the three orthogonal planes of
   the outlined cell's series. F-252 builds its cursor on these cells.
3. **Oblique control.** Angles about the volume's own axes, as proposed.
   Free rotation by dragging a crosshair is F-252's and F-283's, not this
   story's.
4. **Volume cache budget.** The route's `VolumeCache` budget is a named
   constant beside the route, with its value and the reason recorded in the
   source and pinned by a test. A volume over the budget refuses by name and
   keeps the last drawn plane. The value is chosen by the implementer from
   the largest corpus series it must hold, and is reviewed with the code.
5. **Bench subject.** Register one new subject for the first MPR plane of a
   series and one for a plane step, each with a runner, measured in the
   end-of-sprint batch by the operator's ruling of 2026-11-23 with no
   threshold, because a new axis needs its instrument before any claim.

## Lead rulings for design pass 1, 2026-11-23

`.claude/reviews/F-203-design-pass-1.md` found design gaps the fix round
closes. These rulings settle the choices it needs. Each is to be carried
into the body and the acceptance inventory, not left here alone.

- **Named planes (D2).** Axial, sagittal and coronal are patient-space
  planes, with view up and view right taken from cornerstone3D 5.8.2's
  `mprCameraValues.js`, cited by line. A plane is resolved against the
  volume's direction cosines in Rust, so a coronal acquisition shows its
  axial plane correctly. Superior is at the top of sagittal and coronal.
  No reference pixel comparison is claimed.
- **Readout and other consumers (D5).** In an MPR cell the value and the
  patient position under the pointer come from a Rust plane provider beside
  the new route, with a hand-computed position fixture. Measure, region,
  histogram, marks, display shutters, overlays and F-209 links refuse by name
  in an MPR cell, each with a test. The More row names each as not yet
  available on MPR planes.
- **Modality and window (D6).** Plane samples are windowed per sample
  through `LutChain` on the f32 value, with no rounding to a stored integer.
  A series whose slices disagree on rescale slope, intercept or type refuses
  by name before construction. The plane's initial window is the series'
  first-slice file window when present, otherwise the automatic window the
  stack route already uses. Each has a fixture.
- **Oblique (D7).** One Rust function builds the plane from two angles in
  degrees: a rotation about the base plane's horizontal axis, then about its
  rotated vertical axis, centred at the current plane centre, with the
  output spacing the smallest of the volume's three spacings. A 30 degree
  hand-computed fixture pins sign and order.
- **Plane presentation (D1).** A plane-specific Rust post-pass supplies the
  plane's width, height, spacing, edge letters from the plane's own cosines
  and no calibration from the acquired frame. Overlays and shutters are
  named not applied.
- **DICOM to frame conversion (D4).** The route's conversion from IPP, IOP,
  PixelSpacing and Frame of Reference to the volume input is designed in the
  plan, adds `ocelli-volume` to the viewer's dependencies in the write set,
  and is tested in a route test over real DICOM bytes with PixelSpacing
  `0.8\1.6`, an IPP gap of 10 and SpacingBetweenSlices 5.0.
- **Enhanced multi-frame (S4).** Refused by name in this story, with a test.
- **Cache key (S1).** Follow the `/series-window` precedent for ids,
  ownership, `/forget` and gone ids.

## Lead rulings for design pass 2, 2026-11-24

`.claude/reviews/F-203-design-pass-2.md` settles on these choices, each
carried into the body and the acceptance inventory. Where the review gives
hand-computed values that match the choice below, the fix round uses them
and re-derives each one in the plan's own fixture text.

- **Named planes (N-D1).** Axial, sagittal and coronal are built with
  `Volume::reslice` and an exact index flip, not through `reslice_oblique`.
  An acceptance row asserts that no named plane has an `Absent` sample.
- **Oblique (D7).** The rotation is centred at the volume centre. The base
  plane is the cell's current named plane, axial by default. The first
  rotation is about the base plane's horizontal axis, the second about its
  view up after the first rotation, right-handed, in degrees.
- **Modality LUT Sequence (N-D4).** Refused by name on a plane. The plane's
  byte rule is `display_index`, named, with a fractional-sample fixture.
- **Construction (N-D3).** Each volume is built once per key inside one
  round permit, the id set is re-checked before insert, the route keeps no
  decodes of its own, and the page reposts once on a 410, as the
  `/series-window` precedent does.
- **Repeated ids (N-S2).** A repeated id refuses by name. `DuplicatePosition`
  stays for two distinct ids holding the same position.
- **Budget (N-S3).** The volume budget is a config field, as `cache_bytes`
  is, with a test pinning its default.
- **Preset (N-S4).** One row by three columns, `data-columns` 3 and
  `data-rows` 1, asserted.
- **Back to the stack (N-S6).** Each cell has a stack mode, and switching
  mid-request discards the stale reply, with a state row and a test.
- **Window source (N-S7).** The first slice is sorted slice 0.

## Operator ruling on the GPU route, 2026-11-24, and the lead architecture

The operator ruled in the S49 second question round that the showcase
presents GPU render-graph features through browser WebGPU via
`ocelli-wasm`'s existing canvas `RenderGraph`, with new exports for the
volume passes, and that remote volumes follow the same path. The operator
accepted that this likely carries part of the volume stories to S50. This
SUPERSEDES the native `/mpr` route. Open question 1 is answered by it.

The lead architecture the rewrite follows:

1. **One new lazily loaded wasm module.** A `volume-worker` feature in
   `crates/ocelli-wasm/Cargo.toml`, in the pattern of `decode-worker` and
   `video-worker` described there, built by a new `bin/ocelli.sh` command
   into its own pack directory, loaded only when a cell enters an MPR mode,
   with its own size record through `scripts/pin_and_size_check.py`'s accept
   path in the shape of `ci/wasm-decode-size.json`. The render module, its
   dependency set and its budget are unchanged.
2. **One volume worker, one wasm instance** (decision D5). A new worker
   script beside `render-worker.js` and `decode-worker.js`. Each MPR cell
   transfers an OffscreenCanvas to it once, bound through the existing
   attach path in `crates/ocelli-wasm/src/canvas.rs`.
3. **Bytes in, never pixels out** (decisions D3 and D4). The page posts each
   instance's encoded bytes into the worker's linear memory through the bulk
   channel: on the local route the file bytes the page already reads before
   it posts `/file`, on the remote route the bodies it already fetched. The
   worker parses, decodes, and constructs the `Volume` with `ocelli-volume`,
   so slice spacing comes from projected IPPs and Pixel Spacing is applied as
   PS3.3 C.7.6.2.1.1 states, in Rust only. Readout, patient position and
   refusals return as events through the ring.
4. **Upload and draw.** The volume is uploaded through the `RenderGraph`'s
   existing upload path, bricked per decision D11 where the volume exceeds
   one texture, and each plane is drawn with `RenderGraph::show_ortho`
   (`crates/ocelli-render/src/graph.rs`, grep it). New exports in
   `ocelli-wasm` only (decision D2).
5. **Tiers.** A: full. B: full within the tier B 3D texture limit the
   adapter reports through `sampled_texture_limit`, otherwise bricked or
   refused by name, never quietly downsampled. C: the plane is drawn with
   F-X004's `present_cpu_plane` into the CPU canvas, so CPU MPR is full.
6. **What stays from the earlier rulings.** The patient-space named planes,
   the oblique construction, the Modality LUT Sequence refusal, the
   `display_index` byte rule, the per-sample `LutChain` windowing, repeated
   id refusal, the 1 by 3 preset, the per-cell stack mode with stale reply
   discard, the sorted slice 0 window source, the enhanced multi-frame
   refusal and the two bench subjects all stand, now inside the worker.
   Everything that named the native process falls: the `/mpr` route, the
   native `VolumeCache` and its config budget, the round permit, `/forget`
   and the 410 repost. The worker's own residency budget replaces them, a
   named constant pinned by a test, with an over-budget series refused by
   name.
7. **Scope.** F-203 delivers the volume worker module and orthographic and
   oblique MPR on both routes. The slab, fusion and segmentation passes are
   their own stories' exports on the same module.
