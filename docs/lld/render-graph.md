# Render graph

**F-IDs that contributed:** F-038, F-039, F-040, F-042, F-043, F-044, F-045, F-048, F-X003, F-057, F-059, F-054, F-056, F-060, F-061, F-062, F-063, F-064, F-065, F-066, F-067, F-194, F-239, F-240, F-282, F-246, F-253, F-255, F-254, F-256, F-251, F-120, F-296, F-297, F-315, F-316, F-322, F-325, F-121, F-122, F-123, F-124, F-151
**Last updated:** 2026-12-24

HLD section 22's graph and scheduler, made into `crates/ocelli-render::graph`.

## The types

| Type | What it is |
|------|-----------|
| `Pass` | Section 22's enum: `Stack`, `VolumeRaycast`, `SegOverlay`. F-054 adds `Slab` |
| `PipelineKey` | Pass kind, blend mode and tier. The whole key, tier included |
| `Dirty` | Five flags from section 22 word for word: camera, VOI, slice, segmentation, data |
| `ViewportId` | A newtype, so an index cannot transpose at a call site |
| `RenderGraph` | Registered viewports, their dirt, and the pipelines compiled at creation |
| `FrameOutcome` | `Submitted`, `Noop`, `DeviceLost` or `Unavailable` |
| `Upload` | Extent of the preserving float stored-sample texture owned by a viewport |
| `UploadError` | Format refusal, a wrong sample length, or a viewport with no stored texture |

## The rules that hold

**Pipelines compile at creation.** The composite stack pipeline, the
composite volume ray, the segmentation overlay, and the four slab
pipelines each have a shader body. The overlay compiles composite and
labelmap edge projection on the same copy shader. Volume MIP, stack MIP,
and labelmap edge on slab, volume and stack stay uncompiled. A lookup for
an uncompiled key reports unavailable rather than aliasing composite, which
is deviation D-07's honesty rule applied to a blend mode.

**Stack sampling is nearest or linear.** The mode is the spare camera lane
`scale.y`. Exact `0` is nearest and stays `textureLoad` of the truncated
mapped coordinate. Exact `1` is linear. The blend origin is the texel
centre, so the shader subtracts half a texel from the mapped image
coordinate and then uses the same weights as `blend_display`. A zero
fraction does not read the next texel. A non-zero fraction whose footprint
leaves the image stays clear. Any other lane value draws nothing. Tiers A,
B and C declare both modes available, and the stack draw refuses a mode
`available` does not offer. `blend_on_tier` can mark tier B linear
unavailable, and that request is refused rather than drawn as nearest.
An orthographic plane refuses linear, including a selection made after the plane is stored, and does not draw that plane as nearest.

**The composite overlay copies presenter bytes.** `show_labelmap` uploads
the RGBA8 from `present_labelmap` in `ocelli-seg`. Index 0 is background
and stays transparent. Fill writes the segment colour. Outline is the
one-pixel 4-connected boundary and uses alpha 255. `show_contour` uploads
the RGBA8 from `present_contour`. The stroke keeps the LUT alpha and does
not fill the interior. A point off the plane is refused. `show_surface`
uploads the RGBA8 from `present_surface`. A pixel centre is covered when
every barycentric weight is at least zero. Vertices are not rounded. A
zero-area triangle is skipped. The same shader copies each image. It does
not run the image VOI and it does not recompute the outline, the stroke
or the coverage. Equal bytes do not allocate a new texture. An axis longer
than the device `max_texture_dimension_2d` is `Extent`. The texture is not
created and the previous binding stays. Tier C is
those presenters. `show_labelmap` returns unavailable before it reads the
grid. `show_contour` returns unavailable before it reads the points.
`show_surface` returns unavailable before it reads the mesh. Labelmap edge
projection on the overlay uploads outline without fill. The caller fill
flag does not change those bytes. Slab, volume and stack report that blend
unavailable and do not draw composite. `show_contour` and `show_surface`
return unavailable for that blend. Tier C `show_labelmap` returns
unavailable before it reads the grid. `intersect_contour` cuts one contour
by a patient Z plane on every tier. A point is on the plane when the Z bits
match. A zero of the other sign adds no point. A finite crossing parameter is kept, including one that rounds to an end. A non-finite denominator is refused. A closed ring does not repeat the vertex that lies on the plane. A closed contour with more than two interpolated crossings is refused. A closed cut that joins across a gap outside the ring is refused. A negative-zero vertex on the chord does not hide that gap. A ring that lies in the cut plane does not join across that vertex. A closed cut is ordered along the chord. One emitted point is `Point`. Two or more emitted points are
open planar when the contour was not entirely on the plane. A contour
already on the plane keeps its kind. The frame still submits once.

**The overlay remembers one representation.** A new composite overlay
starts as labelmap. `set_representation` on a stack, a slab or a volume
returns `NotOverlay` and changes nothing. The same value keeps the
texture and does not mark dirt. A different value drops the texture and
marks segmentation dirt. It does not upload. The next tick stays
unavailable until the matching show uploads. A show for a different
representation returns before the presenter. Device recovery keeps the
choice and still drops the texture.

**Tier B compiles the stack fragment module.** The source is `VOI_WGSL`
followed by the graph fragment shader. The three window functions stay the
F-041 text. `PipelineKey` is still pass, blend and tier. Compute and storage
are a lookup family beside the key, and they have no body on either GPU tier.
`pipeline_family_compiled` is false for those families.
`request_outcome` returns `Unavailable` and does not hand back the fragment
pipeline. `tick` asks for the fragment family.

**One submission per submitted frame.** A tick encodes each dirty viewport
once into one encoder and submits once, and `submissions` counts them. That
counter is the observable half of the rule: a tick that submitted per
viewport would count its viewports. Dirt clears only after a successful
encode, so an unavailable viewport is reported again on the next tick rather
than hidden behind a submitted mixed frame.

**A shared target recomposites when one layer needs a redraw.** Staleness on any viewport, or dirt on a viewport that can encode, marks every viewport on that registered texture dirty for the frame. Encodable members redraw in viewport-index order. Dirt alone on a viewport that cannot encode does not trigger co-target marking. Staleness remains a separate trigger, including the existing unavailable Mip-stack case. The mark runs once after the tick is known to encode and before surface acquisition. A tick that returns before encoding leaves the last composite alone.

A grouped target clears on its first encoded pass and loads on every later pass, including ordinary fresh frames. A stale pass draws nothing. A stale stack therefore leaves the clear colour beneath a fresh slab, a stale slab leaves the base beneath it, and a target holding only slabs never keeps a stale composite. A first-pass slab now clears on a grouped fresh frame, and a later overlay preserves pixels outside its grid. The two slab recovery fixtures count both recomposited viewports. Slab staleness compares its staged pair with its recorded pair. Stack and caller-view staleness uses the content flag set by rescale changes.

Grouping compares texture identity and includes caller views. Surface-bound viewports remain excluded from grouping, first-into-registered-target decisions and co-target marking. An acquired surface always clears on its first pass. The acquired texture belongs to that surface, and its own stale state decides whether it draws. A drag on one shared layer re-encodes its group without uploading stored data or allocating in the render loop. This is the corresponding group recomposite cost recorded against cornerstone3D 5.8.2.

