# F-254, Patient-space multi-volume fusion in the showcase

**Status**: approved
**Epic ref**: E38.49
**Sprint**: S50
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

DICOM PS3.3 C.7.6.2 (Image Plane module) and C.7.6.2.1.1 (Image Position and
Image Orientation) are the sections the fixture's hand computations cite.
The tree's transcription of them is `docs/lld/volumes.md` quoted above and
the construct fixture at `crates/ocelli-volume/tests/construct.rs:80-126`,
whose comment states the spacing order as "Row spacing 0.5 multiplies the
column cosine. Column spacing 1.0 multiplies the row cosine."
(`construct.rs:83-84`). The window arithmetic the fixture uses is PS3.3
C.11.2.1.2 LINEAR, transcribed in `docs/hld/15-lut-chain.md` section 18.2.

`docs/hld/15-lut-chain.md`, §18.2 and §18.3, exact formulas and fixture:

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

The published soft-tissue fixture uses centre 40, width 400 and output 0 to 255.

| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |

D-13 corrects `LINEAR_EXACT(-160)` to 0.000. The change reuses the
landed VOI chain and this corrected expected boundary.

## What the specification does not cover

This story uses the F-203 worker and F-056 fragment provider. The allocated
workflow is a paired volume view in the canonical viewer. It admits one
active fused cell plus the reader's ordinary panes. A second simultaneous
fused cell gives a named refusal because F-056 currently has one render
graph fusion binding. The fused cell offers acquired and named orthographic
planes, one window and opacity per volume and a display colormap per side.
There is no oblique-fusion, registration or SUV contract here.

## Problem and reproducer

At S50 base `07c01219`, load two local or bounded remote geometric series
in the same Frame of Reference. The showcase's production volume worker
owns MPR and slab cells, but selecting a pair cannot draw a fused plane.
The landed `RenderGraph::show_fusion` accepts a `FusionRequest`,
compiles its two fragment passes at binding and encodes them in the graph
tick. It writes to a private texture, and no worker viewport presents that
texture. The previous draft assumed a native HTTP MPR route and cache,
which did not land.

## Scope, API and compatibility

- Add a cell-local **Fusion** mode and two source selections to
  `examples/folder-viewer/src/page.html`. Back/base and front/overlay are
  explicit and support any compatible admitted pair. Reuse local and
  DICOMweb source staging from F-203. The active pair must share one
  nonempty Frame of Reference UID. A refusal says frame mismatch without
  echoing either UID. Existing stack, MPR, slab and other cell modes keep
  their current source and presentation state.
- Extend the internal worker protocol with a staged pair bind and
  `fusion` draw request. Its exact object keys name correlation id,
  viewport/generation, base/overlay series and residency ids, plane mode,
  index, per-side numeric window/invert/function, opacity and preset.
  Debounce the page's camera and control events into the existing
  animation-frame slot. Acquire the overlay through the same
  `volume.rs` construction path in a detached staging role without
  calling `link_cell` for the live base. Both accepted sources are pinned
  under the same worker residency budget for the staged pair. Existing
  active panes stay valid during a refused candidate. A pair budget refusal
  happens before live residency displacement. Captured candidate pins are
  released on cancellation, failure, source replacement and mode exit.
- Resolve the base grid through the same acquired/named plane mapping and
  physical orientation as F-203. Factor the geometry calculation out of
  the existing named-plane builder if that avoids allocating a duplicate
  sample grid. A worker function builds the existing
  `FusionPlane {origin,row_dir,column_dir,column_mm,row_mm,width,height}`
  from that geometry. The acquired position keeps F-203's stack-to-spatial
  mapping. The named positions and flip/transpose use F-203's applied
  orientation. The physical grid is shared. The F-056 provider already
  samples both sides using `world_on_plane` and each volume's
  `sample_world`. Keep the existing per-volume linear modality preapply,
  shader VOI, presence masks and post-VOI colour indexing. A sample whose
  interpolation uses an absent corner is absent.
- Reuse the landed `ColourLut::preset` table authority and
  `FusionRequest` table type. Default base and overlay are grayscale.
  Each side can opt into Stops, the existing RGB preset. Exercise an
  intermediate display index of 128 to prove red is selected after VOI.
  Document the preset by its actual name and output. No new clinical
  colormap or SUV claim.
