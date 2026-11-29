F-253 design review: 12 D defects, 10 S smells, 4 N nitpicks, 5 Q blocking questions.

Reviewed `.claude/plans/F-253-design.md` (614 lines, status draft) on branch
`sprint/s49` at HEAD 40cc0b87, source tree
`f61fce7eec91d5a9081399bcccacef17ce1c08b2`. Read only. Nothing in the
repository was edited.

Verdict: not ready to approve. The plan was written against F-203's
superseded native `/mpr` design. The operator's GPU route ruling
(`.claude/plans/F-203-design.md:1675-1727`) replaced that design with a
browser volume worker, and the delivered F-203 code follows the ruling. The
Scope, the Consumer map, the Ownership table, the route tests, Approach
steps 2 and 5 and Open question 1 all describe a route that does not exist.
The library pieces F-253 needs do exist: `slab_samples`, `show_slab` and the
four compiled blends. Five gaps sit between them and F-203's cell: a slab
frame built from F-203's plane geometry, a camera on the slab pass, a
slab-pass viewport row, a pre-allocation bound, and slab state in device-loss
recovery. The plan has to be rewritten around those five, not patched.

## Defects

### D1. The slab request rides a native route that F-203 removed

Plan lines 176-194, 272, 311, 403-416, 500, Approach step 2 (356-358).

Evidence: F-203's operator ruling says "This SUPERSEDES the native `/mpr`
route" (`.claude/plans/F-203-design.md:1681-1682`). It also says
"Everything that named the native process falls: the `/mpr` route, the
native `VolumeCache` and its config budget, the round permit, `/forget`
and the 410 repost" (`F-203-design.md:1720-1722`). The server has no MPR route
today. `grep -n '"/mpr' examples/folder-viewer/src/serve.rs` returns nothing,
and the route table is `fn route` at `serve.rs:602`, not "593-668" with an
F-203 entry. The volume is resident inside the volume worker's wasm instance
(`crates/ocelli-wasm/src/volume.rs:98`, `VOLUME_RESIDENCY_BYTES` 256 MiB). The
page reaches it through the message contract in
`examples/folder-viewer/src/volume-worker.js:16-37`: `stage`, `bytes`,
`construct`, `plane`, `window`, `resize`, `probe`, `release` and `status`.

Proposed amendment, replacing the first two Scope bullets: "The slab request
is a volume worker message over F-203's contract
(`volume-worker.js:16-37`). It carries the cell's generation, series and
viewport, F-203's plane mode and index, and this story's `thicknessMm` and
`blend`. The worker computes `Volume::slab_samples` on the resident volume
inside `crates/ocelli-wasm/src/volume.rs`. No server route, no `/forget`
form, no page token and no native volume cache is involved. F-203's
generation and residency-id discard (`F-203-design.md:1741-1743`) applies
unchanged." Remove `serve.rs` and `preview.rs` from the file-ownership list.
Retarget the "route" Tests row and AC6's "route-level assertion" at the
`volume.rs` host test module and the worker's facts reply.

### D2. Open question 1 is already answered, and its premises are false on this tree

Plan lines 111-124, 195-202, 364-375, 459-465, 562-593.

Evidence:
- The question is settled. "The operator ruled ... that the showcase
  presents GPU render-graph features through browser WebGPU via
  `ocelli-wasm`'s existing canvas `RenderGraph`, with new exports for the
  volume passes" (`F-203-design.md:1677-1680`). "The slab, fusion and
  segmentation passes are their own stories' exports on the same module"
  (`F-203-design.md:1725-1727`).
- "The showcase today has no GPU presentation surface" is false. The volume
  worker draws `show_ortho` on tiers A and B (`volume.rs:4525`,
  `volume.rs:4621`). `docs/lld/viewport.md:304-311` describes the volume
  worker owning each MPR cell's canvas.
- "The sample grid crosses to the browser as one transferred buffer" (plan
  371-373, 462-464) is false. The volume is resident in the worker, so
  `slab_samples` runs in wasm and nothing but control values crosses. The
  `render-worker.js:12-14` precedent is the render module, not the volume
  module.