The overlay shader still replaces pixels inside its grid rather than alpha-blending over the base, a known gap against cornerstone3D 5.8.2. F-286 records the alpha-compositing follow-up, unscheduled with a provisional estimate of one week. No production caller currently registers two viewports into one texture, so the current viewer cannot expose this gap.

**VOI has one write route.** `set_voi` writes the thirty-two uniform bytes
and sets the VOI flag together, and `mark_dirty` refuses a VOI mark. A window
change therefore cannot schedule a frame without updating the bytes it
renders from. It does not increment `uploads` and it does not write the
stored texture. Validation runs state first and the chain last, in the order
`UnknownViewport`, `PassHasNoUniform`, `ViewportNotRebound`, then the chain's
own answer.

**The camera has one write route.** `set_view` takes the CSS matrix and a
device pixel ratio. It writes the 80-byte `DeviceCamera` into the uniform at
group 0 binding 4, past the route uniform and the folded modality table that
`voi.wgsl` reserves at bindings 1 and 2, and sets `Dirty.camera`. The uniform is sixteen column-major
CSS floats followed by four scale lanes. Lane `.x` is the device pixel ratio.
The other three lanes are padding. The fragment shader divides the
device-pixel position by that ratio before it multiplies by the CSS matrix.
Registration writes the identity CSS matrix and ratio `1.0` through
`device_camera`. `set_view` replaces those 80 bytes from the same helper. It
does not write the VOI uniform and it does not increment `uploads`,
`lut_uploads` or `brick_uploads`. A viewport that never calls `set_view`
still has that identity camera from registration. A fragment outside the
stored texture is `(0, 0, 0, 1)` and does not run `lut_chain`. `mark_dirty`
still accepts `camera`, because a resize sets that flag and keeps the stored
matrix and ratio. Device-loss recovery drops the uniform and keeps the CSS
floats and the ratio. `rebind` writes them into the new buffer as the same
80-byte `DeviceCamera`. The CSS matrix itself is `View::camera_matrix` in
[viewport.md](viewport.md). The 96-byte viewport state copy keeps its own
64-byte camera field. That readback is not this uniform.

**Stored samples upload with `write_texture`.** `register_stored` asks
`adapter.get_texture_format_features` for `R32Float`, then `Rg32Float`, then
`Rgba32Float`. A format is usable when it has `TEXTURE_BINDING` and
`COPY_DST`. `R32Float` wins on every tier when it is usable. Tier B may take
the next usable float format. Tier A does not substitute. If none qualify the
call is `UploadError::FormatUnavailable`. `Rgba8Unorm` is not a candidate.
A wider format packs each sample into `.r` and writes zeros in the other
channels at upload time, which is not a frame-loop allocation. The `R32Float`
path copies the caller `&[f32]` with `bytemuck::cast_slice` and
`queue.write_texture`. Samples are stored values and are not clamped. The
length must be width times height. A wrong length returns before the copy and
before `uploads` changes. An axis of 0 is `EmptyExtent`. An axis longer than
the device `max_texture_dimension_2d` is `ExtentUnavailable`. The texture is
not created and `uploads` stays put. An axis equal to the limit is accepted.
`rebind_stored` applies the same limit to the extent registration recorded.
A matching extent reuses the texture. A different
extent replaces it at that call, which is a data change and not a frame-loop
allocation. The tick only binds the view it already holds. Rebind checks the
format the slot remembered.

**`uploads` counts sample uploads, not window changes.** A new sample slice
increments it by one and sets `Dirty.data`. `set_voi` leaves it unchanged.

**`lut_uploads` counts colour-table selections, not window changes.**
`select_colour_lut` creates an `Rgba8Unorm` texture of height 1 and fills it
once with `write_texture`. That increments `lut_uploads` by one. `uploads`
stays the stored-sample counter. `set_voi` still writes thirty-two bytes. It
does not write the colour texture and it does not increment `lut_uploads`.
A device-loss restore writes the remembered table again and does not
increment `lut_uploads`. The placeholder texture created at registration is
not a selection and is not counted. A table wider than the device
`max_texture_dimension_2d` is `ColourUnavailable`. The texture is not created
and `lut_uploads` stays put. Tier C does not upload that table. It still
draws the palette.

Two keys, and they are not interchangeable. A preset is indexed by the
display value `lut_chain` already produced. The texel replaces greyscale
normalisation. The section 18.4 uniform stays the LUT decision, including
`invert`. A palette is indexed by the stored sample, per deviation D-23.
Its texels are `ColorTransform::map_into`, copied once. The baked range is
the first mapped input through the last entry. It does not extend to stored
0. A stored value outside that range uses an endpoint texel. The shader does not
walk the descriptor and does not run `lut_chain` for a palette. When no
colour LUT is bound, mode 0 keeps the greyscale normalisation, and that path
still emits the unclamped LINEAR value.

An out-of-range display index uses the table endpoints. That clamp is not
applied to the value `lut_chain` returns before the lookup. Palette on a
monochrome photometric interpretation is unavailable. A preset on a palette
image is unavailable. ICC is unavailable and is not passed through as device
RGB. `Rgba8Unorm` here is the colour table. It is still not a stored-sample
format.

Tier A, on this host's default adapter, read `grey` at display 40 back as
RGB 40, 40, 40 and the `stops` texels at 0, 128 and 255. Stored samples 9
and 10 read back the first palette entry and stored 11 read back the second.
`set_voi` left both `lut_uploads` and `uploads` unchanged across those
windows. With no colour LUT bound, the carried LINEAR finding read back
above 255, within `0.001` of `297.5000305175781`. That check is the existing
shader tolerance on an `Rgba32Float` value. It is not an 8-bit comparison
with tier B. A tier B colour LUT readback was not run, so the plan's tier A
against tier B failure condition was not measured. The ignored native GL
test was run and found no adapter. That miss is not a tier B colour pass.
The section 18.3 tier B run below is the greyscale path only.

**Recovery drops per-viewport objects.** A bind group or buffer from a dead
device cannot be bound on its replacement, so `install_recovered` drops
every per-viewport slot, adopts the recovered tier, and marks every viewport
fully dirty. The caller re-supplies a caller-owned source through `rebind`.
A viewport that owns a stored texture is recreated through `rebind_stored`
at the extent the registry still holds, and that call does not increment
`uploads`. Held frame textures are dropped before the surfaces they came
from, and the surface-bound marks clear with them. The shell still holds the
canvases and supplies them again through
`bind_surface`. The registry keeps each pass, its last uniform values, the stored
extent and the colour table bytes, so nothing but GPU objects is rebuilt.
The kept camera is the CSS matrix and the device pixel ratio. `rebind`
writes those into a new 80-byte `DeviceCamera` uniform.

A browser WebGL2 volume worker uses one private surface for all of its
cells. Every dirty plane or slab renders at its own origin into an RGBA8
unorm target. A render pass composites those targets into the shared
surface in the same encoder. After the single submit and present, the
worker copies the drawn rectangles to its cell canvases within the same
task. The graph tracks the rectangle and active row by logical cell
through a plane-to-slab handover.

