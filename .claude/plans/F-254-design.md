# F-254, Patient-space multi-volume fusion in the showcase

**Status**: draft
**Epic ref**: E38.49
**Sprint**: S49
**Estimate**: 5w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, lines 22 and 28:

```text
- **Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

```text
- **Blend modes are shader variants** — composite, MIP, MinIP, average — selected by specialisation constant rather than branching per fragment.
```

`docs/hld/15-lut-chain.md`, section 18.1, line 37, the whole italic sentence:

```text
*If a Modality LUT Sequence is present it wins over slope and intercept. PET SUV is a separate path and needs the radiopharmaceutical sequence — do not fold it in here.*
```

`docs/hld/16-volume-representation.md`, section 19, lines 21 to 33, the
volume the story samples:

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

`docs/hld/23-performance-rules.md`, section 26, lines 20 to 28:

```text
- No allocation in the render loop.
- One queue.submit() per frame.
- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

`docs/hld/B-parity-surface.md`, Appendix B, line 26, the blend-modes row:

```text
| Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
```

`docs/hld/DEVIATIONS.md`, line 24, D-07, the tier rule this plan's tier rows
answer:

```text
| D-07 | §7, "Two capability tiers, one codebase", both of them GPU | A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer | ...
```

`docs/hld/DEVIATIONS.md`, line 28, D-11, the parity floor:

```text
| D-11 | Appendix B, "Measured from cornerstone3D v5.8.9 source", and the parity target stated as v5.8.9 | The oracle pins `@cornerstonejs/core`, `@cornerstonejs/tools` and `@cornerstonejs/dicom-image-loader` at exactly `5.8.2` | ...
```

`docs/lld/volumes.md`, lines 7 to 9 and lines 56 to 62, the tree's
transcription of PS3.3 C.7.6.2.1.1 for spacing and sorting:

```text
Spacing comes from
`ImagePositionPatient` projected on the slice normal, DICOM PS3.3
C.7.6.2.1.1. `SpacingBetweenSlices`, `SliceThickness`, `SliceLocation`,
`InstanceNumber` and the gantry tilt tag are not read anywhere in the crate.
```

```text
Surviving slices sort by `position_vector().dot(slice_normal())`. The normal
is the row cosine crossed with the column cosine. The direction matrix is
those two validated cosines and that normal, so spacing index 0 steps along
the row and index 1 along the column, which is PS3.3 C.7.6.2.1.1.
```

`docs/lld/feature-availability.md`, line 34, the F-056 contract this story
builds on:

```text
| `RenderGraph::show_fusion` | F-056 in `ocelli-render` | Two volumes that share a frame of reference. Tier A and tier B draw them when a preserving float sample format and the `Rgba16Float` window target can be bound. Otherwise the bind returns `FusionError::Unavailable` and writes no CPU image. Tier C returns `FusionError::TierCUnavailable` before a sample is read and writes no CPU image |
```

`docs/sprints/CURRENT_SPRINT.md`, lines 59 to 61, the defect class, the two
sentences that name this story:

```text
F-203's MPR, F-253's slabs and F-254's fusion resample a source volume, and the quietly wrong case is sampling it in voxel index order while calling the result patient space, which shows a shifted or sheared copy of the anatomy. F-252's linked cursor and F-254's fused overlay build positions from projected IPP and direction cosines, and the quietly wrong cases are scaling the column direction with PixelSpacing[1] instead of PixelSpacing[0], which stretches positions along the column direction by the ratio of the two spacings on non-square pixels, and is invisible on square ones, and taking slice spacing from a SpacingBetweenSlices tag instead of from consecutive projected IPPs, which misplaces every slice when frames overlap or gap.
```

DICOM PS3.3 C.7.6.2 (Image Plane module) and C.7.6.2.1.1 (Image Position and
Image Orientation) are the sections the fixture's hand computations cite.
The tree's transcription of them is `docs/lld/volumes.md` quoted above and
the construct fixture at `crates/ocelli-volume/tests/construct.rs:80-126`,
whose comment states the spacing order as "Row spacing 0.5 multiplies the
column cosine. Column spacing 1.0 multiplies the row cosine."
(`construct.rs:83-84`). The window arithmetic the fixture uses is PS3.3
C.11.2.1.2 LINEAR, transcribed in `docs/hld/15-lut-chain.md` section 18.2.

F-203's design, `.claude/plans/F-203-design.md`, is normative for this story
where it is cited below by plan line. The route this story extends, the
`mpr.rs` module it adds, the named-plane resolver, the volume assembly and
cache machinery, and the pass 1 and pass 2 rulings are F-203's, and this plan
builds on them and picks none of them differently.

## What the specification does not cover

The HLD names the blend modes (section 7, quoted above) and the volume
representation (section 19, quoted above), but it does not name fusion, a
fused plane, per-volume opacity or a PET-CT workflow anywhere. Grep for
"fusion" over `docs/hld/*.md` returns no row. The Appendix B blend-modes row
is the only normative hook, and D-11 re-pins its reference version to
cornerstone3D 5.8.2. Decisions this plan therefore makes that the HLD does
not make for it:

- The fused output is a plane, not a viewport volume composite. The HLD's
  blend-mode sentence is about shader variants for a renderer the showcase
  local route does not use, so the plane form is a scope choice, justified in
  Scope.
- Which volume is back and which is front, the default opacities, the
  colormap repertoire and the byte rule for the fused reply. None are stated
  anywhere in the HLD.
- The refusal repertoire for a two-series request (frame-of-reference
  mismatch, unmatchable grids, oblique fusion, overlay assembly failure) and
  what the cell keeps on each. The HLD is silent on all of them.
- The colormap table for PET. The tree holds exactly two colour presets,
  `Grey` and `Stops` (`crates/ocelli-render/src/colour.rs:39-45`), and
  neither reads as a PET map. This plan adds one transcribed table and names
  its source.
- The PET stored-value path. HLD 15's sentence quoted above puts SUV outside
  the LUT chain, and this plan keeps it outside the whole story: the fusion
  composites the stored values the chains already window, and SUV readout
  stays where it is today (`examples/folder-viewer/src/use.html:871` names
  `suv_bw`, `suv_lbm` and `suv_bsa` as geometry-side statistics). Not
  stated anywhere in the HLD is whether a fused view should display SUV, and
  this plan does not add it.

