# F-261, Fractional between-slice stack sampling in the showcase

**Status**: approved
**Epic ref**: E38.56
**Sprint**: S50
**Estimate**: 3w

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

`docs/hld/23-performance-rules.md:20-30`, section 26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

`docs/hld/B-parity-surface.md:24-26`, the capability families this story
touches:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |

`docs/hld/03-architecture-and-crates.md:34`, the crate boundary the provider
lives behind:

> | ocelli-volume | Volume assembly, geometry, reslicing | yes | yes |

The provider contract, transcribed from the crate. `crates/ocelli-volume/src/lib.rs:3-7`,
the module's own rule on where slice spacing comes from:

```text
//! F-033 assembles a volume from decoded frames. Spacing comes from
//! `ImagePositionPatient` projected on the slice normal, DICOM PS3.3
//! C.7.6.2.1.1, and never from `SpacingBetweenSlices` or `SliceThickness`,
//! which are not read here at all.
```

`crates/ocelli-volume/src/ortho.rs:39-57`, the plane variants and their
index types. The slice index is already an `f64`:

```rust
pub enum OrthoPlane {
    /// Constant slice index. Steps along both in-plane cosines.
    Axial {
        /// Slice index `k`.
        slice: f64,
    },
    /// Constant column index. Steps along the column cosine and the normal.
    Sagittal {
        /// Column index `i`.
        column: f64,
    },
    /// Constant row index. Steps along the row cosine and the normal.
    Coronal {
        /// Row index `j`.
        row: f64,
    },
}
```

`crates/ocelli-volume/src/ortho.rs:114-120`, the reslice contract:

```text
/// Reslice one orthographic plane from level 0.
///
/// # Errors
///
/// [`VolumeError::PlaneOutOfRange`] when the fixed index is outside
/// `[0, dim - 1]` or is not finite. Nothing is allocated in that case.
```

`crates/ocelli-volume/src/ortho.rs:225-232`, the range check that decides
the boundary behaviour:

```rust
pub(crate) fn in_range(&self, index: f64, dim: u32, axis: u8) -> Result<(), VolumeError> {
    let inside = dim > 0 && index.is_finite() && index >= 0.0 && index <= f64_from_u32(dim - 1);
    if inside {
        Ok(())
    } else {
        Err(VolumeError::PlaneOutOfRange { axis, index })
    }
}
```

`crates/ocelli-volume/src/ortho.rs:59-66`, absence is not a stored zero:

```text
/// One resliced sample. Absence is not a stored zero.
pub enum PlaneSample {
    /// A container value, little-endian, with no second Bits Stored mask.
    Present(f32),
    /// A corner with non-zero weight sits on a slice that has not landed.
    Absent,
}
```

`crates/ocelli-volume/src/lib.rs:179-188` and `lib.rs:283-290`, the two
error variants this story's refusals name:

```text
/// The gaps are not uniform within tolerance.
#[error("slice spacing is not uniform: median {median}, worst gap {worst} at index {index}")]
NonUniformSpacing {
    /// The median gap, in millimetres.
    median: f64,
    /// The gap furthest from the median.
    worst: f64,
    /// The index of that gap in sorted order.
    index: usize,
},
```

```text
/// A plane index outside `[0, dim - 1]`, including a non-finite index.
#[error("plane index {index} is outside axis {axis}")]
PlaneOutOfRange {
    /// `0` column, `1` row, `2` slice.
    axis: u8,
    /// The index that was refused.
    index: f64,
},
```

`crates/ocelli-volume/src/lib.rs:1008-1014`, the uniformity tolerance the
refusal applies:

```rust
if worst_departure > median.abs() * 0.005 {
    return Err(VolumeError::NonUniformSpacing {
        median,
        worst,
        index: worst_index,
    });
}
```

`crates/ocelli-volume/src/lib.rs:516`, the same rule stated on the tilted
assembler: "The duplicate bound, the sort and the 0.5 percent spacing rule
are shared with [`Volume::assemble`]."

`crates/ocelli-volume/src/lib.rs:1034-1038`, the spacing derivation the
fractional position inherits:

```rust
let spacing = [
    first_plane.spacing().column_mm(),
    first_plane.spacing().row_mm(),
    median,
];
```

The allocation note, `docs/sprints/allocation.json:5760`:

> The missing More stack-between-slices mode gets an explicit new delivery
> row. Reuse volume reslicing, not a new JavaScript pixel formula. User
> authorized single-viewer completion and S47 to S50 allocation on
> 2026-11-08. Estimate is a provisional lead engineering estimate, not
> measured capacity or a calendar promise. Scheduling is authorized,
> detailed implementation design remains draft.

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

The interpolation position and UI are showcase policy. The reader enables
**Between slices** in acquired MPR. This exposes an index control in spatial
volume order, with a half-slice step and the committed patient position.
The original acquired mode stays in displayed stack order. A shuffled stack
may number the same source planes differently from the volume. Separate
request modes preserve that distinction.

## Problem and reproducer

At S50 base `07c01219`, open the folder viewer, choose a geometric CT
series and select acquired MPR. The production page sends a `plane`
message to `examples/folder-viewer/src/volume-worker.js`. The wasm export
`volume_plane` accepts `f64`, then rejects a fractional index at
`plane_index`. There is no control that invokes the landed
`Volume::reslice(OrthoPlane::Axial { slice })` fractional sample.
`mapped_request` maps the existing whole stack position through
`Residency::stack_slice`. Feeding half a stack position into that mapping
would blend display-adjacent frames even when their patient positions are
separated by another slice.

## Scope, API and compatibility

- The page adds a cell-local `[data-between-slices]` toggle and
  `[data-between-slices-position]` range input in acquired MPR. The cached
  extents supply max `dims[2] - 1`. Range input, keys and wheel steps
  accumulate on that cell and use the existing animation-frame send slot.
  The readout is drawn from the committed facts. The page uses no geometry
  arithmetic. On entering the mode the current acquired plane's worker
  facts supply its spatial index. Leaving uses the previous whole stack
  selection and preserves the existing wheel step.
- The internal worker contract reuses
  `{kind:"plane",id,generation,series,viewport,mode,index,horizontal,vertical}`
  and the existing numeric wasm export. Mode 5 means acquired plane at
  **spatial** index. It bypasses the integer stack-position mapping and
  uses `PlaneRequest::AcquiredSpatial(f64)`. Modes 0 to 4 preserve their
  units, mapping and refusal semantics. The mode number is private to
  `page.html`, `volume-worker.js` and `ocelli-wasm/src/volume.rs`.
- In `ocelli-volume/src/ortho.rs`, share the existing named-plane geometry,
  raster orientation and sample code by introducing one internal
  fractional-index implementation called by the existing public
  `named_plane(&Volume, PlaneName, u32)` and a new
  `acquired_plane_at(&Volume, f64) -> Result<NamedPlane, VolumeError>`.
  The latter always uses the physical slice axis. `Volume::reslice`
  performs the range check before allocation and supplies its trilinear
  `PlaneSample`. The origin and output axes come from the same named-plane
  orientation as the samples.
- The new internal scalar facts query reads the most recently committed
  plane stamp and `ObliquePlane` geometry for the matching residency and
  viewport. It returns a compact fixed record of spatial index, patient
  origin and projected slice position in mm, all as f64. The ordinary
  acquired mode can read that spatial index as the toggle's seed. The
  mode-5 worker reply echoes viewport, residency and generation and
  carries those facts beside the existing image facts. Preserve the
  established fixed plane and slab record lengths and HLD 17.3's 48-byte
  event stride. Applied index, origin and patient position are read from
  the held draw. The page renders the record without reconstructing IPP.
- Normal frame and whole-slice navigation, named patient planes and
  F-246's in-plane request remain unchanged. The standalone between-slice
  mode uses the same staged volume regardless of local or remote source.
  F-203's bounded DICOMweb retrieval and refusal remain its own admission
  policy. Link-target movement and slab controls are unavailable while a
  fractional mode owns the cell. The worker refuses direct slab and
  cursor target requests that would overwrite the fractional plane through
  the integer mode. A plane probe reads the committed fractional sample
  and its geometry from the existing probe. Mark and stack tools keep
  their existing MPR availability rules.