**An individually bound surface is the colour attachment for that tick.** `bind_surface`
records the surface and its extent, sets the camera flag and marks the slot
surface-bound for the stale grouping. It does not call
`rebind` and it does not increment `uploads`. `tick` calls
`get_current_texture` for each dirty surface viewport that can encode.
Success and Suboptimal are drawn. Any other status leaves the slot empty,
keeps the dirt, and does not draw the caller-supplied placeholder. `present`
runs after the single submit, once per acquired texture, in registration
order. A viewport with no surface keeps the caller-supplied view from F-038.
If nothing was encoded, held textures are dropped without `present` and
nothing is submitted.

**Resize does not go through `rebind`.** `reconfigure_surface` drops any held
frame texture, then configures the surface at the new extent when the format
still matches the graph. A format that would differ returns
`SurfaceError::FormatDiffers` before `configure`, so the previous
configuration stays. `rebind` and `rebind_stored` are not called. A
stored-sample texture stays where it is and `uploads` does not change. The
camera flag is set so the next tick draws the new extent. `rebind` on a
viewport that owns stored samples still returns
`GraphError::StoredNeedsRebind`, and `rebind_stored` still recreates that
texture without incrementing `uploads`.

Native tests have no canvas. They replace a caller-supplied offscreen texture
through `rebind` and `rebind_stored`. That is the path a viewport with no
surface already has. A real surface texture cannot be stored across frames,
so the browser path acquires and presents inside `tick`.

**Tier C opens no surface.** `RenderGraph::new` still returns
`TierCUnavailable` on CPU. `attach_target` is not called. `device_extent`
still runs with no device. It is CSS size times device pixel ratio, rounded
half away from zero per axis, then saturated to `u32`. A strictly positive
CSS axis that rounds to 0 becomes 1. Non-finite inputs, a ratio that is not
strictly positive, and a positive ratio whose `f32` narrowing is not positive
are refused. That last condition keeps the CPU extent and the GPU camera
uniform on one policy. The function touches no GPU. F-X003 does
not make this graph draw. `CpuRaster` is a separate scalar path. It is not a
software device and it does not call `RenderGraph::new`.

**Bricks upload into a padded atlas cell.** F-122. `upload_brick` copies
one `Brick` into one 3D atlas per sample format, not into a texture per key.
The format is `R8Uint` for `U8`, `R16Uint` for `U16`, `R16Sint` for `I16`,
and `R32Float` for `F32`. `Unorm` is not a candidate. A format other than
that mapping is `FormatUnavailable`, and no second format is tried. Tier C
returns `Unavailable` before a format is named and before a texture is
created, and the host brick is given back. An axis of 0 is `EmptyExtent`. An
axis longer than `max_texture_dimension_3d`, or a row whose byte count does
not fit in `u32`, is `ExtentUnavailable`. The pinned tier B floor for that
limit is 256. A brick edge of 128 fits. A longer volume axis is more bricks.
`bytes_per_row` is the brick width times the sample width. The cell is
padded to the format's fixed edge, 128 for `U8` and 64 for the wider
samples. The true extent is written at the cell origin and the rest of the
cell is zero. The accepted buffer length is the voxel count times the sample
width. Any other length is `WrongLength` and returns before `create_texture`.
`ocelli-cache::Residency` charges the padded cell against the graph's byte
budget, 268,435,456 bytes by default, and admits it before any write. A cell
that does not fit is `Residency` and the host brick is given back.

**Atlas growth replays from the stamps.** A bank starts empty and grows to
the doubled packed cell grid under the budget, not to the smallest pack that
holds the new demand, so the spare cells are the capacity a speculative
lookahead spends without a second growth. Each growth charges the new
capacity and leaves the old capacity retiring until queue safety. The graph
creates the new texture, replays every committed cell of that format from
`brick_stamps` at its stored cell index, and retargets every ray bound to
that format at the new texture with the new cell grid. The cell indices and
the indirection entries do not change, so a bound row keeps sampling the
same bricks across a growth. A resident key that is uploaded again keeps its
cell index and takes the new bytes in place, so a bound row reads them
without another bind. The upload marks that row data-dirty for the next
tick.

**`brick_uploads` counts brick uploads, not window changes.** A successful
upload increments it by one and replaces the cell already held for that
`BrickKey`. `set_voi` writes the thirty-two uniform bytes and does not
increment `brick_uploads`, `uploads`, or `lut_uploads`. `install_recovered`
drops the atlases, the cell records and the stamps and does not increment
the counter. `volume_brick_textures` counts a volume's resident cells, bound
or not. The volume worker binds only the bricks of the level F-120 selects
that the camera's ray hull meets, or the hull's intersection with the F-122
Depth band. F-121 draws that level. After every row of a frame has
finished, `settle_volume_ray_bricks` releases the cells no row binds when no
row binds the volume, and otherwise evicts the least-recently-used unpinned
cells of a full bank. Nothing is released while the frame's rows are still
committing or refusing, and a retired cell's slot becomes reusable only at
that settle, after queue safety. Removing a ray row outside a frame, as
leaving 3D does, releases every cell no row binds. `release_speculative_volume`
drops a direction reversal's lookahead cells. The host brick is not inserted
into `BrickCache` after a successful copy.

**Progressive upload is a ready brick.** `RenderGraph::sync_volume` walks
`Volume::ready_bricks` and calls `upload_brick` when the level-0 bytes
differ from the stamp. The stamp is those bytes. It is written only after
the upload returns. A repeated sync of equal bytes does not increment
`brick_uploads`. A brick the list omits gets no cell and no zeros.
`install_recovered` drops the stamps with the atlases, so the next sync
uploads ready bricks again. An upload that replaces a cell a volume ray is
bound to keeps the cell index, so the ray reads the new bytes without a
rebind. A format change drops that ray and marks the viewport data-dirty.
Tier C returns `BrickUploadError::Unavailable`
before a cut and before a stamp write. A grid product that does not fit in
`u32` is `ProgressError::Grid`. `sync_volume` uploads level 0 only. The ray worker
uploads a coarser level's brick through `cut_level_brick` when it draws that
level.
`ProgressReport` returns `present_count` and `dims[2]`. `sync_volume` takes
the same `&ResolvedAdapter` `upload_brick` already requires.

## Solid segmentation surfaces

The volume graph stages the selected triangle vertices, indices and
depth attachment before its next tick. The mesh uses the volume
camera's patient transform and an opaque depth-tested draw. The
worker retains the accepted mesh through a refused replacement.
MPR uses the same admitted triangle geometry for plane cuts.
Tier C can present planar overlays and answers a named refusal for
a solid mesh.

## Volume ray

Each ray source names its timepoint. The ready set must use that timepoint on every key. A time change on the same grid and atlas format reuses the row's indirection texture and upload scratch. The prior keys stay pinned until presentation accepts the candidate or restores the held table.