Every one of these is a draft decision for the design review to confirm, and
none of them invents a numeric rule that an HLD section already answers.

## Problem and reproducer

F-056 built fusion for the library and its review fixtures
(`crates/ocelli-render/tests/fusion.rs`, `crates/ocelli-volume/tests/fusion.rs`)
but the showcase has no fused view. The More matrix records the gap
(`examples/folder-viewer/src/more.html:168`): the row "PET/CT and
multi-volume fusion" carries viewer state "Not yet" with the note "No
paired-volume workflow" and delivery "S49: F-254". The backlog row is
`docs/sprints/BACKLOG.md:442`, and the allocation note reads "F-203 fusion
remainder. It does not create cross-frame registration, which remains
F-179/F-180."

Reproducer at source tree `4a3c0132b8040f5393b038366b7202404d5a2bd9`: open
the folder viewer on a folder holding a CT series and a PET series that share
a Frame of Reference UID. There is no control that draws one over the other,
and no route that produces a fused image. F-203's `/mpr` route, once landed,
draws one volume's plane. Nothing samples a second volume in that plane's
patient space.

Absent behaviour this story adds, stated as the observation a reviewer makes:

1. A fused cell draws the base series' named plane with the overlay series
   composited over it at per-volume opacities and colormaps.
2. Two series fuse only when they share a Frame of Reference UID. A request
   whose two series carry different UIDs refuses by name and keeps the
   current view. There is no registration, no cross-frame registration, and
   none is attempted, per the allocation note.
3. The fused pixel at a named patient point has the value a hand computation
   predicts from PS3.3 C.7.6.2.1.1 geometry, not the value the overlay
   volume holds at the base volume's voxel index.

Why this is a story and not library work: the library providers exist and are
tested. What is missing is the route, the two-volume assembly on the
showcase's local path, the patient-space sampling of the second volume, the
controls and the evidence that the fused answer is in the patient, which is
the sprint's defect class.

## Scope, API and compatibility

This story builds on F-203's route decision and does not pick a different
one. F-203 puts MPR plane production on the local native server as a new
route beside the data routes in `examples/folder-viewer/src/serve.rs`
(`.claude/plans/F-203-design.md:198-202`, route table at
`serve.rs:593-668`), with a new viewer module `examples/folder-viewer/src/mpr.rs`
planned by F-203 (`.claude/plans/F-203-design.md:210-214`), volume assembly
through `group_volumes` (`crates/ocelli-volume/src/lib.rs:148-164`) and
`Volume::construct` (`lib.rs:605`), a `VolumeCache` in the viewer state
(`lib.rs:1113-1146`, `VolumeKey` at `lib.rs:1104-1107`), and single-flight
construction inside one `acquire_round` permit
(`.claude/plans/F-203-design.md:247-259`). F-203 also fixes the named-plane
rule that a named plane is built with `Volume::reslice` and an exact index
flip, never through `reslice_oblique`
(`.claude/plans/F-203-design.md:888-899`). All of that machinery is reused
unchanged. What this story adds is the second volume and the composite.

In scope, local route end to end:

- A new `POST /fusion` route beside `/mpr` in the same route table. The
  request carries the page token, the base id set and the overlay id set
  (file ids as `POST /file` hands them to the page, `serve.rs:2587`, defined
  `held.rs:1582`), the named plane and still index of the base volume
  (acquired, axial, sagittal or coronal, the same resolver F-203's
  `named_plane` implements), the per-volume window selections and invert
  flags the preview route already carries, the per-volume opacities, and a
  per-volume colormap name.
- A new viewer module `examples/folder-viewer/src/fusion.rs` beside F-203's
  `mpr.rs`, declared in `examples/folder-viewer/src/lib.rs` the way
  F-203 declares `mpr.rs`. It hosts the fused-plane builder, the reply
  post-pass and the fused-cell pointer provider. The route handler lives in
  `serve.rs` beside the other route handlers.