## Consumer and provider map

| Entry point | Provider | Policy and visible output |
|-------------|----------|---------------------------|
| Acquired MPR and the between-slices input in `page.html` | Existing volume worker stage and draw slots | Distinct spatial and display orders. One coalesced request per animation frame. Await the matching applied facts before updating the position |
| `volume_plane` mode 5 | `acquired_plane_at`, then `Volume::reslice` | Fixed index in spatial slice units. One categorical present or absent value for each output pixel |
| Tier A and B canvas | `RenderGraph::show_ortho` and `route_upload_decision` | Preserve fractional f32. The existing upload path pre-applies the admitted linear modality rule if a table cannot index fractional values |
| Tier C canvas | `present_cpu_plane` and the existing CPU raster upload | Apply the same selected rescale and VOI to the fractional sample. Preserve the existing mode and colour admission |
| Resize, device recovery and readout | Held plane and draw stamp in `volume.rs` | Re-show the same spatial index, window and geometry only for the current residency |

## State transitions, ownership and recovery

| Start and event | Committed output | Refusal and preserved state |
|-----------------|------------------|-----------------------------|
| Whole acquired plane, toggle enabled | Initial fractional mode starts at the source slice's committed spatial index | If there is no valid held plane, keep the existing mode and give the existing volume refusal |
| Fractional plane, half-step request | Present and report this plane on the existing cell surface | Out-of-range, missing neighbours, incompatible window or failed draw leaves the prior mode, geometry and pixels |
| Fractional plane, same position and same view | No extra page request once the exact applied stamp and source match | A same-valued request for a different generation still validates; a refusal cannot seed the cache |
| Fractional plane, valid resize or window command | Recompose from the exact held fractional plane | Wrong residency and stale replies preserve the latest surface and facts |
| Fractional plane, source or mode replaced during work | Latest source generation owns the next visible frame | Cancel pending page work, discard stale facts, release once through the existing volume-worker lifecycle |

The producer captures generation and residency before the existing draw
preparation. CPU blit or a matching GPU graph draw is the commit point.
Keep the prior usable image on a staged upload or resize refusal. Device
recovery reuses the original fractional request and never overwrites it
with a rounded index. The shell publishes no raw samples except the
existing single-value probe contract.

## Numbered acceptance inventory