Proposed amendment: delete Open question 1 and its options. State in "What
the specification does not cover" item 1: "Settled by the operator's GPU
route ruling of 2026-11-24 (`F-203-design.md:1675-1727`). The reduction runs
in `slab.wgsl` through `RenderGraph::show_slab` inside the volume module, with
new exports in `crates/ocelli-wasm/src/volume.rs` only (decision D2). No
sample grid crosses the boundary." Move the status line from "stays draft on
that point alone" to the questions listed under Q below.

### D3. `slab_plane` is not F-203's plane, so "thickness 0 composite is exactly the F-203 plane" is false

Plan lines 208-211, 219-224, 330 (AC1), 277.

Evidence: F-203 draws its named planes from `named_plane`
(`crates/ocelli-volume/src/ortho.rs:379`). That function picks the volume axis
nearest each patient axis and signs the display axes by
`MPR_CAMERA_VALUES` flips (`ortho.rs:350-357`, `ortho.rs:383-399`). F-203
draws its oblique plane from `oblique_plane` plus `reslice_oblique`
(`volume.rs:2826-2856`). `Volume::slab_plane(OrthoPlane)` is the voxel-index
frame with no flips: `Sagittal` holds column `i` and steps rows along `+k`
(`crates/ocelli-volume/src/slab.rs:76-87`), and `Axial` means constant slice
index, which is F-203's `Acquired`. Consequences:
- On an axial acquisition, a sagittal or coronal slab at thickness 0 is
  vertically flipped against F-203's plane whenever the slice axis runs
  inferior to superior.
- On a coronally or obliquely acquired series, `OrthoPlane::Axial` and
  `PlaneName::Axial` hold different axes still.