- The fused-plane builder, per output pixel:
  - The base sample comes from `Volume::reslice`
    (`crates/ocelli-volume/src/ortho.rs:120`) on the same `OrthoPlane` the
    plane was built from. Reslice passes integer indices straight through
    `voxel_of` to `sample_at` (`.claude/plans/F-203-design.md:437-439`,
    `ortho.rs:356-364`), so the base is never resampled in floating point on
    its own plane.
  - The plane geometry comes from `plane_from_ortho`
    (`crates/ocelli-volume/src/fusion.rs:41`), whose doc fixes the pixel
    map: "Output pixel `(i, j)` is `origin + i * column_mm * row_dir + j *
    row_mm * column_dir`" (`fusion.rs:14-16`). The patient point of each
    output pixel comes from `world_on_plane` (`fusion.rs:99`), whose f64
    conversion of the u32 index is exact (`fusion.rs:109-114`).
  - The overlay sample at that patient point comes from
    `Volume::sample_world` (`ortho.rs:96-113`), the inverse of
    `voxel_world` (`ortho.rs:88-95`), through the crate's one trilinear
    `sample_at` (`ortho.rs:235-280`), which checks `self.present.test(iz)`
    (`ortho.rs:270-272`) and returns `PlaneSample::Absent`, never a stored
    zero, for a corner that has not landed (`ortho.rs:61-66`).
  - Each present sample goes through `colour_after_voi`
    (`crates/ocelli-render/src/fusion.rs:118-152`), the F-056 function that
    maps the stored sample through the volume's own `LutChain` and then
    reads a supplied colormap table at the display index, "not at the
    stored sample" (`fusion.rs:111-113`, read at `fusion.rs:144-150`), with
    an omitted table repeating "the display value on every channel"
    (`fusion.rs:111-112`). The chain is the one the preview builds
    (`preview.rs:1749`), one per volume.
  - The two colours composite through `composite_sample`
    (`fusion.rs:94-108`), whose doc states the rule: "Absence is not stored
    zero. The present volume is drawn on its own. Both absent yields
    [`None`]" (`fusion.rs:92-93`). The front-over-back form is `composite`
    (`fusion.rs:82-91`): `out = pet * opacity_pet + ct * opacity_ct * (1 -
    opacity_pet)`, with the request's `volume_a` the back and `volume_b` the
    front (`fusion.rs:26`).
  - The fused reply byte per channel comes from the CPU raster's existing
    colour byte rule `rgb_bytes` and `byte_from_channel`
    (`crates/ocelli-render/src/cpu.rs:1437-1443` and `cpu.rs:1556-1568`),
    "The byte step both colour entries share" (`cpu.rs:1437`), which rounds
    ties to even. Both are private to `cpu.rs` today, so `cpu.rs` joins the
    write set for a `pub(crate)` visibility widening of `byte_from_channel`
    only. No second rounding rule is created.
- The reply carries the fused RGB bytes, three per pixel, with width, height,
  `column_mm` and `row_mm` from the `FusionPlane` fields
  (`fusion.rs:18-38`), the per-volume window facts, and the count of absent
  overlay samples and absent base samples. The page paints it through the
  existing three-channel path: `fillGreyImage` writes RGB bytes when
  `channels === 3` (`page.html:7238-7245`) and `paintGrey`
  (`page.html:7302`) commits them. The reply declares its channels the way
  the colour preview does, `X-Ocelli-Channels: 3`
  (`tools/bench/subjects.json:233`).
- Both volumes are assembled by F-203's machinery, cached under F-203's
  cache keys, and constructed single-flight inside one `acquire_round`
  permit. A fusion request reuses cached volumes when the id sets match and
  assembles them when they do not.
- Page controls per fused cell: the fusion toggle naming the overlay series,
  the base and overlay opacity controls, the overlay colormap selector, and
  the per-volume window controls the cell already has. Fused requests ride
  the page's one batched preview request per animation frame
  (`page.html:9404-9410`, "One batched preview request per animation frame,
  S9"). The fused cell's pointer readout names the patient point under the
  pointer and both volumes' stored samples there, computed by the module's
  pointer provider from `world_on_plane` and `sample_world`.
- Colormap repertoire: `grey`, `stops` and `hot-iron`. The first two are the
  existing presets (`crates/ocelli-render/src/colour.rs:39-45`). `hot-iron`
  is a new 256-entry table transcribed from cornerstone3D 5.8.2's
  `hotIron` colormap
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/constants/cpuColormaps.js:2-263`,
  first entry `[0, 0, 0, 255]` at line 3, last entry
  `[255, 255, 255, 255]` at line 261), held as a Rust table in the new
  module and supplied to `colour_after_voi` as the 256-entry slice
  `FusionRequest.colormap_a` and `colormap_b` accept
  (`crates/ocelli-render/src/fusion.rs:46-49`). Transcribing the table is
  data, not arithmetic, and its bytes are pinned by a test.

Refusal policy, each by name, each keeping the cell's current view:

- Different Frame of Reference UID between the two volumes. The refusal names
  both UIDs. This mirrors the library's `FusionError::FrameMismatch`
  (`crates/ocelli-render/src/fusion.rs:61`) and its refusal order, which
  the library test pins as before the opacity check
  (`crates/ocelli-render/tests/fusion.rs:202`). No registration is attempted
  and none exists in the tree.
- Oblique plane requested for a fused cell. F-203's `oblique_plane` builds a
  plane whose sampler is `reslice_oblique`, and `plane_from_ortho` covers
  `OrthoPlane` only (`crates/ocelli-volume/src/fusion.rs:41`). Fusing on an
  oblique plane is refused by name in this story and named as a limit in the
  user documentation.
- A repeated id inside one id set refuses by name before any decode,
  following F-203's repeated-id rule
  (`.claude/plans/F-203-design.md:889-893`).
- An overlay series that fails assembly, exceeds the volume budget, or loses
  a held id refuses by name and keeps the last fused frame, reusing F-203's
  assembly refusals (modality disagreement, Modality LUT Sequence, byte
  budget) unchanged (`.claude/plans/F-203-design.md:231-247`).
- A fused cell refuses the per-frame tools the way F-203's MPR cell refuses
  them, by name, each keeping the plane
  (`.claude/plans/F-203-design.md:423-427`).

Explicit non-goals:

- Cross-frame registration of any kind. It stays F-179 and F-180 per the
  allocation note (`docs/sprints/BACKLOG.md:442`).
- Fusion on the remote route. F-203 names remote MPR unavailable because
  `ocelli-wasm` exposes no volume or reslice surface
  (`.claude/plans/F-203-design.md:447-462`), and the same cut applies to
  fusion. A fused view of DICOMweb data refuses by name. This cut is held
  with F-203's Open question 1 for the operator
  (`.claude/plans/F-203-design.md:774-805`).
- Oblique fusion, for the reason above.
- PET SUV display and any radiopharmaceutical handling. HLD 15 puts SUV on a
  separate path and this story does not open it.
- Volume rendering, slabs and linked cursor. They stay F-255, F-256, F-253
  and F-252.
- A separate demo page. Refused by the operator's one-viewer ruling, as in
  F-203 (`.claude/plans/F-203-design.md:631-633`).

Compatibility: existing S46 to S48 viewer workflows remain reachable and
unchanged. The stack route, window presets, links, marks and conformance
controls are not modified. The preview decode path is reused, not changed. A
series that refuses fusion keeps its stack or plane view. The per-frame tools
keep their stack behaviour everywhere.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `POST /fusion` route, `serve.rs` beside `/mpr` | New `examples/folder-viewer/src/fusion.rs` builder over `Volume::reslice` (`ortho.rs:120`), `plane_from_ortho` and `world_on_plane` (`ocelli-volume/src/fusion.rs:41,99`), `sample_world` (`ortho.rs:96-113`), `colour_after_voi` and `composite_sample` (`ocelli-render/src/fusion.rs:118,94`) | Base volume defines the output grid. Overlay is sampled at patient points. Opacities and colormaps are per volume. Frame UID equality is refused before opacity, mirroring `fusion.rs:61` and `tests/fusion.rs:202` | Fused RGB reply, three bytes per pixel, plane facts, absent counts, refusal by name |
| Volume assembly for both series | F-203's assembly and cache machinery: `group_volumes` (`lib.rs:148-164`), `Volume::construct` (`lib.rs:605`), `VolumeCache` (`lib.rs:1113-1146`), single-flight inside one `acquire_round` permit | Reused unchanged. The fusion request owns no assembly logic of its own | Cached volumes per F-203's key, refusals named as F-203 defines them |
| Fused cell paint, `page.html` | Existing `fillGreyImage` channels-3 path (`page.html:7238-7245`) and `paintGrey` (`page.html:7302`) | The page never computes a pixel. Requests ride one batched preview request per animation frame (`page.html:9404-9410`) | The fused image and no other change to the canvas |
| Fused cell pointer readout, `page.html` | New pointer provider in the fusion module over `world_on_plane` and `sample_world` | One provider for both volumes' stored values and the patient point | Patient point plus base and overlay stored samples at that point |
| Colormap selector, `page.html` | Named tables resolved in Rust: `Grey` and `Stops` presets (`colour.rs:39-45`) and the transcribed `hot-iron` table (`cpuColormaps.js:2-263`) | Table read at the display index by `colour_after_voi` (`fusion.rs:111-113`, `fusion.rs:144-150`), never at the stored sample | Fused colour per pixel |
| More matrix row and permanent workflow test | The reachable fused workflow in the single viewer (`more.html:168`) | Qualified status and reproducible evidence, as the intake draft requires | Matrix row updated from "Not yet" |