| ID | Trigger and expected result | Permanent observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-----------------------|-------------------------------|-------|
| AC1 | Identity volume with dims `[2,2,2]`, spacing `[0.5,2,3]`, IPP `(10,20,30)` and samples `x+10y+100z`. Halfway at output `(0,0)` is 50 and its patient location is `(10,20,31.5)` per PS3.3 C.7.6.2.1.1 | `ocelli-volume/tests/ortho.rs`, acquired fractional fixture | Index clamp or hardcoded unit spacing | Implementation |
| AC2 | Same fixture at 0.25. Output `(1,1)` is 36 and `(10.5,22,30.75)` | Same fixture | Reversed weights or swapped spacing | Implementation |
| AC3 | The upper neighbour is unresident. Midpoint is `PlaneSample::Absent` and a complete-only draw refuses before publish | Existing absence fixture and added worker case | Substituting zero silently | Implementation |
| AC4 | 0 and `dims[2]-1` draw. Negative, past-end and non-finite indices refuse by name before sampling | Worker case over the actual numeric export and browser negative where serializable | Clamping producer requests or breaking valid endpoints | Implementation and built wasm |
| AC5 | Stack order `[z20,z0,z10]`. Whole position 0 still draws z20. Between-slice at spatial 0.5 draws the blend of z0/z10 at z5 and returns that origin | Worker and browser `betweenSlicesSpatialOrder` at the synthetic folder route | Blending display-adjacent frames, reusing projected z instead of the full origin, or relabeling the old route | Integrated browser |
| AC6 | IPPs with gaps 5 then 15 mm fail the existing uniformity check even if a spacing tag claims 10 mm | Browser fixture and existing construction selector | Warping nonuniform geometry onto a claimed tag spacing | Integrated browser |
| AC7 | The stack in-plane interpolation selector remains independent. Fractional mode leaves integer names and slab/linked-target actions unavailable by name while preserving the held plane | Browser `betweenSlicesToolAdmission` plus direct worker negative | Falling through to an unrelated integer request or changing F-246’s mode | Integrated browser |
| AC8 | Four wheel events before a frame produce one position command. The step and range endpoints follow the spatial extent | Browser `betweenSlicesBatch` inspects the worker message counter and captures the committed readout | A request per input event or display-stack bounds | Integrated browser |
| AC9 | Stored values 100 and 103 yield 101.5 at 0.5. LINEAR C.11.2.1.2 with centre 101 and width 5 yields 191.25 on a 0 to 255 scale and byte 191. Assert 191 on the admitted surface and sample 101.5 on the probe. Also run a nonidentity rescale control through both paths | Built wasm CPU canvas capture and actual GPU render-target fixture | Gating the fraction to a stored integer, double rescale, or comparing only facts | Integrated browser and GPU |
| AC10 | Settle fractional draw, inject a refused command, resize and change window, then retry and switch source with an old request pending | Browser `betweenSlicesLifecycle`, plus a recovery/reshow test on the enabled volume-worker suite | Last draw stamp overwritten, old resize mode, stale source or unreported refusal | Integrated browser and focused wasm |
| AC11 | A and B use the production fragment provider. C uses the production CPU provider. Run independent tier selection and pixel readback on each claimed route | Existing `gpu_env.mjs` adapter instrumentation plus CPU forced-refusal profile and checked WebGL2 device selection | A failed adapter counted as evidence for a GPU path | Integrated browser and equipped host where required |
| AC12 | Warm mode-5 and mode-0 stepping on the same recorded workload, tier and release build through the extended `viewer.mpr_plane_step` procedure | Matched sample medians plus raw series, tier, idle host and artifact identity | Comparing different tiers, ignoring stale completions or using debug output | External idle-host observation |
| AC13 | More, use and README name the acquired workflow, known refusal boundaries and observed tiers | Integrated feature inventory and browser action | Library coverage presented as a working viewer option | Integration |

Use the HLD §18.2 VOI transcriptions and §18.3 fixtures already required by
the pixel consumer. The fractional fixture uses the existing VOI chain
without changing any of those definitions. The comparison adds a physical
position proof even if the visually rendered bytes happen to coincide.

## Approach, dependencies and resources

F-203, F-246 and F-051 are tracked dependencies. F-246 and F-051 are done.
F-203 local MPR is in the S49 tree. Its S50 remote completion orders before
this story. Extend the live volume worker rather than the superseded proposed
native MPR HTTP route. `ortho.rs`, `volume.rs`, `volume-worker.js`, `page.html`,
`mpr.mjs`, the bench runner and viewer documentation are exclusive write
resources. Schedule the browser/GPU runs serially with other GPU users.

## Verification and evidence reuse

Run `bin/ocelli.sh test ocelli-volume --test ortho` for geometry and
`bin/ocelli.sh cargo test -p ocelli-wasm --no-default-features --features volume-worker`
for worker admission, facts and recovery. Extend the existing
`examples/folder-viewer/tests/browser/mpr.mjs` cases after the release wasm
and viewer build used by `bin/ocelli.sh gate viewer-browser`. The built
target evidence identifies the generated glue, Wasm binary, actual adapter
or forced Tier C, and fixture. Stage the final owned tree before the feature
profile. Record mutation RED and restored GREEN through the actual route.

Extend `viewer.mpr_plane_step` with an explicit between-slices workload
variant, leaving its existing one-index benchmark definition and evidence
identity intact. Use 12 sequential requests on each of five fresh pages,
warm positions, the same synthetic 128-by-256-by-256 CT and the same
release artifact. Start at post, end at consumption of matching facts.
Report baseline and half-step medians and the raw runs separately by tier.
The standing registered subject's threshold is none. Acceptance of a
separate no-slowdown budget would need a predeclared baseline and decision.
An unobserved tier or unavailable idle host stays open evidence.