**The composite volume ray compiles beside the stack.** The key is
`VolumeRaycast`, composite, and the tier. Tier A and tier B share the
fragment logic and `VOI_WGSL`. F-122. Two variants specialize the atlas
declaration at initialization. Unsigned samples use `texture_3d<u32>` and
signed `R16Sint` samples use `texture_3d<i32>`. The texture sample converts
to `f32` before the folded modality table. Group 1 holds three bindings: the
format atlas at 0, the level's `R32Uint` indirection table at 1, and the
`texture_2d<u32>` fixed-axis residency row at 2. A brick coordinate maps
through the indirection table to an atlas cell plus one, and a zero entry is
an absent brick. The atlas cell origin plus the local voxel is the sample.
The indirection grid is one texel per brick of the level grid, and a grid
past the device `max_texture_dimension_3d` is `IndirectionLimit` before
allocation. The residency row's width is fixed at the first bind
from the longest volume axis and survives a dropped binding, so an atlas
growth does not reset it.
A later bind that needs a longer axis is `CapacityExhausted` and the previous
binding stays. A width above the device `max_texture_dimension_2d` is
`RayUnavailable` before the texture is created and the previous binding stays.
There is no compute entry and no storage buffer. MIP and the other volume
blends stay uncompiled. `request_outcome` for those keys is `Unavailable`.

**The integral is front to back.** The fixed-axis walk skips a step whose
residency flag is 0. The camera walk checks the ready brick coordinates
before either walk reads the sample's stored value. Display colour comes from the
existing VOI uniform, whose stage 1 reads the folded modality table the ray
composes at group 0 binding 2. Opacity is a 256-entry uniform at group 0 binding 4. The bytes are
1024. A uniform array stride is 16, so the shader packs them as 64 `vec4`
values and reads one component. The address is `table_index(display, 255)`,
the same rule as `display_index`.
`Flat` is `0.5` at every index. `Ramp` entry `i` is `i / 255`. A caller
table of any other length, a non-finite entry, or an entry outside 0 to 1
is refused and the previous table stays. The uniform is created at bind.
`set_opacity` writes those bytes and does not upload a brick. The same bytes
do not allocate a second uniform. Shade weights are a 16-byte uniform at
group 0 binding 5. Ambient defaults to 1 and diffuse defaults to 0, so the
unlit colour matches the opacity integral. `set_shade` writes that uniform
and does not upload a brick. A non-finite weight, or a weight outside 0 to 1,
is refused and the previous weights stay. The normal is the central difference
of modality values in millimetres, as the reference renderer takes it, F-297.
A neighbour a clip plane removes reads modality 0, the reference's rule under
any clip plane. A neighbour in another bound brick is read through the same
indirection table, an index past a volume face clamps to the face, as the
reference renderer's clamp-to-edge texture does, and a neighbour in a brick
that is not bound reads the centre's value. With diffuse above 0 that happens
only while the progressive prefix is incomplete. At diffuse 0 the binding
leaves margin bricks out and the neighbour cannot change the shade. The ray
uniform is 96 bytes: the axis, dimensions, steps, brick edge, the atlas cell
grid, the indirection extent, three spacings, the level-zero opacity
reference step and the F-122 Depth band. The fixed-axis light keeps its
decreasing-index direction.
Camera light points toward the eye in the volume's physical basis. Shade
is ambient when the gradient length is 0.
Otherwise it is `ambient + diffuse * abs(dot(n, light))`, two-sided as the
reference renderer lights a single-component volume, F-297. The shaded value
is `colour * shade`. Transfer opacity is not multiplied by the shade. Colour
and alpha accumulate `(1 - A) * colour * shade * alpha` and `(1 - A) * alpha`.
The pipeline blend is off, so the integral is not blended a second time.
Clip planes are a 256-byte uniform at group 0 binding 6. The prefix holds the
patient origin and the three direction columns. Six slots follow. A slot with
normal w of 0 is disabled. The kept side is `dot(point - plane_origin, normal) >= 0`,
so a sample on the plane stays. A discarded sample adds no colour and no alpha.
The brick stays bound. `set_clip_planes` accepts at most six planes. A
non-finite component or a zero-length normal is refused and the previous list
stays. Length zero means every component is zero. A square that underflows
does not refuse a component that narrowed to a non-zero value. Zero planes leaves the measured ray unchanged. The uniform is created
at bind. `set_clip_planes` writes it and does not upload a brick.

**Every ready brick in the caller set is resident, or none of this call is.**
The ray samples four bindings: the atlas, the indirection table, the
residency row and the folded modality table. A sampled-texture limit below
four, a bind-group limit below three, or a ready count of zero returns
`SampledTextureLimit`. A ready brick that is not resident, or an indirection
charge that does not fit the budget, returns `ResourcePressure` and keeps the
previous binding. The ready count is no longer bounded by the former direct
slot count: a set larger than it is admitted when the atlas cell budget and
the device limits admit it. The ray does not draw a subset. The caller slice
is not compared with `Volume::ready_bricks`.

**The residency row reserves the finest level the worker can draw.** The
first bind fixes the row width at `max(dims, residency_capacity)`, capped at
the device `max_texture_dimension_2d`. F-121's worker supplies level 0's
longest axis, so a coarse first bind leaves room for a finer level at the
same viewport. The fixed width is kept on the slot when a binding is dropped,
so an atlas growth or a format change does not let a coarse rebind shrink it.
A later bind whose requested axis or step count exceeds that capacity
returns `CapacityExhausted` before any upload and keeps the previous binding.
A single-level source supplies zero, which keeps the `max(dims)` rule.

The folder viewer's chunk-cost preview reads the existing budget and used
bytes without binding, uploading, pinning, or charging. Apply uses the
regular camera and residency admission path.

**The indirection charge is per row.** One `R32Uint` texel per brick of the
level grid is charged against the same byte budget, keyed by viewport. A
rebind releases the previous row's charge before taking the new one. A row
removal releases it. The bank capacity the worker plans against deducts the
row's indirection bytes without charging them, so an upload admitted at that
capacity always leaves room for the table.

**F-121 and F-122's worker reserve request scratch at row registration.** The
per-request flag vector takes level 0's step count, the finest grid, and the
descriptor vector takes the admitted atlas cell capacity, so no selected
level's steps and no view's visible count exceeds them. A coarse-to-finer
zoom refills both without growing either. A successful upload reads a
resident size class and writes the padded cell, and a speculative upload uses
only capacity the mandatory union left.

**One admission pins its whole mandatory set.** The worker pins every
resident candidate before the first upload of a bind and pins each newly
uploaded candidate as it lands, so a pressure eviction during a later upload
cannot take an upcoming member of the same bind. The pins go when the bind is
accepted or refused, and the bind itself pins the accepted keys before it
unpins the previous binding's, so an old peer keeps its cell and handle
through the swap. The hit and miss counters move once, at the accepted bind,
not at the upload that committed a cell, and an accepted bind promotes a
speculative cell it samples to mandatory.

**The Depth band clips the same interval the worker selected.** The source
carries an optional Depth position in 0 to 1, or nothing for the full
volume. The band width is one third of the volume's projected depth along
the camera forward axis. The worker intersects its view hull with that slab
and the shader clips the clipped ray interval to the same two patient
millimetre bounds. A camera change with an accepted position rewrites the
band in the same 96-byte uniform. The reset view writes the full volume. A
signed Depth step shifts the band along camera forward until the fastest
selected-level index component advances one brick edge. A direction
reversal, orbit, reset or level change drops that row's stale speculative
keys before mandatory admission. A peer's speculative keys remain eligible
for reuse under the shared budget.