Unchanged consumers affected by shared providers: the stack and `/mpr` routes
share `preview.rs`'s decode and chain machinery with the fusion route, and
`cpu.rs`'s `byte_from_channel` gains visibility without behaviour change, so
the colour raster's output is unchanged. The owner of units is the fusion
module: millimetres in `FusionPlane`, stored sample units per volume as the
chains define them, display bytes as `byte_from_channel` defines them.
Selection and state transitions stay page-owned as today.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Cell in stack or plane mode, fusion requested for a valid pair | `POST /fusion`, two id sets sharing a Frame of Reference UID | Fused frame committed at the requested plane, opacities and colormaps. The cell's mode records the overlay identity | Assembly or budget refusal names the cause and the cell keeps its previous image |
| Fused cell, control change (opacity, colormap, window, still index) | New `POST /fusion` with the same id sets and changed parameters | New fused frame. A changed parameter is a new request, and the reply replaces the image only on success | A refused control change keeps the last fused frame and the last control values |
| Fused cell, mode change to stack or another plane while a request is pending | Page generation advances | The pending reply is discarded by generation, the same rule F-203's cells use | No stale reply paints over the new mode |
| Fused cell, `/forget` of a base or overlay id, or page repost on 410 | Id set no longer held | Refusal names the gone ids, the cell keeps the last fused frame, the page reposts once as it does for `/preview` and F-203's route does | No volume entry remains for ids that no longer exist, per F-203's re-check before insert |
| Repeated identical `POST /fusion` | Same id sets and parameters | The fused bytes are recomputed and are identical. The server route is stateless between requests except the volume cache, unlike the library `FusionLedger`, whose settled request "does not call it and does not allocate" (`fusion.rs:158-160`) | No duplicate volume construction, by F-203's single-flight |

Invariants that span consumers:

- The overlay is sampled only at patient points derived from the base
  volume's plane geometry. No consumer of the fused reply may index the
  overlay by the base's voxel indices.
- Absence is never a stored zero, on either volume, in the plane or the
  pointer provider (`ortho.rs:61-66`, `fusion.rs:92-93`).
- A refusal never replaces the last usable image, configuration or selection.
- Pixel arithmetic exists once, in Rust. The page computes no colour, no
  position and no spacing.

For the stateless parts of this story (the per-pixel composite itself), the
state table reduces to the route-level rows above, because the composite owns
no state between requests.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| The two assembled volumes | F-203's single-flight construction in the viewer state, one `acquire_round` permit per key | F-203's cache key over the sorted id set and page token, not a reused address | `VolumeCache::insert` after the id re-check | Over-budget or failed assembly refuses by name. A `/forget` during construction drops the entry, per F-203's re-check before insert |
| The fused reply bytes | The fusion module's builder, one allocation per accepted request, outside any render loop | The request's id sets, plane, opacities and colormaps | The route reply completes. The visible commit is the page's `paintGrey` putImageData (`page.html:7302`) | A failure before the reply leaves the previous image on the canvas. An identical repeated request recomputes and produces identical bytes |
| The colormap table | The module's static transcribed table | The table's 256 entries, pinned by test | Read-only, loaded with the module | No failure path. A wrong byte is a fixture defect, caught by the table pin |
| The cell's fused mode | The page control | The cell's mode plus the overlay series identity, with a generation for pending requests | The accepted reply's paint | Mode change discards the pending reply by generation and restores the previous mode's image |

Browser or device setters: none. This story sets no device, canvas or context
state. The canvas context is the existing 2d context the paint path already
holds. Test failure after staging and before publication: the route test
injects a refusal after assembly and before the reply (a gone id re-check)
and then retries, matching the intake draft's requirement.