- F-203's oblique mode has no slab frame at all. `grep -rn
  'slab_plane\|slab_samples' crates` outside `ocelli-volume/src/slab.rs` and
  the tests finds no consumer and no converter.

Proposed amendment: add one constructor to `ocelli-volume`, for example
`Volume::slab_frame(plane: ObliquePlane) -> Result<SlabPlane, VolumeError>`.
It maps `origin`, `row * column_mm` and `column * row_mm` into index space
with the same transform `fill_oblique` uses (`ortho.rs:188-192`), and sets the
normal to `row x column`. The worker builds every slab from the same
`ObliquePlane` that `resolve_plane` already returns for the cell
(`volume.rs:2826-2856`), so named and oblique slabs share F-203's geometry
and this arithmetic exists once. Add fixture rows citing PS3.3 C.7.6.2.1.1:
(a) a hand-computed `SlabPlane` for one named plane with a flip, and
(b) thickness 0 composite samples equal, bit for bit, to `reslice_oblique`
on a named plane with integral indices. For an oblique plane the
implementer measures any difference and the plan states the bound. Rewrite
AC1's identity clause so it cites that fixture.

### D4. The slab pass has no camera, so it cannot fill F-203's cell

Plan lines 330 (AC1), 542-544 ("no library behaviour change").

Evidence: `slab.wgsl:44-49` is a full-screen triangle, and `fs_main` indexes
texels with the framebuffer position, `let x = i32(at.x)`
(`slab.wgsl:58-62`). No camera binding exists in the slab module
(`grep -n camera crates/ocelli-render/shaders/slab.wgsl` is empty). F-203
fits every GPU plane to its cell through `plane_camera`
(`volume.rs:2955-2966`) and `set_view` (`volume.rs:4210-4217`). The camera
also carries anisotropic spacing. A sagittal plane of the F-203 fixture has
0.8 mm against 10.0 mm, and drawn 1:1 per texel it would be squashed 12.5
times and anchored at the top left. A 512 wide plane in a smaller cell would
be cropped.

Proposed amendment: add a scope bullet: "`ocelli-render`: the slab pass gains
the stack pass's camera binding (group 0 binding 2, `graph.rs:32`) so a slab
is fitted by the same `plane_camera` as F-203's plane. Fragments outside the
fitted rectangle take the cell's background. `docs/lld/render-graph.md` and
`viewport.md` 'Thick slab' are updated." Add an acceptance row: a slab at
thickness 0 composite in a GPU cell matches F-203's plane pixels under the
same camera, with the hand-computed bands of `mpr.mjs`'s S3 row as the
pattern (`examples/folder-viewer/tests/browser/mpr.mjs:46-50`). Change LLD
impact to name both files.

### D5. Every volume cell is a `Pass::Stack` row, and `show_slab` refuses a non-slab row

Plan lines 272-274, 291-296, 309.

Evidence: `show_slab` computes `viewport_is_slab` from `Pass::Slab`
(`crates/ocelli-render/src/graph.rs:4410-4411`). `present_slab` answers
`BlendUnavailable` for a non-slab viewport (`crates/ocelli-render/src/slab.rs:120-121`).
The volume module registers every row with `volume_row_pass()`, which is
`Pass::Stack` (`volume.rs:3859-3872`, `register_stored` at
`volume.rs:3915`). So the plan's design would refuse every slab with a
misleading "blend unavailable". The worker holds up to eight cells
(`volume-worker.js:6`) against a graph capacity of 8 rows
(`crates/ocelli-wasm/src/canvas.rs:37`, `RenderGraph::new` at
`canvas.rs:570`).

Proposed amendment: add a state table section "Slab row". Pick one option
and state it, which is Q3 below:
(a) a second, slab-pass row per cell on the same surface. This halves
capacity to four slab-capable cells, a refusal the plan must name.
(b) re-register the cell's row between `Pass::Stack` and `Pass::Slab` on a
mode change, with the identity, `held_plane` and window state carried
across.
Name the refusal the page shows when a slab is asked on a row that is not a
slab row. It must not be `BlendUnavailable`.

### D6. AC4 cannot fail with the stated window, and AC3 names no display values

Plan lines 332-333, 496.

Evidence: the Tests row uses window centre 150, width 300 for both slope
variants. By PS3.3 C.11.2.1.2.1 LINEAR, y is ymax when
x > c - 0.5 + (w - 1)/2 = 299. AC4's modality values 1000, 970 and 700 all
exceed 299, so MIP, MinIP, average and composite all read back 255, and the
swap AC4 exists to catch cannot appear in a readback. In AC3, 300 is above
299 and 0 sits at the lower edge, so MIP and MinIP saturate as well. Neither
row states the expected display output, and "compared by exact bits" (plan
496) cannot apply to a readback through an 8-bit unorm target.

Proposed amendment, hand-computed with
y = ((x - (c - 0.5)) / (w - 1) + 0.5) * 255 and the PS3.3 C.11.2.1.2.1 clamps:
- AC3, slope 1, intercept 0, stored 0, 30, 300, window centre 150 width 400:
  composite (centre 30) 51.1278, MIP (300) 223.6842, MinIP (0) 31.9549,
  average (110) 102.2556.
- AC4, slope -1, intercept 1000, modality 1000, 970, 700, window centre 860
  width 400: composite (970) 198.1203, MIP (1000) 217.2932, MinIP (700)
  25.5639, average (890, exact in f32) 146.9925. The wrong "reduce stored,
  then rescale" MIP selects stored 300, which is modality 700, so it reads
  25.5639 against 217.2932.
- All eight fractions are at least 0.12 away from .5, so the byte does not
  depend on the unorm rounding mode. The plan must still name the target
  format and cite the conversion rule it relies on. Compare the 8-bit
  readback against the rounded byte, and keep "exact bits" only for an
  `R32Float` target if one is used.

### D7. "An equal request marks no dirt" contradicts the code

Plan lines 296, 316-317, 466.

Evidence: `commit_slab` on equal content calls `mark_slab_blend` with the
comment "Equal content re-stages nothing, but it marks data dirty so a frame
that a stale clear wiped draws again" (`graph.rs:4457-4463`). The doc comment
above `show_slab` still says equal input does "not mark dirt"
(`graph.rs:4392-4394`), and so does `docs/lld/render-graph.md:374-375`. The
tree disagrees with itself, and the plan copied the stale half. The cited
lines `graph.rs:4169-4172` now fall inside unrelated code.

Proposed amendment: the duplicate row in the state table reads "Equal
request: no texture allocation and no re-stage. Data is marked dirty and the
next tick redraws once (`graph.rs:4457-4463`)." AC10 and AC9 count
allocations, not dirt. Add a nitpick-class task to correct the `show_slab`
doc comment and `render-graph.md:374-375`, or raise the disagreement with the
F-054 owner. The plan must not assert either side without the test.

### D8. The defaults route MPR through the slab pass and regress F-203 on tiers C and B

Plan lines 208-211 ("the MPR behaviour is the thickness 0 composite case"),
291, 295.

Evidence: `present_slab` refuses tier C before anything else
(`crates/ocelli-render/src/slab.rs:117-119`). F-203's tier C MPR is full
through `present_cpu_plane` (`volume.rs:3013`,
`docs/lld/volumes.md:247-259`). The slab value texture is 3D, so width,
height and sample count are each bounded by `max_tex_3d`
(`slab.rs:130-136`). F-203's plane is a 2D texture bounded by
`max_texture_dimension_2d` (`F-203-design.md:1536-1543`). If thickness 0
composite is drawn by the slab pass, every tier C cell and every tier B cell
whose 3D limit is below the plane size loses the MPR it has today.

Proposed amendment: "Thickness 0 is F-203's plane request and never enters
the slab path, on every tier and for every blend. The slab path starts at a
thickness whose `sample_count` is above 1. At the default the cell is
byte-identical to F-203's output, which the AC11 regression asserts on tier
C in the headless gate." Then decide composite at count above 1 on tier C
(Q2).

### D9. The host buffer is allocated before any extent check, so a large thickness traps the worker

Plan lines 243-248, 606-613 (Open question 4).

Evidence: `slab_samples` refuses only overflow of `u32` and `usize`
(`crates/ocelli-volume/src/slab.rs:130-163`), then calls
`Vec::with_capacity(count)` (`slab.rs:164`). `ExtentUnavailable` is checked
later, in `present_slab` (`crates/ocelli-render/src/slab.rs:122-125`), after
the host buffer exists. `PlaneSample` is an 8-byte enum
(`ortho.rs:61-66`), and `pre_apply_slab` clones the whole image
(`graph.rs:5524-5532`). One example: a 512 by 512 axial slab with a sample
count of 2048, which tier A's 2048 floor admits, is 4 GiB of `PlaneSample`.
That is beyond wasm32's address space, so the allocation aborts the instance
instead of refusing by name, and that is the D8 trap path F-203 built
respawn for. "The practical ceiling is where `ExtentUnavailable` begins" is
therefore false.

Proposed amendment: the worker refuses by name before `slab_samples`
allocates. The refusal fires when the sample count exceeds `max_tex_3d` or
when width x height x count x the host bytes per sample exceeds a named byte
budget pinned by a test. The count must come from the provider, not the
page, so `ocelli-volume` gains a public pre-count, for example
`Volume::slab_sample_count(plane, thickness_mm)`, over the existing private
`included_steps` (`slab.rs:285-311`). That keeps one conversion. The budget
value is measured by the implementer, not written into the plan. Open
question 4 becomes blocking (Q4).

### D10. On a cell's bound surface an absent slab pixel is black, not "the previous colour"

Plan lines 310, 334 (AC5), 497.

Evidence: `frame_load_op` clears to black whenever the target is a bound
surface (`graph.rs:5443-5450`). It loads the previous colour for a slab only
on an unbound, non-stale target (`graph.rs:5457-5458`). The tests confirm it
(`graph.rs:6524-6549`). F-203's cells are bound OffscreenCanvas surfaces
(`attach_offscreen_canvas`, `canvas.rs:87`). On F-203's cell, then, an absent
column draws black, which matches F-203's `Background::Mask` display byte 0
(`volume.rs:2819-2823`). AC5's "the previous colour stays" would assert
behaviour this surface does not have.

Proposed amendment, AC5: "On the cell's bound surface an absent column draws
the cleared black, the same display byte 0 F-203's `Background::Mask` draws
for an oblique plane. The library row keeps the unbound-target
previous-colour rule (`docs/lld/viewport.md:326-328`)." The browser row
asserts byte 0 at a hand-chosen absent pixel of an oblique slab that leaves
the volume.

### D11. Device-loss recovery re-shows the plane where a slab was drawn

Plan has no device-loss row. Lines 287-303 and 305-324.

Evidence: F-203's recovery entry holds only a `PlaneRequest` and re-uploads
an `OrthoImage` through `show_ortho` (`volume.rs:767-805`, re-show at
`volume.rs:3933`). A slab cell rebuilt after an `Unknown` loss would come
back as its centre plane while its controls still say MIP. That is a silent
substitution, the D-07 case.

Proposed amendment: add a state table row and an acceptance row. "Device
loss with a slab cell: the recovery entry carries thickness and blend, the
re-show re-runs `slab_samples` and `show_slab` and reports the slab in its
presented event. A slab the rebuilt device cannot admit refuses by name and
the cell shows its plane with the refusal visible." Host test: the pure
re-show list from a fabricated `Unknown` loss names the slab fields, in the
pattern F-203 used for `recovery_action` (`F-203-design.md:1448`).

### D12. Stale citations after F-203

Each row is a claim the plan makes that the tree no longer supports.
Checked with `sed -n`, `grep -n` and `git cat-file`.

| Plan line | Plan says | Current truth |
|-----------|-----------|---------------|
| 118, 567 | `paintGrey` at `page.html:7302` | `function paintGrey` is `page.html:7821`, and the local MPR route no longer paints server bytes |
| 207, 361, 469 | batch discipline `page.html:9405-9410` | that range is `loadLibrary`. The volume batch is `volumeSchedule` and `volumeFlush`, `page.html:15498-15526` |
| 154, 197, 273 | `show_slab` at `graph.rs:4177` | `graph.rs:4401` |
| 274 | `mark_slab_blend` at `graph.rs:4283` | private `fn mark_slab_blend` at `graph.rs:4507`. Not an API a consumer calls |
| 293, 296, 309, 317, 337, 339, 466-468 | `graph.rs:4166-4172` | doc comment now `graph.rs:4386-4398`, equal-content branch `graph.rs:4457-4463` |
| 309 | staging `graph.rs:5281-5492` | `pre_apply_slab` 5524, `stage_slab` 5538, `slab_mask_bytes` 5704, `slab_value_bytes` 5735 |
| 217, 510 | labelmap uncompiled at `ocelli-render/src/slab.rs:44` | `slab.rs:43` |
| 248, 499, 609 | `ExtentUnavailable` at `slab.rs:129-135` | in `ocelli-render/src/slab.rs:122-125` and `130-136`. Lines 129-135 of `ocelli-volume/src/slab.rs` are the thickness checks, so the citation names the wrong file |
| 42-53, 128, 134, 210, 255, 257, 275 | `volumes.md` "Thick slab" at 240-259 | "Thick slab" is `docs/lld/volumes.md:358-381`. Lines 240-259 are tier C MPR |
| 248, 296, 302-306, 482-485 | `viewport.md:299-306` | "Thick slab" is `docs/lld/viewport.md:317-331`. Lines 296-311 are F-203's plane and volume worker text |
| 158-161, 276, 341, 548-551 | `more.html:390-406`, `392`, `405` | slab section `more.html:394-410`, status line `396`, tier sentence `409`. The row at `167` is correct |
| 160, 552-553 | `use.html:931` points slab questions at More | `use.html:931` is a `group_volumes` sentence. No More pointer for slab exists. The slab mention is `use.html:223` |
| 258 | `use.html:799` for the VOI uniform rule | `use.html:799` is `LutChain::new(` code. The `from_chain` sentence is `use.html:809` |
| 164, 397 | dependency column `BACKLOG.md:441` | `BACKLOG.md:441` is F-251. F-253 is `BACKLOG.md:443` |
| 398 | "F-203 is pending in S49 (`BACKLOG.md:430`)" | F-203 is `BACKLOG.md:432`, status `in-progress` |
| 367-371, 413, 572-573 | `canvas.rs:35-37`, `209-216`, `254-257`, `75-99` as adapter, context and graph | the fields are `canvas.rs:46-48`. `RenderGraph::new` is `canvas.rs:570`. The volume module's accessor is `with_volume_graph` at `canvas.rs:227`. Lines 35-37 are `CAPACITY` |
| 177, 194, 203, 231, 265, 311, 589, 602 | `F-203-design.md:191-352`, `229-234`, `690-695`, `315-317`, `644-671`, `227-236`, `295-305`, `679-681`, `704-707` | each range now holds other text (for example `191-193` is the PS3.3 cosine quote and `690-695` is `oblique_plane`'s signature). Rulings live at `1577-2170`, the GPU route at `1675-1727`, the preset at `1562-1565`, bench subjects at `1573-1575` |
| 148 | reproducer at source tree `4a3c0132...` | that tree predates F-203, so "form a volume through the F-203 MPR route's controls" cannot run there. Current tree `f61fce7eec91d5a9081399bcccacef17ce1c08b2` |
| 228 | "grep over `crates/ocelli-wasm/src` finds no slab export" | still true, but the volume module already names `SlabThickness` and `SlabNormal` in its refusal vocabulary (`volume.rs:338-339`, `418-419`) |

Verified and still correct: `slab.wgsl:12`, `17-42`, `18-20`, `37-41`, `51-71`,
`63-66`, `67`. `ocelli-volume/src/slab.rs:2-5`, `35-36`, `61`, `62-101`,
`117`, `126`, `210-224`, `285-311`, `289-291`. `ocelli-render/src/slab.rs:19-20`,
`48-56`, `120-121`. `tier_b.rs:7`. `probe.rs:21-24`.
`feature-availability.md:31`. `render-graph.md:353-363`, `376`.
`DEVIATIONS.md:28`, `113-115`. `B-parity-surface.md:26`.
`05-rendering.md:20`, `28`. `allocation.json:5570`. `CURRENT_SPRINT.md:61`.
`F-054-design.md:171`, `173`. `tests/slab.rs:19`, `58-72`, `135-151`,
`155-189`. `shared_target.rs:43`. `subjects.json:188-223`. All cornerstone
citations (5.8.2, `package.json`): `BlendModes.js:5-9`,
`planarVolumeSliceBlendMode.js:4-18`, `31-36`, `constants/rendering.js:2`,
`CpuVolumeSliceRenderPath.js:186`.

Proposed amendment: re-cite every row of the table, then re-run the plan's
own citations through `sed -n` before review pass 2.

## Smells

### S1. AC14 measures the wrong display path

Plan line 343. `viewer.scroll_rate`, `viewer.window_step` and
`viewer.resident_memory` (`tools/bench/subjects.json:188-223`) time the stack
route. The slab draws in the volume worker, whose subjects are
`viewer.mpr_first_plane` and `viewer.mpr_plane_step`
(`subjects.json:260`, `272`). Amendment: AC14 names the two MPR subjects plus
`viewer.resident_memory`. Open question 3 decides whether a
`viewer.slab_change` subject is added, measured in the end-of-sprint batch
with no threshold.

### S2. A headless gate resolves tier C, so the drawn-slab rows need a GPU-enabled row

`subjects.json:269` says "A headless launch resolves tier C". `mpr.mjs`
carries a GPU row launched with `GPU_ARGS`
(`examples/folder-viewer/tests/browser/mpr.mjs:114`) and a tier C branch
(`mpr.mjs:36-46`). Amendment: AC1, AC3 and AC4's browser halves ride a
`slab.mjs` row with the same `GPU_ARGS` and adapter counter. Their tier C
branch asserts the named refusal. A host without WebGPU records the A and B
rows as open evidence, never as passed.

### S3. Host memory and time per thickness change are unmeasured

Each thickness change runs `sample_at` (trilinear) once per sample
(`slab.rs:207-209`), stores 8 bytes per sample, and `pre_apply_slab` clones
it (`graph.rs:5525`). All of that sits beside a resident volume of up to 256
MiB (`volume.rs:98`). Amendment: Verification measures peak worker heap and
the time of one thickness step on the bench series (256 by 256 by 128,
`subjects.json:269`) on tier A, in release. The plan states no figure in
advance. If the step exceeds a frame, the control commits on release, not
per input event.

### S4. Slab refusals have no wire codes of their own

`SlabThickness` and `SlabNormal` share code 28 with the level and brick
errors (`volume.rs:328-339`). `SlabError` from `ocelli-render` has no code in
`VolumeRefusal`. Amendment: name a code per refusal the page shows
(`SlabThickness`, `SlabNormal`, `TierCUnavailable`, `ExtentUnavailable`,
`BlendUnavailable`, the D9 budget refusal and the D5 row refusal). Split 28
for the slab variants, and add the codes to the worker header's contract.

### S5. The cornerstone reference path is the generic planar viewport, not the classic VolumeViewport

Plan lines 88-103, 516-522. The classic `VolumeViewport.setSlabThickness`
raises any thickness below 0.1 to 0.05
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/VolumeViewport.js:340-343`).
It applies the slab through actor clipping planes
(`VolumeViewport.js:350-371`), so its sampling along the normal is the vtk
mapper's, not one sample per projected spacing. `BaseVolumeViewport.js:347-349`
throws "VolumeViewports cannot be used whilst CPU Fallback Rendering is
enabled", which is the stronger floor argument for tier C. Amendment: name
which cornerstone viewport the oracle compares against and cite both. Record
the MIP, MinIP and average comparison as measured divergence (decision D14),
not parity, where the step rule differs. Say that "COMPOSITE maps to MEAN" is
the planar path's mapping only.