- Attach the existing fusion output texture to a concrete volume cell's
  render row. Add a typed fusion viewport target to the existing graph
  provider and pack/copy its GPU result into the current cell's fitted
  rect in the same encoder and queue submit as the two existing passes.
  Tier A uses the volume cell's surface and Tier B the existing private
  shared surface. The fit preserves the base plane's millimetre
  column/row aspect. Source pixel samples never enter shell messages.
  Keep the existing detached library call used by current consumers.
  Bind the surface's row and extent before accepting live draw commands.
  Read back compiler or device refusals through the named worker
  response, including preserving float format and Rgba16Float window
  target availability.
- Match an applied fusion draw to both residency lifetime ids, viewport
  generation, accepted geometry and the graph's own stamp. A probe on
  the fused cell uses the held `FusionPlane` and returns one patient
  point plus up to two stored values from that plane's actual sources.
  Its pointer entry accepts an integer point inside the committed grid,
  with no cross-slice follower or registration side effects. The volume
  worker returns readiness and mask counts derived during existing sample
  packing, rather than rereading pixels or recomputing sample values in
  JS. Stage the expected readout and defer publication until draw commit.

## Consumer and provider map

| Entry point | Provider | Policy and visible output |
|-------------|----------|---------------------------|
| Pair selection, fused plane and per-volume controls | Existing folder and DICOMweb volume staging in the shared worker | Keep the selected pane until both source residencies and matching GPU target admit |
| Fused geometry | Existing F-203 position mapping and `FusionPlane` | Base defines the fitted output geometry. Front and back use independent windows and physical grids |
| GPU ray worker graph | `RenderGraph::show_fusion` using the F-056 two-pass provider and the bound fusion row | One submit with existing window/fuse passes and surface composition, display at the owned canvas |
| Probe | Held `FusionPlane`, `world_on_plane` and each source's `sample_world` | One synthetic patient location and two optional stored values, or a named refusal |
| Unchanged detached fusion callers | Existing render graph fusion binding | Preserve existing shader, request and viewport scope |

## State transitions, ownership and recovery

| Event | Committed output | Refusal and preserved state |
|-------|------------------|-----------------------------|
| Select admitted sources in an admitted A/B cell | Bind the complete pair under one cell generation and present the accepted current plane | Tier, budget, frame or format refusal leaves previous source/canvas intact |
| Set opacity on a settled pair | Update uniforms and redraw the selected pixel plane with matching stamp | An invalid input preserves old samples and appearance |
| Repeat an unchanged settled request | Validate tier, generation and both source identities before idle | Equal numeric settings from a replaced series never suppress upload or allow a stale acknowledgement |
| Stage a replacement then switch modes, release one side, resize or lose device | Last usable pane persists until an admitted current render commits. Recovery re-admits both current source handles and settings | Clear the outstanding pair transaction once. Cancel access to dropped source handles and discard late facts |
| Attempt another simultaneous fused cell | Existing fused cell and all other panes retain their published surfaces | Named active-fusion cap, with no eviction or replacement |

Keep graph tick allocation-free. Stage the renderer binding and cell
handover outside tick, with checked charged sample, presence, scratch and
target bytes. Communicate the exact memory admission in the layer that
owns the current volume worker limits. The load can share already
resident source allocations. Control-only requests should not read every
voxel of an immutable residency again: the existing public detached
caller keeps content hashing while the worker-facing state may cache
validated sample identity under immutable residency id and revision. Run
the benchmark before a performance optimisation. Never use address or
UID alone as change detection. A graph draw identity and shared row blit
are the visible commit point.

## Numbered acceptance inventory