For the cached or settled output: the fused reply is valid while the two id
sets are held, the plane, opacities, colormaps and window selections are
unchanged, and the volumes' assembly inputs are unchanged. The route
revalidates id ownership before any reuse of a cached volume. A refused
request must not replace the last fused frame, and the valid fused frame,
incompatible request, then valid retry sequence is an acceptance row (AC10),
both before and after settlement of the pending request.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A fused request whose two series carry different Frame of Reference UIDs refuses by name, naming both UIDs, and the cell keeps its current view | Route test over real DICOM bytes with two synthetic series whose UIDs differ | Fusing anyway by index alignment, or registering the volumes, the defect the allocation note excludes | implementation, route test |
| AC2 | The fused axial reply for the fixture pair carries the four hand-computed fused bytes of the fixture table (0, 64, 255, 255 at pixels (0,0), (1,0), (0,1), (1,1)) | Route test over real DICOM bytes, fixture table in Tests | Any geometry that produces a different byte at a named patient point, including drawing the overlay in the base's index space | implementation, route test |
| AC3 | The overlay's stored sample at each named patient point is the hand-computed trilinear value (30, 35, 40, 45), from `sample_world` in the overlay's own grid | Crate fixture test on the two volumes, `Volume::sample_world` at the four `world_on_plane` points | Sampling the overlay at the base's voxel index, which reads 60 and 80 at two of the four points | implementation, crate fixture |
| AC4 | The fused plane scales the column direction with the base's row spacing and the row direction with the base's column spacing, pinned on the non-square fixture (row 0.5, column 1.0) | Crate fixture: pixel (0,1) lands at patient (0, 0.5, 2) and reads overlay sample 40 | Scaling the column direction with the wrong PixelSpacing entry, which reads 50, invisible on square pixels | implementation, crate fixture |
| AC5 | Overlay slice positions come from consecutive projected IPPs. The fixture files carry a SpacingBetweenSlices tag of 5.0 against a true IPP gap of 4, and the fused sample at (0,0) stays 30 | Crate and route fixture with the decoy tag present | Taking slice spacing from the tag, which would read 26 | implementation, crate fixture |
| AC6 | A fused plane past the overlay's extent draws the base alone and names the absent count. Fixture: base slice at z = 10, overlay extent ends at z = 8, all four overlay samples Absent, fused byte 191 | Route fixture asserting the bytes and the named absent count of 4 | Storing zero for an absent overlay sample, which would darken the base where nothing was sampled | implementation, route test |
| AC7 | Opacity controls act on the named volume. Opacity 0 draws the base alone, opacity 1 draws the overlay front, and the intermediate value matches `composite` (`fusion.rs:82-91`) | Crate tests already pin the composite (`ocelli-render/tests/fusion.rs:58-80`). The route row pins a fused byte at opacity 0.25. The browser row asserts a slider step repaints | Applying the opacity to the wrong volume, the front-over-back swap | implementation and integrated browser |
| AC8 | The colormap is read at the display index after the window. The fixture's PET display 255 reads hot-iron entry 255 (`cpuColormaps.js:261`), display 0 reads entry 0 (line 3), and the grey base repeats its display value on every channel | Crate fixture on `colour_after_voi` with the transcribed table, plus the table pin test | Addressing the colormap at the stored sample instead of the display index | implementation, crate fixture |
| AC9 | Each volume windows through its own `LutChain` built by the preview machinery (`preview.rs:1749`), and no SUV or radiopharmaceutical path joins the chain | Route test with different windows on the two volumes, fused bytes per the fixture table | A second window formula, or folding SUV into the chain against HLD 15's sentence | implementation, route test |
| AC10 | Refusal, recovery and no-op: a refused fusion keeps the last fused frame, a valid retry after the refusal commits, and an identical repeated request produces identical bytes | Route and browser case with refusal then retry then repeat, before and after a pending request settles | A refusal replacing the image, a stale pending reply painting over the retry, or nondeterministic repeat bytes | implementation and integrated browser |
| AC11 | Lifecycle: `/forget` of either series, a page repost on 410, a source or mode change while pending, each discards the stale reply and preserves the usable view | Browser case sections in the `fusion.mjs` lifecycle block, following the browser test pattern of `examples/folder-viewer/tests/browser/window.mjs` | A settled cache or late reply bypassing generation validation | integrated browser |
| AC12 | The fused cell's pointer readout names the patient point and both volumes' stored samples there. Fixture: pointer at output pixel (1,0) reads patient (1.0, 0.0, 2.0), base stored 1, overlay stored 35 | Browser case with the hand-computed readout row | A readout that reports the base's index as the overlay's position, or either volume's value at the wrong point | implementation and integrated browser |
| AC13 | Oblique fusion refuses by name and the cell keeps its plane | Route test asserting the named refusal for an oblique plane request | A quietly produced oblique fusion through `reslice_oblique`, or a generic error with no name | implementation, route test |
| AC14 | Existing S46 to S48 workflows still pass on the stacked tree, and the colour raster's bytes are unchanged by the `byte_from_channel` visibility widening | The existing permanent suites, including the colour browser cases | A shared-path change that breaks another source or viewport kind | integration |
| AC15 | The More row names the fused workflow, its limits (no registration, no oblique fusion, no SUV display, local route only) and its evidence, and use.html documents the fused cell | Single-viewer feature inventory against `more.html:168` and the use.html volume section | Library-only status passed off as viewer availability | integration |
| AC16 | The two registered bench subjects produce measured rows for the fused first frame and an opacity step, in the end-of-sprint batch on a host whose load permits them, or an open-evidence record naming the host requirement | `tools/bench/subjects.json` rows with runners, run per the verification section | A debug timing, an unrun measurement claimed green, or a measurement passed on a busy machine | external, end-of-sprint batch |

## Approach

The smallest implementation in terms of the transcribed source, in order:

1. Write the crate fixture tests first against the existing providers:
   the two synthetic volumes of the fixture table, `plane_from_ortho`,
   `world_on_plane`, `sample_world`, `colour_after_voi` and
   `composite_sample`, asserting the hand-computed stored samples, fused
   colours and bytes. If any hand-computed row fails, the defect is in the
   plan or the crates, and the plan stops for review before any viewer code.
   The existing library tests
   (`crates/ocelli-volume/tests/fusion.rs`,
   `crates/ocelli-render/tests/fusion.rs`) already pin the plane map, the
   composite, the colormap addressing and the refusal order, so the new
   fixture adds only the two-volume geometry on different grids.
2. Implement the fused-plane builder, the reply post-pass and the pointer
   provider in the new `examples/folder-viewer/src/fusion.rs`, each with its
   fixture, after F-203's `mpr.rs` exists to share the conversion and
   post-pass patterns.
3. Add the `POST /fusion` route to `serve.rs` with the refusal repertoire and
   the single-flight reuse of F-203's assembly machinery.
4. Widen `byte_from_channel` in `crates/ocelli-render/src/cpu.rs:1556` to
   `pub(crate)` with no behaviour change.
5. Add the per-cell page controls and the fused paint wiring in
   `page.html` through the existing channels-3 path.
6. Add the browser case `examples/folder-viewer/tests/browser/fusion.mjs`
   with its refusal, lifecycle, readout and control sections.
7. Register the two bench subjects in `tools/bench/subjects.json` with their
   runners, before any timing claim, following F-203's step 6 pattern
   (`.claude/plans/F-203-design.md:588-599`): `viewer.fusion_first_frame`
   and `viewer.fusion_opacity_step`, `unit` milliseconds, dimensions
   `["host", "profile", "series"]`, `tiers` `["C"]` because the route is
   CPU on every tier and the answer is identical, `subject_story` `F-254`,
   `feeds` `["F-254"]`, clock `performance.now()` in the page, start event
   the `/fusion` request issue, end event the reply's `paintGrey` commit,
   release build required, no threshold.
8. Update `more.html`, `use.html`, `docs/lld/volumes.md` (the fused view
   joins the volume features) and `docs/lld/benchmarks.md`.

Rejected alternatives:

- Producing the fused image through the library's GPU path,
  `RenderGraph::show_fusion` (`crates/ocelli-render/src/graph.rs:5015`). The
  showcase's local route draws server-produced bytes on every tier and binds
  no GPU device for them, so using the GPU path would need volumes in the
  browser, new wasm exports for volume assembly and sampling, wasm growth
  against the size budget, and a second rendering route beside the one the
  server owns. The same rejection F-203 records for browser-side volume
  assembly (`.claude/plans/F-203-design.md:616-620`).
- A page-side composite over two grey plane replies. This would re-implement
  `composite_sample` and the colormap addressing in JavaScript, which the
  pixel-arithmetic rule forbids.
- Sampling the base volume with `sample_world` like the overlay. Rejected
  because the base's own plane points recompute its indices in floating
  point, the exact failure F-203 documents for `fill_oblique`
  (`.claude/plans/F-203-design.md:303-310`), where `3 * 1.6` becomes
  `4.800000000000001` and a far edge past `dims` reads `Absent`. The base
  stays on `Volume::reslice`'s exact integer path and the overlay, whose
  indices are genuinely fractional, takes the trilinear path.
- A new `FusionError`-like enum for the route. The route reuses the library
  error names for the shared refusals and adds only viewer-side refusals
  beside the route, as F-203 did for `VolumeOverBudget`
  (`.claude/plans/F-203-design.md:247-251`).
- Adding `PresetId::HotIron` to `ocelli-render`. Rejected because the preset
  table machinery and its snapshot and presentation tests exist for the
  viewport presentation path, and the fusion route needs a 256-entry `Rgb`
  slice, which a module-local transcribed table provides without touching
  the shared crate.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:442`: F-203 and F-056.
Status at planning: F-056 is done (`BACKLOG.md:209`), F-203 is pending in
S49 (`BACKLOG.md:430`). F-203 must be done before this story's consumer
starts, as `/start-feature` requires. A source review or partial checkpoint
does not satisfy that precondition. The fused route compiles against
F-203's `mpr.rs` module, conversion and cache machinery, so there is no
order in which this story lands first without inventing them.

Source-level dependencies: the route reuses the preview decode machinery and
chain construction in `examples/folder-viewer/src/preview.rs` (`preview.rs:1749`),
the volume assembly and sampling in `crates/ocelli-volume`
(`lib.rs:148-164,605`, `ortho.rs:96-120`, `fusion.rs:41,99`), the fusion
composite and byte rules in `crates/ocelli-render`
(`src/fusion.rs:82-152`, `src/cpu.rs:1437-1443,1556-1568`), and
`ocelli-pixel`'s `Rgb` and plane types through them.
`ocelli-volume` joins `examples/folder-viewer/Cargo.toml` in F-203, which
this story depends on and does not repeat. `ocelli-render` is already a
dependency (`examples/folder-viewer/Cargo.toml:23`).

Files that cannot have concurrent writers:

- `serve.rs` (the route, its refusals, the single-flight reuse)
- the new `examples/folder-viewer/src/fusion.rs` (builder, post-pass,
  pointer provider, colormap table)
- the new `examples/folder-viewer/src/mpr.rs` (F-203's, only in that
  F-203 owns its content, this story only reads its patterns)
- `crates/ocelli-render/src/cpu.rs` (the `pub(crate)` widening)
- `examples/folder-viewer/src/lib.rs` (the module declaration)
- `page.html` (controls and paint wiring)
- `more.html`, `use.html`, `tools/bench/subjects.json`,
  `docs/lld/volumes.md`, `docs/lld/benchmarks.md`
- the new crate test file, the new route test file and the new browser case

F-202, F-245 and F-247 all touch `page.html` and `serve.rs` in this sprint,
so the implementation order and the shared-page rule of the sprint plan
apply. No ledger, shader or GPU resource is written by this story. No
browser or GPU exclusive slot is needed, because the showcase path is CPU on
every tier.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check` and
`bin/ocelli.sh test` for `ocelli-folder-viewer`, whose new route test file
covers the fusion route, and
`node examples/folder-viewer/tests/browser/fusion.mjs` for the viewer. The
library crates are changed only by the `pub(crate)` widening in
`ocelli-render`, so `bin/ocelli.sh check -p ocelli-render` covers that one
line and no library test changes.

Final required profile: the sprint gate set on the final staged integration
tree, per `.claude/WORKFLOW.md`. Record exact source, selected tests, direct
exit codes and observations.

Evidence reuse: the fixture table in Tests is the permanent hand-computed
record, following the header style of
`examples/folder-viewer/tests/browser/window.mjs:1-20`, which F-203 cites
for the same pattern (`.claude/plans/F-203-design.md:647-649`). The library
rows reused are the existing pinned tests:
`crates/ocelli-volume/tests/fusion.rs:24-123` for the plane map and patient
points, `crates/ocelli-render/tests/fusion.rs:58-152` for the composite and
colormap addressing, and `crates/ocelli-render/tests/fusion.rs:178-360` for
the refusal order. The LUT rows are HLD 15 section 18.3's four reference
rows. Nothing here re-derives what those rows already pin.

Performance: two new subjects registered per Approach step 7, measured in
the end-of-sprint batch with no threshold, because a new axis needs its
instrument before any claim. Both record the host and profile dimensions.
A measurement needing an idle host or the F-216 host class is recorded as
open evidence and is never passed on a busy machine, matching
`docs/sprints/CURRENT_SPRINT.md:65`. The stack route's hot path is
unchanged, so the existing viewer subjects
(`tools/bench/subjects.json:164,176,188,200,212`) are re-run only if the
shared decode path changes.

What invalidates evidence: any later change to the reply fields, the fixture
values, the transcribed colormap bytes, the control vocabulary or the volume
assembly inputs.

## Boundary and tier

- wasm-bindgen: not touched. The local route needs no new export, and the
  remote route is out of scope.
- Pixels across the boundary: no. The server returns final fused RGB bytes,
  the page paints them through the existing ImageData path.
- Render-loop allocation: none. Fused requests ride the page's one batched
  preview request per animation frame (`page.html:9404-9410`), and the
  reply is one allocation server-side outside any render loop.
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): local fusion available, the same answer as the other
  tiers, because the fused plane is produced server-side in Rust with no GPU
  and no wasm surface involved. Remote fusion refused by name.