**Tier C returns `TierCUnavailable`.** `RenderGraph::new`,
`volume_ray_admission`, `set_opacity`, `set_shade` and `set_clip_planes` refuse CPU before an image exists.
This story does not return a CPU vector of ray colours. F-X005 owns that path.

**One submit per frame still holds.** The ray bind group is encoded only
when the viewport has been bound. `set_voi` writes the same thirty-two bytes
for a volume viewport. The ray pass does not accept `set_view`.

`VolumeRayCamera::fit` constructs the patient-space orthographic camera
against the device pixel extent and the volume's physical dimensions.
`VolumeRayCamera::at_level` re-expresses that camera in a drawn level's
index space by inverting F-119's half-voxel map, so its patient centre,
device pixel size, view box and ray diameter are unchanged. The bound
source carries that level's dimensions, spacing and voxel-zero patient
origin, and `set_volume_ray_camera` writes a 96-byte uniform after verifying
that the camera matches the bound level and target. An equal update writes
nothing and leaves the row clean. A prospective extent can be checked
before reconfiguring the surface. A ray intersects voxel-centred bounds and
walks the positive-length intervals, advancing all axes tied at a crossing.
The camera path clips the whole ray once against the six plane half-spaces,
then each segment contributes its intersection with the kept interval, so a
plane through a voxel centre keeps half that voxel's chord. A zero-width
intersection adds nothing even at full opacity. For opacity `a`, chord
length `d` in millimetres and the level-zero minimum spacing `ds_ref`, the
ray uses `1 - pow(1 - a, d / ds_ref)` and preserves the exact zero and one
endpoints. The drawn level's own spacing drives the gradient differentials
only. Fixed-axis callers keep the per-voxel integral and their centre clip
test.

The worker checks the complete candidate's brick count against the graph's
actual compiled slots before staging. At most one new ready brick enters
each applied loading frame. A missing brick contributes neither colour nor
opacity. Row retirement removes unbound keys for the former residency and
keeps keys that another ray row still samples.

The orthographic ray binds a 16-byte mode record and 1024 bytes of
packed RGBA8 entries at row creation. RGB Stops uses the shared
`ColourLut` preset and indexes it after VOI. Grayscale keeps the
continuous VOI result. Opacity reads the same post-VOI index
independently, and gradient shade affects RGB while leaving opacity
unchanged. Clip planes keep the nonnegative patient-space half-space,
including centres on the boundary.

`set_volume_ray_appearance` validates the complete opacity, colour,
shade and clip candidate before writing. It writes only changed
uniforms. An equal update leaves a clean row clean. A changed
appearance enters the same graph tick and surface publication as the
camera. It introduces no brick upload or buffer allocation in the tick.
On WebGL2, the worker copies submitted peer rows first and the edited
appearance cell last, at its existing bitmap size. A refused peer copy
leaves the edited bitmap untouched. The previous uniforms are restored
before a later draw, and a refused copy leaves the submitted rows dirty
for retry.

## Thick slab

`PassKind::Slab` compiles four fragment pipelines from one module. The
override `slab_blend` is 0 for composite, 1 for MIP, 2 for MinIP and 3 for
average. `VOI_WGSL` is included once. Composite loads the centre sample.
MIP, MinIP and average reduce what the value texture holds, modality values
because the graph pre-applies stage 1 when it stages, and then call
`lut_chain` once. For a positive slope MIP, MinIP and composite select the
same texel they would select on the stored samples, and for a negative slope
MIP and MinIP swap. There is no storage
buffer and no compute entry. Labelmap edge on
this pass is uncompiled. `show_slab` returns `BlendUnavailable` and does
not bind composite.

An absent pixel discards before a value load. A bound surface clears to
black. An unbound pass retains previous colour at an absent pixel when
the attachment loads, as a later pass on a shared target does. The value
texture is one `write_texture` of the full width, height and sample count. Each row is
padded to the copy alignment once. An absent column is zero in that
texture and zero in the mask. A dimension of zero, or a
dimension above the device `max_tex_3d`, returns `ExtentUnavailable` and
does not upload a smaller image. Tier C returns `TierCUnavailable` before
the image is read.

`set_view` accepts a camera matrix on the slab row, and the slab pass uses
that camera to place the plane on the target. `set_slab_blend` changes the
blend, keeps the textures and marks data dirty. `held_slab` reports the tag
of the staged image. `slab_stagings` counts texture staging separately
from stack `uploads`.

`move_surface` transfers the binding between the plane row and the slab
row, clears the old row's frame texture and marks the destination camera
dirty. A cell reuses its slab row across thickness changes. A dirty slab
and a dirty stack still share one submit per tick.

## Fusion

Fusion is not a `Pass` and it is not a slab blend. `RenderGraph::show_fusion`
binds two concrete volumes. Volume B is in front of volume A. The fragment
module is `VOI_WGSL`, the shared `table_index`, and `shaders/fusion.wgsl`.
It calls the existing `lut_chain`. It does not re-type the window. The
composite is `pet * opacity_pet + ct * opacity_ct * (1.0 - opacity_pet)`.
An absent sample writes 0 into the stored plane and 0 into the presence
plane. The shader does not window a texel whose presence is not greater
than 0. The composite does not treat that stored 0 as a present sample. A
present volume whose partner is absent is drawn on its own. A slice that
becomes present is a new sample even when its bytes are unchanged. So is a
change of voxel kind or of the volume dimensions. A 256-entry
colormap is read at the display index after the window. An omitted table
scales the windowed display value by that chain's output range, the same
ratio the stack shader uses.

The window pass and the composite pass are recorded in the tick's existing
encoder. The tick still submits once. An opacity change writes the uniform
and does not upload the sample textures again. A settled request does not
encode. Tier C returns `FusionError::TierCUnavailable` before a sample is
read. A UID mismatch, an empty UID, an opacity outside 0 to 1, a chain with
no section 18.4 uniform, a colormap whose length is not 256, and a plane or
spacing that cannot be sampled return before the published frame changes.
A plane axis longer than the device `max_texture_dimension_2d` is
`Unavailable`. The previous fusion view stays.
A lost device is `Unavailable` and is not a frame mismatch. The sample
planes use the preserving float format a slab upload would choose. When
that format or the `Rgba16Float` window target cannot be bound, the bind
returns `FusionError::Unavailable` and writes no CPU image.

The folder viewer uses `show_fusion_viewport` for a concrete viewport row.
The base grid gives the fitted device rectangle. Each input has its own
sample and presence planes, LUT chain, palette and opacity. The graph
keys sampling by the exact pair and target plane. Opacity changes reuse
those sample textures. An equal settled request skips the draw.

Tier A renders to the cell surface. Tier B draws in the shared atlas and
copies into the destination cell. The live worker reports readiness and
per-side absent counts after presentation. A late acquisition or copy
refusal keeps the committed pair and visual controls. A valid retry can
restore the same extent without sampling or uploading the inputs again.
Recoverable WebGPU loss rebuilds the committed row from its retained pair.