### S6. The oblique non-goal falls below the cornerstone floor once D3's constructor exists

Plan lines 219-224. Cornerstone's VolumeViewport slabs follow the camera on
any orientation. Once D3's `ObliquePlane` to `SlabPlane` constructor exists,
an oblique slab costs the same as a named one. Amendment: bring F-203's
oblique mode into scope, or record the deferral as an operator decision with
the reason (Q5).

### S7. Tier B "full" has no recorded slab run

Plan line 475. `docs/lld/render-graph.md:500` records that native
`Backends::GL` found no adapter. No slab readback on a WebGL2 adapter is
recorded. Amendment: a tier B row runs in the browser where wgpu's GL backend
resolves, or tier B stays declared and its evidence is recorded open. The
`ExtentUnavailable` threshold is the adapter's reported `max_tex_3d`,
unclamped (`caps.rs:2096`). The HLD's 256 floor is a minimum, not the value.

### S8. The wasm budget section names the wrong module and gives no baseline

Plan lines 374-375, 421-422, 448-449. The volume module has its own record:
`ci/wasm-volume-size.json` holds 4,364,767 bytes against a 4,583,005 ceiling,
leaving 218,238 bytes of headroom. It is built by `bin/ocelli.sh wasm-volume`
and re-baselined by `--accept-volume`. The slab shader text and its four
pipelines already ship in the volume module, because `RenderGraph::new`
compiles them (`graph.rs:1874`, `graph.rs:2022-2070`). New linked code would
be `show_slab` and `commit_slab`, the staging functions (`graph.rs:5483-5780`,
about 300 lines), `slab_samples` and its helpers (`ocelli-volume/src/slab.rs`,
345 lines), D3's constructor, D4's camera binding and the new exports. That
plausibly totals tens of kilobytes, inside the headroom, but this estimate is
a guess. Amendment: "Before and after are measured with `bin/ocelli.sh
wasm-volume` against `ci/wasm-volume-size.json`, baseline 4,364,767 bytes,
ceiling 4,583,005. The growth is attributed with `/wasm-size`. A record past
the ceiling is a stop for the operator, not a re-baseline."

### S9. Remote slab should follow MPR availability, not refuse on its own

Plan lines 225-231, 342 (AC13), 594-596. On a DICOMweb cell, F-203's AC25
refuses the MPR mode itself before the module loads
(`F-203-design.md:1118`). The slab controls live in an MPR cell, so they are
unreachable rather than separately refused. Phase 2 of F-203 brings the
remote volume into the same worker (`F-203-design.md:1527-1535`). Amendment:
AC13 asserts that the slab controls are absent or disabled wherever the MPR
mode is refused, and that they become available with F-203's phase 2 with no
F-253 change. Open question 2 is then removed.

### S10. The estimate rests on the approach that was removed

Plan line 6, 4w. The work counted in that estimate (a server route and a
transferred grid) no longer applies. The work now required is D3's
constructor, D4's slab camera in `ocelli-render` and its LLD, D5's row
strategy, D9's pre-count and budget, D11's recovery, the wire codes, the page
controls, a GPU browser row and a size record. F-203 is itself still
`in-progress` (`BACKLOG.md:432`), with review passes after slice D numbering
twelve (`F-203-design.md:2104`), and F-253 cannot start before it is done.
Amendment: re-estimate after the rewrite. 4w is plausible only if D4's camera
change is small and the oblique decision (Q5) defers. Say that the estimate
is provisional and that S49 completion depends on F-203's close date.

## Nitpicks

- N1. Plan line 148: re-pin the reproducer to
  `f61fce7eec91d5a9081399bcccacef17ce1c08b2`, and phrase the steps through
  the MPR preset and the per-cell Plane control (`more.html:357-359`).
- N2. Plan line 274: `mark_slab_blend` is private (`graph.rs:4507`). Name the
  public trigger instead, which is `show_slab` with a new blend.
- N3. Plan line 499: `SlabNormal` is cited at `slab.rs:124-125` of the render
  crate. It is `ocelli-volume/src/slab.rs:135-136`.
- N4. Plan line 21 says "section 7, line 28" and the tier sentence it quotes
  first is line 20. Both quotes are verbatim.

## Blocking questions

- Q1. The slab request's wire shape. Either a new `slab` message kind or new
  keys on `plane`. The worker refuses unknown own keys
  (`volume-worker.js:18-21`), so extending `plane` changes F-203's contract
  and its tests. Decision needed: the kind name and its exact key list.
  Recommended: a new `slab` kind, so F-203's `plane` contract stays fixed.
- Q2. Composite at a sample count above 1 on tier C. The GPU composite is the
  centre sample (`slab.wgsl:18-20`), so drawing F-203's plane would be the
  same answer, but only if D3's geometry identity holds. Decision needed:
  refuse every blend on tier C by name (consistent with `present_slab`), or
  present composite as the plane and say so in the facts reply. Recommended:
  refuse, which keeps one rule and costs nothing.
- Q3. D5's slab row strategy. Decision needed: a second row per cell, with
  four slab-capable cells and a named capacity refusal, or re-registration
  on a mode switch, with the carried state listed.
- Q4. The thickness ceiling, formerly Open question 4. Decision needed: the
  refusal rule before allocation (sample count against `max_tex_3d`, and a
  named host byte budget measured by the implementer and pinned by a test),
  and whether the control shows a maximum derived from it.
- Q5. Two scope decisions that move the floor. First, oblique slabs (S6): in
  scope or recorded as deferred. Second, the probe on a slab cell. F-203's
  `probe` returns one modality value (`volume-worker.js:33`), and on a MIP
  slab the centre sample is not the displayed value. A host reduction to
  answer it would be a second copy of the shader formula, which
  `F-054-design.md:171` and `allocation.json:5570` refuse. Decision needed:
  the probe refuses by name on a slab cell, or reports the centre sample
  labelled as the centre plane. Recommended: refuse by name, the same way
  F-203 refuses per-frame tools on an MPR cell.

## Acceptance inventory, row by row

- AC1: testable once D3, D4, D5 and D8 land. GPU evidence per S2.
- AC2: the hand values recompute. For spacing [1.6, 0.8, 10.0], axial
  thickness 5 gives step 10, ratio 0.25 and count 1. Axial thickness 25
  gives ratio 1.25 and count 3. Coronal thickness 5 gives step 0.8, ratio
  3.125, 2.4 <= 2.5 < 3.2, and count 7 (`slab.rs:247-311`). Cites PS3.3
  C.7.6.2. Add the D3 constructor row.
- AC3, AC4: fail as written (D6). Amended values above.
- AC5: wrong expectation on a bound surface (D10).
- AC6: the regression row is correct (`tests/slab.rs:155-189`). Retarget its
  "route-level" half to the worker facts reply (D1).
- AC7: tier C refusal is correct in kind. Add the D8 clause that a thickness
  0 cell still draws F-203's tier C plane.
- AC8: the ExtentUnavailable half arrives after allocation (D9). Add the
  budget refusal.
- AC9, AC10: drop the "no dirt" assertions (D7). Add device loss (D11).
- AC11: add a tier C byte identity at defaults (D8).
- AC12: re-cite `more.html:394-410`.
- AC13: rewrite per S9.
- AC14: rewrite per S1.
- Tier answers: A full with the D4 camera, B declared with recorded or open
  evidence (S7), C unavailable by name with defaults on F-203's plane (D8).
  Each must be written into the `feature-availability.md` row the LLD impact
  names.