- Tier B (WebGL2): local fusion available, the same answer, for the same
  reason. Remote fusion refused by name.
- Tier C (CPU): local fusion available, the same answer, for the same
  reason. Remote fusion refused by name.
- Library note, not a showcase row: `RenderGraph::show_fusion` refuses tier
  C before a sample is read and writes no CPU image
  (`docs/lld/feature-availability.md:34`), and `use.html:957` states the
  same for the library paths. The showcase route calls
  `RenderGraph::show_fusion` on no tier. It calls the F-056 CPU functions
  `colour_after_voi` and `composite_sample`, which have no tier parameter
  and no tier refusal (`crates/ocelli-render/src/fusion.rs:82-152`). The
  showcase's tier answer therefore rests on the provider it actually uses,
  the same structure F-203 uses for MPR
  (`.claude/plans/F-203-design.md:690-707`). The apparent conflict with the
  intake draft's tier C row and with `use.html:957` is Open question 1.
- Tier C does not lose fusion because fusion here is not a GPU feature
  degraded to CPU. It is a server composite whose provider never consults
  the tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | The hand-computed fused output at named patient points, the wrong-case values, the absent row and the decoy tag row, per the table below. Every pixel or geometry arithmetic row is here. Cites DICOM PS3.3 C.7.6.2.1.1 for the IPP and spacing map and C.11.2.1.2 for the LINEAR windows, per HLD 27.2 R3 | New crate fixture test beside `crates/ocelli-volume/tests/fusion.rs`, plus the route test over real DICOM bytes |
| route | Refusals by name, refusal order, preservation, repeat bytes, the absent count, the oblique refusal | New route test file in `examples/folder-viewer/tests/` |
| browser | The fused workflow end to end: controls, readout, refusals, lifecycle | New `examples/folder-viewer/tests/browser/fusion.mjs` |
| library, existing | Plane map, composite, colormap addressing, refusal order, ledger no-op | `crates/ocelli-volume/tests/fusion.rs`, `crates/ocelli-render/tests/fusion.rs`, reused unchanged |
| bench | The fused first frame and opacity step timings | `tools/bench/subjects.json` rows per Approach step 7 |

The fixture, in full. Two synthetic series in frame of reference `1.2.3`,
built like `crates/ocelli-volume/tests/construct.rs:48-66`'s frame helper,
with real DICOM bytes for the route test.

- Base series, CT-like, unsigned 8-bit. Row cosine (1, 0, 0), column cosine
  (0, 1, 0). Six slices, IPPs (0, 0, 0) through (0, 0, 10) at a true gap of
  2, and a SpacingBetweenSlices tag of 5.0 as a decoy. PixelSpacing
  `0.5\1.0`, so `PixelSpacing::new(0.5, 1.0)` and the volume spacing is
  [1.0, 0.5, 2.0] by the construct rule (`construct.rs:83-84`). Dims
  2 x 2 x 6. Slice values: z = 2 carries (0,0)=1, (1,0)=1, (0,1)=3, (1,1)=4.
  Every other slice carries 5.
- Overlay series, PET-like, unsigned 8-bit. Same cosines, same frame of
  reference `1.2.3`. Three slices, IPPs (0, 0, 0), (0, 0, 4), (0, 0, 8), a
  true gap of 4, and a SpacingBetweenSlices tag of 5.0 as a decoy.
  PixelSpacing `1.0\2.0`, so the volume spacing is [2.0, 1.0, 4.0]. Dims
  2 x 2 x 3. Slice k = 0 carries (0,0)=10, (1,0)=20, (0,1)=30, (1,1)=40.
  Slice k = 1 carries 50, 60, 70, 80. Slice k = 2 carries 90, 100, 110, 120.

Fused plane: the base's axial slice index 1 (IPP z = 2). `plane_from_ortho`
gives origin (0, 0, 2), row direction (1, 0, 0) with column_mm 1.0, column
direction (0, 1, 0) with row_mm 0.5, width 2, height 2
(`ocelli-volume/src/fusion.rs:43-66`). The patient point of output pixel
(c, r) is (c * 1.0, r * 0.5, 2.0), by `world_on_plane` (`fusion.rs:99-108`)
whose u32 index conversion is exact (`fusion.rs:109-114`).

Hand-computed overlay stored samples at the four patient points, through
`sample_world` on the overlay's own grid:

| Output pixel | Patient point | Overlay index (i, j, k) | Overlay stored sample |
|--------------|---------------|-------------------------|-----------------------|
| (0, 0) | (0.0, 0.0, 2.0) | (0, 0, 0.5) | 0.5*10 + 0.5*50 = 30 |
| (1, 0) | (1.0, 0.0, 2.0) | (0.5, 0, 0.5) | 0.25*(10+20+50+60) = 35 |
| (0, 1) | (0.0, 0.5, 2.0) | (0, 0.5, 0.5) | 0.25*(10+30+50+70) = 40 |
| (1, 1) | (1.0, 0.5, 2.0) | (0.5, 0.5, 0.5) | 0.125*(10+20+30+40+50+60+70+80) = 45 |

Wrong cases, each hand-computed:

| Wrong implementation | What it reads | Correct value |
|----------------------|---------------|---------------|
| Overlay sampled at the base's voxel index (c, r, 1) | pixel (1,0) reads overlay (1, 0, 1) = 60, pixel (1,1) reads overlay (1, 1, 1) = 80 | 35 and 45 |
| Column direction scaled with the wrong PixelSpacing entry, row_mm 1.0 instead of 0.5 | pixel (0,1) lands at (0, 1.0, 2.0), overlay index j = 1.0, reads 0.5*(30+70) = 50 | 40 |
| Overlay slice positions from the SpacingBetweenSlices tag of 5.0 instead of the projected IPP gap of 4 | pixel (0,0) reads k = 0.4, 0.6*10 + 0.4*50 = 26 | 30 |

Hand-computed fused bytes. Base window centre 2 width 2 LINEAR, so c' = 1.5,
w' = 1.0, and stored 1 maps to 0 (x <= c' - w'/2 = 1.0) and stored 3, 4, 5
map to 255 (x > c' + w'/2 = 2.0). Overlay window centre 35 width 2 LINEAR,
so c' = 34.5, w' = 1.0, and stored 30 maps to 0 and stored 35, 40, 45 map to
255. Overlay colormap hot-iron, entry 0 = (0, 0, 0) and entry 255 =
(255, 255, 255) (`cpuColormaps.js:3,261`). Base colormap grey, which
`colour_after_voi` repeats on every channel (`fusion.rs:111-112`). Opacity
of the overlay 0.25, opacity of the base 1.0. Byte rule
`byte_from_channel` (`cpu.rs:1556-1568`).