## Tier C colour bytes, F-239

`colour_bytes_into` in `cpu.rs` turns one band of colour samples into three
display bytes per pixel, `R G B` row major, for a caller that draws without a
view, such as a local reply. It takes a `RasterColor`, a `ColourWindow`, the
band's stored samples, the column count, a caller-owned `Vec<Rgb>` scratch
and the output. A band is `out.len() / 3` pixels and must be whole rows. The
scratch grows to the band when it is smaller and is never shrunk, so a frame
drawn band by band allocates once.

It runs the same steps as `CpuRaster::raster_color_into` and no others:
`ColorTransform::accept_source`, the stored display byte check after the
transform's sample scale, `map_colour`, which is stage 4 and then the colour
window, and `rgb_bytes`, the channel byte rule. `raster_color_into` passes
`ColourWindow::initial`, which is skipped, so its frames are unchanged.
`colour_bytes_agree_with_the_raster_at_an_identity_grid` asserts the two
entries give the same RGB at an identity view. Every refusal writes nothing:
`Unavailable` for `RasterColor::Unsupported` or a sample that is not a
display byte, `OutputLength` for a ragged output, `Extent` for an empty band,
zero columns or a part row, and `Length` for a band of the wrong length.

The folder viewer is a production consumer. It holds the resolved transform,
including the accepted ICC subset, and converts whole-row bands into its
three-byte RGB reply. The window and invert run after ICC. Both readout paths
share the same pre-window conversion, rather than measuring rounded replies.
GPU routes continue to report unavailable for accepted profiles they cannot
apply. The native folder viewer uses the CPU route.

### The channel byte rule rounds a tie to even

`byte_from_channel` is the nearest code in `0 ..= 255`, and since F-239 a tie
goes to the even code, the operator's decision of 2026-11-07. That is
`Uint8ClampedArray`'s rule, so it is cornerstone3D 5.8.2's for every colour
channel its CPU path windows. It was a tie up until then. The rule governs
colour bytes. The search compares with the
exact half, `value >= code - 0.5`, and an exact tie between an odd and an even
code gives way to the even one. `a_tie_rounds_to_the_even_channel_byte` holds
eight ties of both parities and the float either side of each.

**Tier C monochrome reaches the rule only with whole codes.** A preset draw
reads its byte from the table `display_index` or `reference_ramp_index`
addresses, so the monochrome tie decision is that address. By the lead's
ruling R2 after F-239's library review pass 1 it keeps its rounding:
`display_index` rounds a tie up, which tiers A and B share through WGSL
`table_index` and which matches the reference's `Math.floor(x * 255 + 0.5)`
table quantisation, and the grey LINEAR ramp already rounds to even. So
monochrome bytes are unchanged, and that is measured. On 2026-11-07, the tier C
candidate producer, `ocelli-compare produce`, over the corpus rows the
reference run holds, built once at F-239's tip and once at the same tip with
only the tie line reverted: 102 views written, 0 bytes differ. That is 86
monochrome stack views, 90,177,536 bytes, the 9 volume views and the 7 colour
and palette views. The reverted build turns
`a_tie_rounds_to_the_even_channel_byte` and
`a_colour_window_tie_rounds_half_to_even` red, so the two builds did differ.

**Tiers A and B, measured on a real adapter**, Apple M4 Max under Metal, with
the ignored tests in `crates/ocelli-render/tests/byte_ties.rs`. The grey ramp's
byte is WGSL `round_half_even_byte`, and it agrees with tier C at all 255 exact
ties and the float either side of each, 765 values, asserted. The render
target's own float to `unorm8` store, which `present_display` reaches with no
colour table bound, is measured and not asserted, because the conversion
belongs to the driver. For display `k + 0.5` written as `(k + 0.5) / 255`, it
stored the upper code at all 255 ties, so 128 of them, every tie whose lower
code is even, differ from tier C by one code. `(k + 0.5) / 255` is not exact in
`f32`, so that count describes this adapter's store of those floats and not a
tie rule the hardware states. No tier C path is the counterpart of that store,
because tier C always draws monochrome through a table, and no colour route on
any tier reaches it. The lead's ruling R3 recorded that store as measured and
left it to the driver. F-315 replaces R3 for 8-bit unorm targets, below:
`present_display` now rounds the grey code half up itself, which is
`display_index`'s rule and so tier C's monochrome rule too.

## The 8-bit unorm store, F-315

**The stack plane, fusion, the thick slab, the volume ray and solid surfaces
round their own 8-bit unorm store half up**, so the stored code no longer depends on the
driver. This is the operator's decision of 2026-12-09. Vulkan's
float-to-unorm conversion returns one of the two closest codes and only
should round to nearest, and WebGPU leaves the choice to the implementation,
so a channel of exactly `k + 0.5` codes may store either neighbour. On this
repository's two hosts it does both. The M4 Max under Metal stored the upper
code at all 255 ties (F-239 above). The Linux Quadro P400 under Vulkan stores
the lower code at all 255, measured by `byte_ties.rs`. That failed fusion
command 48's half-opacity check, which expects 128.

The rule is `display_index`'s, `floor(x + 0.5)` clamped to `0 ..= 255`,
ties up, and it lives once, in `shaders/unorm8.wgsl` (`UNORM8_WGSL`). The
five modules include it. **The colour is carried as display codes**, not as
`[0, 1]` units, because WGSL division is 2.5 ULP and the P400 divides by a
reciprocal: `255 / 255` there is `0.99999994`, so a unit value can miss the
tie the CPU composite hits. `unorm8_window` returns `display - ymin` when the
output range is 255 and scales by `255 / range` otherwise. `unorm8_table`
rounds a colour-table texel back to its byte. The volume ray's stop colours
are whole bytes already. The premultiplied ray composite and the fusion
composite are linear in the colour, so they run unchanged on codes. Alpha
stays a unit value and is rounded at `255 * alpha`. The store receives
`n / 255`, which is within 1e-5 codes of `n`, so there is no tie left.

**On a float target a white sample is exactly 1.** `unorm8_window` returns 1
at `display == ymax` and 0 at `ymin`, and `unorm8_byte` returns 1 at byte
255, rather than dividing, because WGSL division is 2.5 ULP and the P400's
runtime `255 / 255` is `0.99999994`. Those are the correctly rounded
quotients. The ray composite adds `remaining * c * a` to colour and
`remaining * a` to alpha, so a white sample's red equals its alpha bit for
bit, which `volume_camera_corner_ties_have_no_zero_length_neighbours`
asserts. The interior still divides.

The pipeline constant `unorm8_target` selects this. `unorm8_constant(format)`
sets it true for `Rgba8Unorm` and `Bgra8Unorm` and false for any other
target, where every helper returns the value written before F-315, so the
`Rgba32Float` readbacks the F-041, F-054 and ray tests use are unchanged. It
has no default, so a pipeline that omits it fails to build. Both fusion
passes take the constant of the OUTPUT format, so the `Rgba16Float` window
target holds codes, which `f16` stores exactly for every half up to 1024.
That moves the driver dependence rather than removing it: a code that is not
a half is still rounded to `f16` by the driver, which the P400 was measured
to truncate, and an adapter that rounds to nearest even can store one code
high. Table-coloured fronts carry integer codes and stay exact.
Tier B compiles the same WGSL through naga's GLSL backend, and wgpu-hal's
GLES device processes the override. Tier C has no fusion, slab, ray or solid
surface pass, and its byte rules are unchanged. Its stack plane draws grey
through the table `display_index` addresses, ties up like this store, and
quantises a blended palette channel with `byte_from_channel`, ties to even
since F-239. So the stack plane's palette blend can differ from tier C by one
code at a tie whose lower code is even, `126.5` storing 127 here and 126 there.
The tie the fixture draws, `127.5`, stores 128 under both.