| ID | Trigger and expected result | Permanent observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-----------------------|-------------------------------|-------|
| AC1 | Two sources carry different or missing Frame of Reference UIDs. Refuse before opacity validation or geometry read and keep the prior pane | Render and built worker tests plus canonical browser mismatch | Guessing cross-frame registration or exposing source identifiers in a refusal | Integrated |
| AC2 | Local match draws the four independent fused pixel values of the fixture, with actual RGBA and target fitted to base spacing | `ocelli-render/tests/fusion.rs` live target and `examples/folder-viewer/tests/browser/fusion.mjs` `fusedDisplay` | Standalone private texture, base index copied into overlay, or disconnected UI | GPU and built browser |
| AC3 | The overlay's four patient-space values are 30, 35, 40 and 45 | Independent crate fixture and built worker probe tests | Reading overlay in base index order | Implementation |
| AC4 | Output anisotropic spacing scales each direction correctly. Patient-named flip and transpose stay aligned | Add a rotated and anisotropic source pair control to the crate and browser geometry fixture | Swapped row/column spacing or provider order drift | Integrated |
| AC5 | SpacingBetweenSlices is 5 mm while the overlay's projected gap is 4 mm. Pixel (0,0) is still 30 | Same fixture through real DICOM construction | Using the decoy tag rather than projected IPP | Integrated |
| AC6 | Overlay outside its extent draws only the independently windowed base; first mask reports four absent overlay samples. Reverse roles and include both-absent alpha zero | Controlled GPU output and built-worker facts | Treating missing colours as opaque zero or applying a foreign alpha | Integrated |
| AC7 | Each named opacity changes the expected front/back result. An opacity-only change binds no new sample plane. A valid equal repeat remains idle | GPU counters and browser opacity readback | Swapping opacity owners, replacing a complete residency or submitting an idle update | GPU and integrated |
| AC8 | A display value at index 128 takes Stops red even when the stored sample differs | GPU palette case through the actual browser control | Addressing the post-VOI palette by the stored value | Integrated |
| AC9 | Two selected windows and invert states remain independent and follow the existing modality/VOI chain | Fused browser fixture and library chain tests | Running stage 1 twice or using the base chain for both | Integrated |
| AC10 | Settle valid view, refuse new input and inject one surface acquisition refusal, then retry a valid pair | `fusion.mjs` `fusionRecovery` and focused graph surface case | Reporting staged values without a visible matching draw | Integrated |
| AC11 | Either source evicts or is forgotten, a generation changes in flight, or one side fails bounded remote staging | `fusion.mjs` `fusionLifecycle` with local and synthetic DICOMweb | A stale render binding or a dangling pinned copy | Integrated |
| AC12 | Probe output pixel (1,0). Point is (1,0,2), base stored value 1 and overlay stored value 35 | Built worker and browser probe cases | Treating the base-grid row as the overlay index | Integrated |
| AC13 | Oblique request, excess fused cell, unsupported GPU format or forced C give distinct refusal facts and preserve the prior pane | Actual adapter and forced-tier browser runs and renderer negative cases | Accidental CPU substitute or silently displacing first pane | Integrated and equipped host where required |
| AC14 | Existing detached fusion, MPR, slab, stack and DICOMweb workflows stay green | Existing standing suites plus one fused-pane/ordinary-pane composition case | Change to legacy API or unintended row displacement | Integrated |
| AC15 | More, use and README identify admitted pair, local/remote reach, format/tier limitations, no registration, and measured evidence | Standing viewer workflow gate | Library availability or a planned toggle counted as delivered | Integrated |
| AC16 | Record release first-fusion and opacity-step medians on independently observed A and B configurations, or report missing equipped observations | Named benchmarks below | Timing enqueue, changing reference threshold or counting C refusal as a successful frame | External idle host |

## Approach, dependencies and resources

F-203 and F-056 are declared dependencies. F-203 local MPR is in the
S49 tree. Its S50 remote completion orders before this integration. Use the
new fusion worker transaction and existing Rust provider. Review the
admission and surface ownership case before expanding source kinds. The
write set touches `ocelli-render/src/fusion.rs`, `graph.rs`,
`ocelli-wasm/src/volume.rs`, `volume-worker.js`, `page.html`, browser/GPU
selectors, the benchmark registry and runners, and the user-facing and LLD
records. GPU observations are exclusive.

## Verification and evidence reuse