## Boundary and tier

- wasm-bindgen stays in `ocelli-wasm`.
- The worker owns the canvas. Its replies carry facts and one optional
  probe value under the existing boundary contract.
- A plane change follows the existing bounded preparation and upload.
  No new allocation runs during graph tick, and events retain the
  HLD §17.3 stride.
- unsafe: none.
- Tier A: existing production GPU plane draw with a fractional sample.
- Tier B: the same admitted downlevel fragment semantics and format checks.
- Tier C: the existing volume CPU slot renders the fractional scalar.

## Tests

Crate fixture cases cover physical coordinates, weights and absence. The
built worker tests mode numbers, admissions and matching draw identities.
The browser covers real local pixels, one bounded remote request through
F-203 when its synthetic server is available, and navigation/ownership.
The feature profile and the standing viewer browser gate run the case.

## Parity surface covered

The Appendix B "Viewport types" row, `docs/hld/B-parity-surface.md:24`, the
STACK entry's through-plane position behaviour. The reference pin is
cornerstone3D 5.8.2, and the measured contrast is this: cornerstone's stack
scroll never displays a between-slice blend. Its scroll utility computes a
floating step and rounds it to an integer frame index, then clamps to
`[0, steps]` and snaps the focal point to an integer slice position
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/snapFocalPointToSlice.js:6-24`).
Its slice indexer floors the fractional image index and clamps
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getImageSliceDataForVolumeViewport.js:20-28`),
and its jump utility clips the index into range
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/jumpToSlice.js:31-33`).
`VolumeViewport.getSliceIndex` returns that floored integer
(`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/VolumeViewport.js:41-44`).

This story therefore makes no cornerstone parity claim for the blend. The
between-slice workflow is an allocated departure: the operator's allocation
note commits the delivery row (`docs/sprints/allocation.json:5760`) and the
More matrix has carried the planned row since intake (`more.html:158`),
which satisfies the ruling that cornerstone 5.8.2 is the floor and
departures are named, not silent. What this story does establish against
the floor is the geometry underneath: the fractional plane's patient-space
sampling is pinned to the same PS3.3 C.7.6.2.1.1 contract the integer
planes are pinned to, by hand-computed fixtures, with no cornerstone pixel
comparison.

## Deviations

none. The departure from cornerstone's integer slice indexing is a scope
allocation recorded under Parity surface covered, not an HLD deviation. The
0.5 percent uniformity tolerance and the refusal-instead-of-clamp boundary
are the provider's existing rules, reused unchanged, so no D-NN row is
needed (`crates/ocelli-volume/src/lib.rs:1008`, `ortho.rs:225-232`).

## LLD impact

`docs/lld/viewport.md` gains the between-slice sentence in the showcase
consumer paragraph F-203's LLD impact adds (F-203-design.md:754-762), or a
short paragraph of its own if F-203's paragraph is already closed: the
acquired plane accepts a fractional still index, the boundary refuses by
name, and the position readout is provider-owned. `docs/lld/feature-availability.md`
gains the F-261 declaration row with its three tier states beside F-203's
row, per the one-declaration-per-feature contract
(`docs/lld/feature-availability.md`, "One declaration per feature").
`docs/lld/volumes.md` documents the spatial plane and its applied facts.
`docs/lld/benchmarks.md` records the between-slices workload.
`docs/lld/cache.md` is unchanged because the fractional index is not a cache input.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the delivery row at `more.html:158`
  moves from "Not yet" to the delivered workflow with its limits, and the
  between-slice paragraph at `more.html:299` is rewritten to describe what
  is built, including the refusal cases and the tier answer.
- `examples/folder-viewer/src/use.html`: new reader text for the
  between-slice control in the acquired mode. The file has no interpolation
  text today, so this is a new paragraph, not an edit of an existing one.

## Open questions

No material scope questions remain. The mode, half-step, reply and spatial
order are design choices. A physical tier or host measurement remains an
acceptance observation in AC11 and AC12.