| Shader | Target | F-315 |
|--------|--------|-------|
| `fusion.wgsl` `fs_fuse` | the graph's colour format | quantised |
| `fusion.wgsl` `fs_window` | `Rgba16Float` | not 8-bit unorm, carries the output's domain |
| `slab.wgsl` | the graph's colour format | quantised |
| `raycast.wgsl` | the graph's colour format | quantised, colour and alpha |
| `solid-surface.wgsl` | the caller's format | quantised |
| `labelmap.wgsl` | the graph's colour format | not needed, it copies an `Rgba8Unorm` texel, `n / 255` |
| `voi.wgsl` | none | not needed, no entry point, its `f32` output feeds the others |
| `GRAPH_WGSL` in `graph.rs` | the graph's colour format | quantised, the grey store, the colour-table read and the palette linear blend. The fixed black of a rejected or absent texel is exact |
| `ORTHO_OVERLAY_WGSL` in `graph.rs` | the graph's colour format | the fragment copies an `Rgba8Unorm` overlay texel. For 8-bit source and destination, fixed-function alpha blending of their byte codes has denominator 255, so it cannot yield a half-integer code |
| `volume_surface.wgsl` | the surface format | copies the prepared cell texel |
| `fill_rate.wgsl` | the probe format | the fill-rate shader measures fragment throughput and supplies no viewer pixels |

The fixtures are hand-computed. `fusion_gpu_rounds_an_unorm8_tie_half_up` is
red on the P400 against the pre-F-315 shader and green after it.
`a_solid_surface_rounds_an_unorm8_tie_half_up` and
`the_shipped_store_rounds_each_tie_half_up_on_a_real_adapter` in
`tests/unorm8.rs`, which draws the shipped `UNORM8_WGSL` at HLD 18.3's ties,
are red with `unorm8_target` off, which writes the pre-F-315 value, and green
with it on. `the_slab_rounds_an_unorm8_tie_half_up`,
`the_ray_rounds_an_unorm8_tie_half_up`,
`the_stack_plane_rounds_an_unorm8_grey_tie_half_up` and
`the_stack_plane_rounds_an_unorm8_palette_blend_tie_half_up` drive the
production passes through `RenderGraph`, and are red on the P400 with
`unorm8_target` off and green with it on. They became observable on that host
with F-316's slot cap below. Only `127.5` from a window is drawn as a tie,
because `0 / w` is exact under any WGSL division. HLD 18.3's other
mathematical ties, `76.5` at stored -40 for example, come from `-80 / 400`,
which is not exact in binary, and `-120` gives `25.499998` in `f32` and
`25.499999999999993` in `f64`, so the window and not the store decides those
bytes. A value within a few ULP of a tie,
from an inexact window division for example, may still land either side,
which is decision D14's measured divergence and is not claimed bit-exact.

## The ray's brick slot cap, F-316

**`RenderGraph::new` compiles at most 512 brick slots**, whatever the adapter
reports. The ray module declares one `texture_3d` binding and one switch case
per slot, and the graph compiles two ray pipelines, unsigned and signed, at
creation. The Quadro P400's Vulkan device reports 524,288 sampled textures
per stage and `u32::MAX` bindings per group, so the slot count was 524,286,
the module 72,983,478 bytes, and creation did not finish. Pipeline creation
cost grows faster than linearly in the slot count on that device. Measured on
2026-12-10, one ray pipeline took 0.4 s at 14 slots, 2.6 s at 94, 11.8 s at
256 and 43.6 s at 512, and a 4093-slot graph passed 6.7 GB of resident memory
in under six minutes and was stopped. The NVIDIA driver caches a compiled
pipeline per program, so the 88 s a graph takes at 512 is paid once per test
binary on that host.

`RAY_BRICK_SLOT_CAP` is the most whole bricks the volume worker's residency
budget holds. `VOLUME_RESIDENCY_BYTES` is 256 MiB of assembled volume and
`BrickGrid::new` owns the edges, so a whole brick is 2 MiB at eight bits, 512
KiB at sixteen and 1 MiB at thirty-two, and the budget holds 128, 512 and 256
of them. `ocelli-wasm` pins the cap to that arithmetic. The measured
default and M4 Max limits compile 14 and 94 slots, both below the cap.
The P400 drew no ray before the cap because module creation did not complete. A visible set above the compiled slots is still refused, never drawn as
a subset. There is no eviction that would draw it in parts, see the brick
residency paragraph above.

## The CPU raster's interpolation mode, F-246

`Interpolation` in `crates/ocelli-render/src/interpolation.rs` declares the
two modes a stack display samples with: `Nearest` is `0` and `Linear` is `1`.
`Interpolation::from_mode` refuses any other value with
`InterpolationError::Unavailable`, so an undeclared mode is refused before
anything changes.

`CpuRaster::set_interpolation(mode: u32)` is a trial: it changes the next
draw and marks the frame dirty only when the mode actually changes, so an
identical repeat invalidates nothing. A mode that is not one of the two
declared ones is refused `RasterError::Unavailable` before the raster's state
moves, so a refusal preserves the mode and every drawn byte. Both modes are
available on tier C. The declared table's tier B linear capability is the
caller's fact through `available_when`, whose `tier_b_linear: false` is the
test double: a draw that must refuse linear on tier B refuses it and does not
return the nearest texel in its place.

Settled nearest draws of unmasked, axis-aligned monochrome frames use
the same inverse at device centres. When both off-diagonal terms are
zero, a row index depends only on y and a column index only on x. The
raster maps up to 1024 columns at a time, reuses identical rows and
checks every column before copying a uniform run pattern. On every
nearest monochrome draw, settled or interacting, masked or rotated, exact
16-bit integer samples resolve through a per-raster preset table of 98,304
entries, keyed over `[-32768, 65536)` and filled lazily per generation.
A presentation change advances the generation and invalidates the whole
table in O(1). The settled nearest geometry, the linear draw's per-axis
footprints and the corner memo are cached beside it: the geometry is keyed
by `GeometryKey` (the 14 view fields `View::cache_key` names, source,
target, device extent and DPR), and the corner memo is keyed by the full
source texel index and reused only within the draw that stamped it. A
draw-wide corner carry hands one pixel's four corner values to the next pixel
when it reads the same texel or an adjacent column, the previous one on a
mirrored row, keyed by row, column and
both neighbour flags, so it never serves a corner from another source row. Other samples go through the
same preset mapping directly.