| Output pixel | Overlay colour | Base colour | Fused channel value | Fused byte |
|--------------|----------------|-------------|---------------------|------------|
| (0, 0) | (0, 0, 0) | (0, 0, 0) | 0 | 0 |
| (1, 0) | (255, 255, 255) | (0, 0, 0) | 0.25*255 + 1.0*0*(1-0.25) = 63.75 | 64 |
| (0, 1) | (255, 255, 255) | (255, 255, 255) | 0.25*255 + 1.0*255*(1-0.25) = 255 | 255 |
| (1, 1) | (255, 255, 255) | (255, 255, 255) | 255 | 255 |

Absent row: the base's axial slice index 5 (IPP z = 10). The overlay's
index k is 2.5, whose k+1 corner is 3, past the overlay's dims[2] = 3, so
`container_at` returns None (`ortho.rs:287-288`) and all four overlay
samples are `Absent`. The base alone draws: stored 5 maps to 255, fused
value 0.75*255 = 191.25, fused byte 191. The reply names four absent overlay
samples.

Pointer readout row: pointer at output pixel (1, 0) reads patient point
(1.0, 0.0, 2.0), base stored sample 1, overlay stored sample 35.

## Parity surface covered

Rows from `docs/hld/B-parity-surface.md` that this story can establish:

- Blend modes, line 26, the Composite entry. The showcase fused view draws
  the composite blend for two volumes on a shared plane. What this story
  establishes is the composite observation on the showcase's local route,
  with hand-computed values, not a shader-variant parity claim against
  cornerstone's renderer. The observation is the fused pixel value at named
  patient points (AC2, AC3, AC4).
- Viewport types, line 24, the ORTHOGRAPHIC entry's multi-volume form:
  cornerstone's `VolumeViewport.setVolumes` accepts several volumes in one
  viewport and refuses a mix of Frame of Reference UIDs
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/BaseVolumeViewport.js:917-925`
  and `:1044-1055`). This story establishes the same refusal behaviour
  observable in the showcase (AC1), with the departure that Ocelli refuses
  by a named error the page presents, where cornerstone throws.

Rows this story does not establish: the other four blend modes, the
segmentation representations, the adapters, and the tool classes. The
colormap comparison against cornerstone's built-in tables is an external
observation this story does not claim, because no cornerstone-rendered
fused image is in the oracle surface for it.

## Deviations

None. A draft names a needed deviation under Open questions. This draft
names none, because the fused route needs no new tolerance, no new tier
answer beyond the library note above, and no HLD sentence answered
differently. The CPU composite on tier C is raised as Open question 1
because it diverges from a prior draft's tier row and from user-facing
library documentation, not because a deviation row is needed yet.

## LLD impact

- `docs/lld/volumes.md`: the fused view joins the volume features, and the
  `FusionPlane` providers gain their showcase consumer.
- `docs/lld/feature-availability.md`: the showcase fusion declaration for
  tiers A, B and C, per that file's rule that each feature story declares
  its own answer (`docs/lld/feature-availability.md:48-52`).
- `docs/lld/benchmarks.md`: the two new viewer subjects join the folder
  viewer list, the pattern F-203 uses
  (`.claude/plans/F-203-design.md:636-637`).

## User-facing documentation impact

- `examples/folder-viewer/src/more.html:168`: the row "PET/CT and
  multi-volume fusion" moves from "Not yet" to the fused workflow, naming
  the limits: no registration, shared frame of reference required, no
  oblique fusion, no SUV display, local route only.
- `examples/folder-viewer/src/use.html`: the volume section near line 931,
  which today ends "Reslicing, slab and fusion are on the
  [More](/more) page", gains the fused-cell description, and the tier C
  sentence at line 957, which today reads "Fusion, volume ray casting and
  the segmentation overlays return unavailable there before reading a
  sample", is updated to separate the library GPU paths from the showcase's
  server composite, per Open question 1.

## Open questions

1. Showcase fusion on tier C. The intake draft's boundary row said tier C
   reports fusion unavailable and never invents a CPU image, and
   `use.html:957` says the same for the library paths. This plan's route is
   a server-side Rust composite whose providers
   (`colour_after_voi`, `composite_sample`) have no tier refusal, so the
   showcase answer is available on all three tiers, the same structure
   F-203 used for MPR (`.claude/plans/F-203-design.md:690-707`). Affected
   ACs: the tier rows, AC15's documentation row, and the
   `feature-availability.md` declaration. Options: (a) confirm the plan's
   answer, available identically on every tier, with the library note kept,
   and update `use.html:957` to name the distinction. (b) refuse fusion on
   a tier C browser to mirror the library contract, which withholds a
   working path the server can produce and which the backlog's tier column
   "All" (`BACKLOG.md:442`) argues against. Decision owner: operator, at
   design review, consolidated with F-203's Open question 1 on the remote
   route cut, which this story inherits untouched. Consequence of deferral:
   the plan stays draft on the tier rows alone, and the user-facing
   documentation row cannot be written.
2. The `hot-iron` table's provenance and review. The table is transcribed
   from cornerstone3D 5.8.2's `cpuColormaps.js:2-263`. Affected ACs: AC8 and
   the table pin test. Options: (a) transcribe all 256 entries and pin them
   byte for byte. (b) start with the existing `Stops` preset only and defer
   hot-iron to a later story. Decision owner: design review. Consequence of
   deferral: the PET overlay reads as grey, which the More row's "PET/CT"
   wording oversells, but no acceptance row fails, since AC8's table rows
   are contingent on the table existing.
3. Whether the fused cell's pointer provider should also read the overlay's
   stored value through the plane provider F-203 builds, or as a separate
   provider in `fusion.rs`. Affected ACs: AC12. The plan proposes a separate
   provider in the fusion module, because the fused cell needs both volumes'
   samples at one point and F-203's provider reads one volume. Decision
   owner: design review. Consequence of deferral: AC12's shape changes, not
   its values.