Use `bin/ocelli.sh test ocelli-volume --test fusion`,
`bin/ocelli.sh test ocelli-render --test fusion`, the ignored actual
device rows, and the `ocelli-wasm` volume-worker suite. Add the
`fusion.mjs` production compiled-Wasm route to
`bin/ocelli.sh gate viewer-browser`. Capture device selection and actual
pixels independently of facts. The equipped GPU rows use native WebGPU
and WebGL2 worker adapters where admitted. Record unsupported preserving
sample or float target format as named refusal for that host.

Register `viewer.fusion_first_frame` and `viewer.fusion_opacity_step`
before timing. Measure from the active page's worker post to the matching
applied fusion-draw reply with prepared local 16-bit synthetic CT/PET
volumes. For first-frame work prepare both residencies up front. For opacity
warm the existing fused plane and take 12 ordered changes per page across
five fresh pages. Use release viewer artifacts, settled idle host and same
source/extent within each tier. Count failures and wrong-tier samples as
invalid. Record all samples and separate medians. No threshold or
comparison claim is authorized. Final feature evidence keys the staged tree.

## Boundary and tier

- wasm-bindgen: only `ocelli-wasm`.
- Decoded pixels stay in the worker. Its messages carry selected options,
  encoded bulk input, committed facts and the scalar sample probe.
- Render-loop allocation: none. The owning row binds preparation
  targets and scratch once per admitted extent.
- unsafe: none.
- Tier A: F-056 fragment fusion with admitted sample format and float
  window target.
- Tier B: same fragment path with the existing downlevel preserving
  formats and explicit target-limit refusal.
- Tier C: `FusionError::TierCUnavailable` before reads or upload.

## Tests and hand fixtures

The fixture, in full. Two synthetic series in frame of reference `1.2.3`,
built like `crates/ocelli-volume/tests/construct.rs:48-66`'s frame helper,
with real DICOM bytes for the browser workflow.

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
255. Overlay colormap Stops, entry 0 = (0, 0, 0) and entry 255 =
(255, 255, 255), from `ColourLut::preset`. Base colormap grey, which
`colour_after_voi` repeats on every channel (`fusion.rs:111-112`). Opacity
of the overlay 0.25, opacity of the base 1.0. Expected GPU readback uses the admitted UNORM target and standing shader tolerance.

| Output pixel | Overlay colour | Base colour | Fused channel value | Fused byte |
|--------------|----------------|-------------|---------------------|------------|
| (0, 0) | (0, 0, 0) | (0, 0, 0) | 0 | 0 |
| (1, 0) | (255, 255, 255) | (0, 0, 0) | 0.25*255 + 1.0*0*(1-0.25) = 63.75 | 64 |
| (0, 1) | (255, 255, 255) | (255, 255, 255) | 0.25*255 + 1.0*255*(1-0.25) = 255 | 255 |
| (1, 1) | (255, 255, 255) | (255, 255, 255) | 255 | 255 |

Absent row: the base's axial slice index 5 (IPP z = 10). The overlay's
index k is 2.5, whose k+1 corner is 3, past the overlay's dims[2] = 3, so
`container_at` returns None (`ortho.rs:287-288`) and all four overlay
samples are `Absent`. The base alone draws. For this absent-overlay control set base opacity
explicitly to 0.75. Stored 5 maps to 255 and the fused value is
0.75*255 = 191.25, fused byte 191. The worker observes four absent overlay samples from the fused plane mask. The other volume remains visible.

Pointer readout row: pointer at output pixel (1, 0) reads patient point
(1.0, 0.0, 2.0), base stored sample 1, overlay stored sample 35.

## Parity surface covered

Appendix B's orthographic viewport and composite blend families.
Qualify only the exercised same-frame paired comparison. A reference that
resamples or fuses other inputs separately needs distinct evidence.

## Deviations

None. Tier C follows D-07 and the F-056 provider contract.

## LLD and user-facing documentation impact

Update `docs/lld/volumes.md`, `docs/lld/render-graph.md`,
`docs/lld/viewport.md`, `docs/lld/feature-availability.md` and
`docs/lld/benchmarks.md`. The canonical viewer's More row, use and README
record the admitted sources, one fused cell, controls, named refusals and
measured evidence.

## Open questions

No material implementation questions remain. The F-056 GPU provider
defines the tier and one-active-fusion scope. A missing real Tier A or B
observation or idle timing host remains open evidence under AC13 and AC16.