The session reads validated frame bytes as four-byte little-endian words,
extending the sample buffer with the known count in one operation.
For a full draw the session exchanges its two pre-sized RGBA buffers
after success. The canvas and the last drawn frame then read from the
same buffer. A reduced draw keeps its zero-tailed prefix in the draw
buffer and replicates into the presentation buffer. A refused draw
does not exchange them.

The CPU raster reserves RGB scratch for a larger source before replacing its
current scratch. A failed allocation returns `RasterError::ScratchAllocation`
and preserves the raster generation, interpolation and allocation count.
A subsequent valid reservation can reuse or replace the current scratch.

The two modes sample at different geometric points. Nearest forwards the same
numbers to `texel_of`, which reads a corner-origin image coordinate. Linear
treats `0` as the centre of texel `(0, 0)` and blends the four texels around
the coordinate, weighted by the fractions, through `blend_points` and
`blend_display`. The raster passes an index to linear and `index + 0.5` to
`texel_of`, so the two modes are never one geometric point. A linear
footprint that leaves the image is `InterpolationError::Outside` and is not
clamped, so the destination stays unchanged. The native preview route's
display draw uses the same `blend_points` weights and the same Nearest texel
rule for its target-extent sampling, subtracting 0.5 on both axes before it
blends.

F-246 changed nothing on the GPU route. That route has taken a mode since
F-194: `RenderGraph::set_stack_interpolation` writes it into the camera
uniform's spare lane `scale.y`, the stack shader blends four `textureLoad`s
for Linear, and a mode the tier does not offer, or Linear on an orthographic
plane, is refused with `GraphError::InterpolationUnavailable` or
`SecondInterpolant`. The folder viewer's display route does not drive the GPU
setter: its mode travels to the CPU raster alone.

On wasm the raster's setter is reached through `setCpuInterpolation`, the
`ocelli-wasm` canvas export that maps the session's own setter onto it, and
the folder viewer's render worker applies the mode it receives beside the
frame in F-202's one-command batch. `wasm-bindgen` stays in `ocelli-wasm`
alone and no pixel crosses that boundary: the mode travels as one integer.

## Tiers

| Tier | Stored upload |
|------|----------------|
| A, WebGPU | Full, `R32Float` |
| B, WebGL2 | `R32Float` when it can be sampled and copied. Otherwise `Rg32Float` or `Rgba32Float`. If none of the three qualify, unavailable. `Rgba8Unorm` is not used |
| C, CPU | Unavailable as a texture. No device. A preset indexes the same bytes after `LutChain::map_into`. A palette uses `ColorTransform::map_into`. |

## What this does not do

No staging-buffer pool is built.
`write_texture` takes the caller slice. The oracle still has no Ocelli frame
to judge, so decision D7 stays open. F-042 drew the section 18.3 rows on
tier B. Headless Chromium WebGL2, Playwright 1.62.1 from `tools/oracle`, with
ANGLE on Metal and not SwiftShader. The renderer string was
`ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max, Unspecified Version)`.
The stored format was `R32Float`. LINEAR read back
`[0.0, 127.819565, 255.0, 63.909782]` against `LutChain::map_into`
`[0.0, 127.81955, 255.0, 63.909775]`. LINEAR_EXACT read back
`[0.0, 127.5, 255.0, 63.75]` on both sides. The gap at input 40 stayed.
`LINEAR_EXACT` at input -160 was `0.0`. The script exited 0. Native
`Backends::GL` found no adapter. That miss is not the tier B run. Slab MIP, MinIP and average have fragment bodies. Volume MIP and stack
MIP stay uncompiled. The segmentation overlay compiles labelmap edge
projection on the existing copy shader. Slab, volume and stack do not.
The carried LINEAR out-of-range finding is left where F-041
recorded it.

## On-demand render attestation

F-151 adds the Rust `ocelli_render::attestation::render_attested_stack`
entry point for a monochrome stack. It accepts a fitted `StackViewport`,
device pixel ratio and stored samples with their series UID, SOP instance
UID and zero-based frame index. The caller supplies the identity for the
decoded frame. The call reads the viewport's camera and presentation
through the same immutable reference used for the render. The call refuses
a presentation declaration whose polarity would restore differently from
the resolved LUT chain.

The call explicitly configures a fresh CPU raster for nearest sampling,
settled output and no filter or mask. It returns a frame only after the
raster reports a complete draw. Its owned RGBA8 buffer and version 1
record are exposed by read-only accessors. The record includes the literal
UTF-8 OCS1 snapshot, device pixel ratio, output extent, compiled engine
version, pipeline digest and output digest. The pipeline SHA-256 covers
the exact versioned CPU descriptor in `attestation.rs`. The output digest
uses F-015's framing with kind `stack` and the compact JSON tuple of series
UID, SOP instance UID and frame index as the view identifier. The
comparator uses the same hash function with its existing identifiers.

The snapshot and output describe the pre-display raster. This Rust API
runs on demand outside the ordinary frame loop. The later cross-target
harness and measured divergence work can consume the record.

## Stack pipeline audit

F-150 records the native Tier A candidate's stack pipeline ID beside the
adapter resolution, attachment format and sampling policy. The ID is a
SHA-256 digest of the length-prefixed compiler descriptor and the exact
stack WGSL source under the `ocelli-stack-fragment-v1` format. It uses the
pinned wgpu descriptor vocabulary. The graph compiler shares the target
state, layout entries and shader source with the audit. A native graph
stores the ID at precompilation and refreshes it when it rebuilds the pipelines.
The browser uses the same compile inputs without collecting this ID.
Device handles and labels are excluded. Reading the audit adds no work
to the frame loop.

| Variance source | Pinned stack input or control | Evidence boundary |
|-----------------|------------------------------|-------------------|
| Shader and pipeline options | Workspace wgpu pin, assembled WGSL, entry points, options, layout and color target. Both GPU tiers request the same fragment source. | The digest identifies compile inputs. The driver owns its translation. |
| LUT arithmetic | `ocelli-pixel` composes modality, VOI and presentation. The GPU uses the existing f32 shader parameters and stored-value route. D-13 fixes the lower fixture boundary. | The existing §18.3 CPU and shader fixtures cover the stated inputs. LUT uniforms and tables are presentation data. |
| Stored samples and filtering | The GPU stack reads integer texels with `textureLoad`. The native candidate explicitly selects nearest. The CPU attestation also selects nearest. | The 2x native GPU readback distinguishes adjacent stored texels. Interactive linear interpolation is a separate presentation choice. |
| Byte rounding | The CPU display table and the GPU `unorm8_store` apply their declared byte rounding before display. The graph's compile constant selects the unorm8 path from the target format. | The existing byte-tie fixtures distinguish this from rounding left to the attachment store. Float targets keep their intermediate representation. |
| Display compositing and colour | The native candidate renders `Rgba8Unorm` into a caller-owned offscreen target and uses the existing F-015 output digest. The F-151 CPU path keeps its pre-display buffer and descriptor. | This audit makes no claim about a composited browser canvas, a monitor profile, palette or video input, or volume and segmentation output. |
| Adapter and driver | The candidate records the adapter resolution alongside the compile ID and output evidence. | Same-host observations are bounded to the tested input and adapter. F-152 supplies the cross-target harness and F-153 the published divergence evidence. |
