# F-261, Fractional between-slice stack sampling in the showcase

**Status**: draft
**Epic ref**: E38.56
**Sprint**: S49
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

## What the specification does not cover

The HLD names reslicing as `ocelli-volume`'s job
(`docs/hld/03-architecture-and-crates.md:34`) and requires every feature to
declare its tier, but no HLD file mentions a fractional slice position, a
between-slice mode, its control, its refusal policy or its reply facts. A
grep of `docs/hld/` for `fractional` and `between slice` returns nothing.
This plan therefore makes, and the review must check, these decisions:

1. The between-slice workflow is the F-203 `/mpr` route's acquired-plane
   mode at a fractional still index, not a new route and not an extension of
   the per-frame stack mode. The stack mode stays whole-slice and keeps the
   per-frame tools (F-203-design.md:393-394).
2. The boundary is the provider's refusal, not a clamp. `in_range`
   (`crates/ocelli-volume/src/ortho.rs:225-232`) accepts exactly
   `[0, dim - 1]` and refuses anything outside, so a position past the last
   slice refuses `PlaneOutOfRange` instead of drawing the end slice.
3. Between-slice sampling is offered only where the fixed index is the
   volume's slice axis. A fractional index on a patient-named plane whose
   still axis is an in-plane axis would blend between pixels, which is
   F-246's domain, so this story does not open it.
4. The reply gains a fact naming the fractional index and the plane's
   patient position along the normal, computed in Rust by `voxel_world`
   (`crates/ocelli-volume/src/ortho.rs:88-94`). The field's exact name and
   wire shape is design completion, not invented here.
5. The page control shape (scroll accumulation versus an explicit value
   input) is not specified anywhere and is held as Open question 1.
6. No new deviation and no tolerance change. The 0.5 percent uniformity
   tolerance (`crates/ocelli-volume/src/lib.rs:1008`) is the provider's
   existing rule, reused as it stands.

## Problem and reproducer

At source tree `410a747f4412b7bca8d157fe57f8b061fbce3aa9`, open the folder
viewer on a local multi-slice series and try to look between two slices.
There is no way to do it. The stack scroll accumulates wheel deltas and
steps whole frames: the wheel handler sums into `wheelAcc` and calls
`queueSlice(sign)` at 40 pixels (`examples/folder-viewer/src/page.html:8902-8911`),
and `queueSlice` adds the pending whole-frame delta to `vp.viewIndex` once
per animation frame (`page.html:8952-8962`). The interpolation section of
the More matrix states the gap in its own words
(`examples/folder-viewer/src/more.html:299`):

> Sampling <em>between</em> two slices is a volume operation.
> <code>Volume::reslice</code> takes a fractional slice index and reads it
> through the volume's trilinear sample, shown under MPR below. A stack mode
> that blends slice <em>n</em> with slice <em>n + 1</em> on screen is not
> built.

The delivery row exists and reads "Not yet" with "A distinct stack-blend
workflow is planned" (`more.html:158`). The library capability is already
landed: the slice index of `OrthoPlane::Axial` is an `f64`
(`crates/ocelli-volume/src/ortho.rs:42-46`), `Volume::reslice` accepts it
(`ortho.rs:120`) and the trilinear sampler blends along the normal with
weights taken from the fractional index (`ortho.rs:246-276`). What is
absent is the showcase delivery: a route field, a page control and the
refusal policy that let a reader position the acquired stack plane between
two slices and see the provider's blend. The parity reference does not
offer this either, which the parity section records.

This is a story because the capability exists behind the crate boundary and
is unreachable in the one user-facing viewer, while the sprint's allocation
note commits the delivery row (`docs/sprints/allocation.json:5760`).

## Scope, API and compatibility

In scope, building on F-203's route and page work:

- The `/mpr` route's acquired mode accepts a fractional still index. F-203
  defines the request as naming "the viewport cell, the orientation mode
  (acquired, axial, sagittal, coronal or oblique), the still index or, for
  oblique, the two angles" (F-203-design.md:200-206). F-261 lets the
  acquired mode's still index carry a fraction, and the route passes it
  straight to `Volume::reslice` as `OrthoPlane::Axial { slice }`
  (`crates/ocelli-volume/src/ortho.rs:42-46`, `ortho.rs:120`), the same call
  F-203 makes for integer positions (F-203-design.md:279-280). No new route,
  no new mode name, no new wasm export.
- Index validation is the provider's, not a second rule. The route maps
  `VolumeError::PlaneOutOfRange { axis, index }`
  (`crates/ocelli-volume/src/lib.rs:283-290`) to its named error reply.
  A non-finite index refuses the same way, because `in_range` requires
  `is_finite` (`ortho.rs:226`). Nothing is allocated on a refusal
  (`ortho.rs:118-120`).
- The reply names where the plane is. F-203's plane post-pass supplies
  width, height and spacing facts from the `OrthoImage`
  (F-203-design.md:345-350), which do not say which slice position the plane
  sits at. The post-pass gains one fact giving the fractional still index
  and the plane's patient position along the normal, computed in Rust by
  `voxel_world` (`crates/ocelli-volume/src/ortho.rs:88-94`). The page
  renders it as readout and never recomputes the position in JavaScript.
- Page control in the acquired mode. The reader moves the fractional
  position with the same gesture vocabulary the stack mode uses. The wheel
  accumulation and one-step-per-animation-frame discipline
  (`page.html:8902-8911`, `page.html:8952-8962`) drives the fractional
  index instead of whole-frame steps, and integer positions land exactly on
  stored slices. The control saturates at 0 and `dim - 1` as a UI bound.
  Saturation in the control is not a numeric clamp of the sample. The
  route's refusal stays the authority for anything that slips past it.
  The exact gesture-to-fraction step and whether an explicit numeric input
  joins it are Open question 1.
- Refusals inherited and named: a series that is not one volume, a series
  with fewer than two slices (`TooFewSlices`, `lib.rs:170-172`), unevenly
  spaced slices (`NonUniformSpacing`, `lib.rs:179-188`, applied at
  `lib.rs:1008-1014`), and an out-of-range or non-finite index
  (`PlaneOutOfRange`). A refused request keeps the last usable view
  (`docs/sprints/CURRENT_SPRINT.md:61`).
- Windowing unchanged from F-203: per sample through the one `LutChain`
  (`examples/folder-viewer/src/preview.rs:1749-1750`) with
  `LutChain::apply` on the `f32` value, bytes through `display_index`
  (`crates/ocelli-render/src/colour.rs:554`). The fractional sample is
  windowed as sampled, never rounded to a stored integer first. The plane's
  window does not blend between files. A Modality LUT Sequence refuses
  before construction, as F-203 rules (F-203-design.md:241-248).

Explicit non-goals:

- The per-frame stack mode is unchanged. It keeps whole-frame steps and the
  per-frame tools. F-261 adds no blending to `/preview`.
- F-246's in-plane interpolation selector is untouched. Its plan states
  "No orthographic or volume interpolation is introduced"
  (F-246-design.md:338-339). The between-slice blend is the volume's own
  trilinear read along the normal (`ortho.rs:236-285`), not an
  `Interpolation` mode (`crates/ocelli-render/src/interpolation.rs:16`).
- Fractional still indices on patient-named planes whose resolved still axis
  is not the volume's slice axis. F-203 resolves those still axes with an
  exact integer index mapping (F-203-design.md:292-312), and a fraction
  there would blend between pixels, not between slices.
- The remote route. It inherits F-203's cut: the wasm boundary exposes no
  volume or reslice surface (F-203-design.md:418-429), and F-261 adds none.
- Slabs, fusion and volume rendering (F-253, F-254, F-255, F-256).

Compatibility: existing S46 to S48 viewer workflows remain reachable and
unchanged. The stack route, window presets, links, marks and conformance
controls are not modified. A series that refuses the between-slice workflow
keeps its stack view with whole-frame steps.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Acquired-mode control in a cell, `page.html` | F-203's `POST /mpr` route, acquired mode with a fractional still index (F-203-design.md:200-206) | One request per animation frame through the `queueSlice` discipline (`page.html:8952-8962`), generation checked on reply | Plane grey painted via `paintGrey` (`page.html:7302`), the fractional index and patient position shown as readout |
| `POST /mpr` route, acquired mode, fractional index | `Volume::reslice` with `OrthoPlane::Axial { slice: f64 }` (`crates/ocelli-volume/src/ortho.rs:120`, `ortho.rs:42-46`) | Validation by `in_range` (`ortho.rs:225-232`), `PlaneOutOfRange` mapped to the named error reply, no allocation on refusal | `OrthoImage` with the plane's own `column_mm` and `row_mm` (`ortho.rs:68-81`) or a named refusal |
| Reply facts | F-203's plane post-pass, extended with the fractional index and the position from `voxel_world` (`ortho.rs:88-94`) | Computed in Rust from the same volume and spacing the plane was sampled with | The reply names index and patient position, the page prints them as readout |
| Windowing | One `LutChain` (`preview.rs:1749-1750`), `display_index` (`colour.rs:554`) | Same PS3.3 C.11 rules as F-203, per sample on the `f32` value | Grey bytes windowed per sample, no rounding of the fractional sample |
| Volume assembly and cache | `group_volumes` (`lib.rs:148`), `Volume::construct` (`lib.rs:605`), `VolumeCache` (`lib.rs:1113`) | F-203's single-flight, budget and revalidation rows, unchanged (F-203-design.md:501-503) | One cached volume per series, shared by integer and fractional requests |
| Uneven-spacing refusal | `prepare`'s gap check (`crates/ocelli-volume/src/lib.rs:1000-1014`) | Applies at construction, before any plane is sampled | `NonUniformSpacing { median, worst, index }` by name, stack view kept |
| More matrix and user docs | `more.html:158` row and the interpolation section (`more.html:285-301`), `use.html` | Status moves from "Not yet" to the delivered workflow with its limits | Single-viewer inventory names the workflow, local only, acquired plane only |
| Bench | F-203's planned `viewer.mpr_plane_step` subject (F-203-design.md:566-581) | The fractional step is the same workload with a fractional index, no new subject | No new performance axis claimed |

The owner of units is the provider. Millimetres are `f64` end to end in
`ocelli-volume` and `ocelli-pixel`. The slice index is unitless, one step
per stored slice. The page receives final grey bytes and a fact line and
never blends, rescales or reprojects anything.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Stack view of a local series in one cell | Reader switches the cell to the acquired mode with a fractional position | The cell shows the acquired plane at that position, one plane drawn from the cached volume | A series that refuses assembly (not one volume, uneven spacing, under two slices) keeps the stack view and the refusal is named |
| Acquired cell, fractional position change | Reader scrolls or steps the position | Next plane drawn at the new index, one request per animation frame batch, readout updates | Out-of-range index refuses `PlaneOutOfRange` (`ortho.rs:225-232`), the current plane stays |
| Acquired cell at the boundary | Position reaches 0 or `dim - 1` | Both bounds are valid positions and draw exactly (`ortho.rs:226` includes both ends) | The control saturates at the bounds. A request beyond them refuses `PlaneOutOfRange` and is never drawn clamped |
| Series with unevenly spaced slices | Between-slice position requested | Construction refuses `NonUniformSpacing` (`lib.rs:1008-1014`), the route names it | No fractional control acts on the series, the stack view stays whole-slice |
| Sample whose upper corner sits on a slice that has not landed | Fractional position on an incomplete volume | The sample is `PlaneSample::Absent` (`ortho.rs:59-66`), never a blend with zero, per the existing test (`crates/ocelli-volume/tests/ortho.rs:76-77`) | `Volume::construct` writes every slice (`lib.rs:605`), so a route-served volume is complete and the in-range fractional plane has zero `Absent` samples |
| Source or series changes while a fractional request is pending | Reply arrives late | The reply's generation no longer matches and is discarded before paint, per F-203's rows (F-203-design.md:484-485) | No stale fractional plane paints over the new source |
| Acquired cell returns to stack mode | Stack mode chosen while a fractional request is pending | The cell returns to the acquired-frame stack view, the late reply is discarded by generation (F-203-design.md:485) | Per-frame tools work again in the stack cell |
| Repeated request at the same fractional position | Same index requested again | Same reply semantics, the page may skip the request when the index is unchanged | No duplicate paint, no stale-actor leak |

Invariants spanning consumers: a fractional plane's samples are
patient-space samples of the one assembled volume, taken by
`Volume::sample_at` along the volume's own normal (`ortho.rs:236-285`), and
the position the readout names comes from the same volume geometry through
`voxel_world` (`ortho.rs:88-94`). The blend is linear in slice index, and
the assembly-time uniformity refusal (`lib.rs:1008`) is what makes
index-linear equal millimetre-linear within the 0.5 percent tolerance. A
consumer that needs the millimetre position reads the reply's fact, never a
page-side copy of the spacing.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Cached volume | F-203's `VolumeCache` ownership, single-flight per key inside one `acquire_round` permit (F-203-design.md:503) | `VolumeKey { series }` (`lib.rs:1104-1107`), unchanged | `Volume::construct` returned complete and ids re-checked, unchanged | F-203's rows govern. F-261 adds no new owned resource and no new cache input, because the fractional index changes which plane is read, not which volume is cached |
| One fractional plane reply | The `/mpr` route, staged grey plus the index and position facts | Request generation held by the page | Page paints the reply, `paintGrey` (`page.html:7302`) | Stale generation discards before paint. A refused index keeps the last plane. A repeat at the same index is the same reply, and the page may skip the request |
| Viewport cell mode | Page state, the cell's orientation mode | Cell, series and mode pair | First successful fractional plane paint in that cell | Refusal preserves the cell's previous view, stack or plane |

This story changes no ownership rule. The inputs that determine a cached
volume's validity are F-203's (the exact file id set, the decoded geometry,
the assemble refusals), and the fractional index is not one of them. The
commit point for a fractional view is the same paintGrey commit F-203
declares, and a refusal before it preserves the last usable plane or stack
view, matching the sprint rule that a refusal keeps the last good frame
(`docs/sprints/CURRENT_SPRINT.md:61`).

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Halfway blend. On the F-052 fixture volume (identity direction, origin `(10, 20, 30)`, spacing `[0.5, 2.0, 3.0]`, dims `[2, 2, 2]`, value `x + 10y + 100z`, `crates/ocelli-volume/tests/ortho.rs:3-5`), `reslice(Axial { slice: 0.5 })` blends each pixel's two slices equally: pixel `(c, r)` holds `c + 10r + 50`, so pixel `(1, 1)` holds `0.5 * 11 + 0.5 * 111` = 61 | New crate rows in `crates/ocelli-volume/tests/ortho.rs`, extending the existing file, hand-computed table in the file header | Sampling nearest instead of blending (11 or 111 at `(1, 1)`), or averaging the wrong pair of slices | implementation, ocelli-volume |
| AC2 | Weight order. Same fixture at `slice: 0.25`: pixel `(1, 1)` holds `0.75 * 11 + 0.25 * 111` = 36, and the position `voxel_world([1, 1, 0.25])` is `(10.5, 22.0, 30.75)` | Same crate row | Reversed weights, which read 86 at `(1, 1)`, invisible at the halfway point | implementation, ocelli-volume |
| AC3 | Absence is not zero. A fractional sample whose upper corner sits on a slice that has not landed is `PlaneSample::Absent`, never a partial blend with zero | The existing regression `an_absent_slice_is_not_stored_zero` stays green (`crates/ocelli-volume/tests/ortho.rs:58-80`, the `slice: 0.5` absent case at `ortho.rs:76-77`) | Treating the missing neighbour as value 0 and drawing a faded blend, or snapping to the one landed slice | implementation, regression suite |
| AC4 | Boundary. `slice: 0.0` and `slice: 1.0` (the last index, `dim - 1`) both draw exactly, because `in_range` includes both ends (`ortho.rs:226`). `slice: 1.5`, `slice: -0.5` and a non-finite index refuse `PlaneOutOfRange { axis: 2, index }` (`lib.rs:283-290`) before anything is allocated (`ortho.rs:118-120`) | Crate row for the two refusals and the two inclusive bounds, plus a route twin asserting the named error reply | Clamping an out-of-range position onto the last slice and drawing it, or accepting a non-finite index | implementation and integrated route |
| AC5 | Patient position of the fractional plane. On F-203's fixture N geometry (dims `[4, 3, 3]`, IPP of slice k `(0, 0, 10k)`, value `100k + 10j + i`, F-203-design.md:712), the acquired plane at index 0.5 reports the patient position `voxel_world([0, 0, 0.5])` = `(0, 0, 5.0)` and pixel `(2, 1)` holds `0.5 * 12 + 0.5 * 112` = 62. The file may carry SpacingBetweenSlices 5.0 as F-203's twin does, and the reported position is still 5.0 mm | Route test in F-203's planned `examples/folder-viewer/tests/mpr.rs` over posted DICOM bytes, citing PS3.3 C.7.6.2.1.1 and `lib.rs:3-7` | Taking the position from SpacingBetweenSlices, which reads 2.5 mm at index 0.5 on this fixture, or sampling in voxel index order while calling the result patient space, the sprint's defect class (`docs/sprints/CURRENT_SPRINT.md:61`) | implementation and integrated route |
| AC6 | Uneven spacing refuses. A candidate whose projected IPP gaps are 5 and 15 mm (median 10, worst 15, departure 5 above the 0.5 percent bound of 0.05 mm, `lib.rs:1000-1014`) refuses `NonUniformSpacing { median: 10, worst: 15, index: 1 }` at assembly. The route names the refusal and the stack view stays whole-slice | Crate fixture built in the style of `crates/ocelli-volume/tests/construct.rs:48-66`, plus a browser refusal case | Assembling anyway and blending index-linear across a 15 mm gap, or averaging adjacent file indices in JavaScript when the volume refused | implementation and integrated browser |
| AC7 | In-plane independence. Switching F-246's in-plane interpolation selector does not change the between-slice blend, and the between-slice control does not set the in-plane mode, per F-246's "No orthographic or volume interpolation is introduced" (F-246-design.md:338-339) | Browser case asserting the two controls move independently on one cell, with the readout values compared against the AC1 fixture values | Driving the blend from the interpolation selector, or labelling the fractional position as a "linear mode" of the frame path | integrated browser |
| AC8 | Control and batching. In the acquired mode the scroll gesture moves the fractional position with at most one request per animation frame (`page.html:8902-8911`, `page.html:8952-8962` pattern), integer positions land exactly on stored slices, and out-of-bounds gestures saturate at the control while the route still refuses anything beyond by name | Browser case with a permanent selector, asserting one plane request per frame batch and the exact values at integer stops | A request per wheel event, a page-side blend of two preview frames in JavaScript, or a silent numeric clamp past the last slice | integrated browser |
| AC9 | Windowing of the fractional sample. A two-slice fixture with container values 100 and 103 sampled at index 0.5 holds the fractional sample 101.5. With numeric window centre 101, width 5, LINEAR (PS3.3 C.11.2.1.2, `c'` = 100.5, `w'` = 4), `y = ((101.5 - 100.5) / 4 + 0.5) * 255` = 191.25 and the byte through `display_index` (`colour.rs:554`) is 191 | Crate row for the sample value, route row for the byte, in F-203's `mpr.rs` route test file | Rounding the sample half-up to 102 before windowing (byte 223.125 becomes 223) or flooring it to 101 (byte 159.375 becomes 159) | implementation and integrated route |
| AC10 | Lifecycle. A fractional request pending while the reader switches mode or source, then release and retry: the stale reply is discarded by generation, a refusal keeps the last plane, and retry draws the new position | Browser case joining F-203's planned `mpr.mjs` lifecycle sections (F-203-design.md:564-565) | A stale fractional plane painting after the switch, or a settled cache replying without revalidation | integrated browser |
| AC11 | Tiers. The acquired plane at a fractional index is identical on tiers A, B and C, because the plane is produced server-side in Rust with no GPU and no wasm surface (F-203-design.md:455, 687-697) | Tier observation on the resolved tier of the test host, and the declared forced-refusal control where one exists | A tier-conditional branch that changes the answer, or a counterfeit CPU fallback | external where the hardware is required, otherwise integrated |
| AC12 | Performance. The fractional plane step costs no more than the integer plane step in the measured batch, per the no-slowdown ruling | F-203's planned `viewer.mpr_plane_step` subject (F-203-design.md:566-581), release build, end-of-sprint batch | A debug-build timing, an unrun measurement claimed green, or a busy-host run passed off as the idle-host figure | external, end-of-sprint batch, open evidence on a busy host (`docs/sprints/CURRENT_SPRINT.md:65`) |
| AC13 | More status and docs. The `more.html:158` row names the delivered workflow, its limits (local route only, acquired plane only, refusal cases) and its evidence, and the interpolation section's between-slice paragraph (`more.html:299`) describes what is built | Single-viewer feature inventory and source-pinned matrix rows | Library-only capability passed off as viewer availability, or a text-only panel counted as the workflow | integration |

## Approach

The smallest implementation in terms of the transcribed source. The library
side is already landed by F-051 and F-052, so this story is a showcase
delivery over F-203's route:

1. Write the AC1 to AC4 crate rows first against the existing
   `ocelli-volume` API, in the existing `crates/ocelli-volume/tests/ortho.rs`.
   The provider already accepts a fractional slice index
   (`ortho.rs:42-46`, `ortho.rs:120`), so these rows are expected to pass
   immediately. If one fails, the defect is in the plan or the crate, and
   the plan stops for review before any viewer code. No tolerance changes
   and no new numeric rule is introduced.
2. After F-203 lands its route and page work, add the fractional still index
   to the acquired mode's request parsing, the `PlaneOutOfRange` mapping and
   the post-pass fact for index and patient position, in
   `examples/folder-viewer/src/serve.rs` beside F-203's route.
3. Add the acquired-mode fractional control to `page.html`, riding the
   existing wheel accumulation and animation-frame batching
   (`page.html:8902-8911`, `page.html:8952-8962`).
4. Add the browser cases to F-203's planned `mpr.mjs` lifecycle and refusal
   sections, and the AC7 independence case.
5. Update `more.html`, `use.html` and `docs/lld/viewport.md`.

Rejected alternatives:

- A page-side blend of two `/preview` frames in JavaScript. It re-creates
  pixel arithmetic outside Rust, which the allocation note refuses
  (`docs/sprints/allocation.json:5760`), and it would interpolate stored
  bytes after per-file windowing instead of volume values before it.
- Clamping an out-of-range position onto the last slice. The provider
  refuses (`ortho.rs:225-232`), and the refusal is the named boundary
  behaviour this plan adopts.
- A new "between" orientation mode beside acquired, axial, sagittal, coronal
  and oblique. The acquired mode at a fractional index is the same provider
  call with one field, and a separate mode would duplicate the plane
  request path F-203 already defines.
- Fractional indices on patient-named planes' in-plane axes. That is
  between-pixel blending, F-246's domain (F-246-design.md:338-339).
- New wasm exports for volume sampling on the remote route. It grows the
  module against the size budget and duplicates F-203's cut
  (F-203-design.md:587-590).

## Dependencies, write ownership and resources

Declared dependencies, `docs/sprints/BACKLOG.md:449`: F-203, F-246, F-051.
F-051 is done (`docs/sprints/BACKLOG.md:204`). F-203 and F-246 are
same-sprint and pending (`docs/sprints/CURRENT_SPRINT.md:15`), and
`/start-feature` requires them done before the consumer starts. F-203 is a
source dependency in the strict sense: the route, the post-pass, the page
controls and the browser case file this story extends are F-203's planned
artefacts and do not exist in the tree yet (`examples/folder-viewer/src/`
has no `mpr.rs` and `serve.rs` has no `/mpr` route at source tree
`410a747f4412b7bca8d157fe57f8b061fbce3aa9`). F-246 is a write-order
dependency on `more.html`: its plan rewrites the in-plane half of the
interpolation section (`more.html:285-301`) and this story rewrites the
between-slice half (`more.html:299`), so the two must not write the section
concurrently.

Files that cannot have concurrent writers: `serve.rs` (route table, F-203
then F-261), `page.html` (controls, F-203 then F-261), `more.html`
(F-246 then F-261), `crates/ocelli-volume/tests/ortho.rs` (F-052's file,
extended in place). No new exclusive resource: the route and volume cache
are F-203's, and the browser and GPU observation slot is the sprint's one
slot. No shader is touched and no ledger is written by this story.

## Verification and evidence reuse

Focused checks while implementing: the extended
`crates/ocelli-volume/tests/ortho.rs` rows, the route test rows in
`examples/folder-viewer/tests/mpr.rs`, and the browser cases in
`examples/folder-viewer/tests/browser/mpr.mjs`. The final required profile
runs once on the final staged integration tree, with the exact source,
binary, selected tests and direct exits recorded.

Evidence reuse: the AC1 to AC4 crate rows reuse the F-052 fixture volume
(`crates/ocelli-volume/tests/ortho.rs:3-5`) and the absence regression
(`ortho.rs:58-80`). The AC5 route row reuses F-203's fixture N
(F-203-design.md:712), so its identity is F-203's route test file. The AC6
fixture is new and built in the `construct.rs:48-66` style. No benchmark
subject is added. The AC12 performance row reuses F-203's planned
`viewer.mpr_plane_step` subject definition (F-203-design.md:566-581),
measured in the end-of-sprint batch on an idle host. A run on a busy host
is recorded as an observation, not a pass
(`docs/sprints/CURRENT_SPRINT.md:65`).

What invalidates evidence: any change to the fixture numbers, the route
request or reply contract, the refusal mapping or the page control after
the run, and any provider change in `ocelli-volume` that touches `reslice`,
`in_range` or the uniformity check. A missing idle-host measurement stays
an open evidence row with an owner and an acquisition prerequisite, never a
passed row.

## Boundary and tier

- wasm-bindgen: not touched. The local route needs no new export and the
  remote route stays cut with F-203's.
- Pixels across the boundary: no. The server returns final grey bytes and
  the facts, the page paints and prints them.
- Render-loop allocation: none. Plane requests are one per animation frame
  batch, the reply is allocated server-side outside any render loop, and
  `Volume::reslice` builds its sample buffer outside the page entirely
  (`ortho.rs:135-153`).
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): available, full. The plane is produced server-side in
  Rust with no GPU involved, so the answer is identical to the other tiers
  (F-203-design.md:687-691).
- Tier B (WebGL2): available, full, same answer, same reason.
- Tier C (CPU): available, full, same answer, same reason. The provider is
  CPU Rust on every tier, so D-07's unavailable case does not arise for
  this feature. Nothing here is refused by tier, and a tier-conditional
  difference in the answer is a defect (`docs/hld/05-rendering.md:20`).

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 and AC2. The F-052 fixture volume, existing in the tree (`crates/ocelli-volume/tests/ortho.rs:3-5`): identity direction, origin `(10, 20, 30)`, spacing `[0.5, 2.0, 3.0]`, dims `[2, 2, 2]`, stored value `x + 10y + 100z`. `reslice(Axial { slice: 0.5 })` blends the two slices equally, so pixel `(1, 1)` holds `0.5 * 11 + 0.5 * 111` = 61 and `voxel_world([1, 1, 0.5])` = `(10.5, 22.0, 31.5)`. At `slice: 0.25` pixel `(1, 1)` holds 36 and `voxel_world([1, 1, 0.25])` = `(10.5, 22.0, 30.75)`. Cites PS3.3 C.7.6.2.1.1 for the patient point of the plane and the sampler weights at `ortho.rs:246-276` | `crates/ocelli-volume/tests/ortho.rs`, extended |
| fixture | AC4 boundary. On the same fixture, `slice: 0.0` and `slice: 1.0` draw exactly, `slice: 1.5` and `slice: -0.5` refuse `PlaneOutOfRange { axis: 2, index }` (`lib.rs:283-290`), and a NaN index refuses the same way through `is_finite` (`ortho.rs:226`). Cites `ortho.rs:225-232` | same file |
| fixture | AC9 sample. A two-slice volume, dims `[1, 1, 2]`, spacing `[1, 1, 5]`, slice 0 container value 100, slice 1 container value 103, built with `place` in the style of `crates/ocelli-volume/tests/ortho.rs:60-61`. `reslice(Axial { slice: 0.5 })` holds 101.5 at the single pixel. The windowing byte 191 is asserted in the route test, not here | same file, byte row in `examples/folder-viewer/tests/mpr.rs` |
| fixture | AC6 uneven spacing. Three frames with IPP `(0, 0, 0)`, `(0, 0, 5)`, `(0, 0, 20)`, identity IOP, built in the style of `crates/ocelli-volume/tests/construct.rs:48-66`. Gaps 5 and 15, median 10, worst 15 at index 1, departure 5 above the 0.05 mm bound, so `Volume::construct` refuses `NonUniformSpacing { median: 10, worst: 15, index: 1 }` (`lib.rs:1000-1014`). Cites PS3.3 C.7.6.2.1.1, the projected-IPP spacing rule (`lib.rs:3-7`) and Table C.7-10 for PixelSpacing | `crates/ocelli-volume/tests/`, new row beside the construct tests |
| fixture | AC5 patient position. F-203's fixture N (F-203-design.md:712), acquired plane at index 0.5, pixel `(2, 1)` holds 62, the reply's position fact is `(0, 0, 5.0)`, and a file carrying SpacingBetweenSlices 5.0 does not move it. Cites PS3.3 C.7.6.2.1.1 and `lib.rs:3-7` | `examples/folder-viewer/tests/mpr.rs`, F-203's planned route test file |
| route | AC9 byte, AC4 named error reply, AC6 named refusal reply, the post-pass fact for index and position, generation discard for a stale fractional reply, and the repeat-at-same-index no-op | `examples/folder-viewer/tests/mpr.rs` |
| regression | AC3. The existing absence regression stays green, `crates/ocelli-volume/tests/ortho.rs:58-80` | existing suite |
| browser | AC7, AC8, AC10, the independence, batching and lifecycle cases with permanent selectors, joined to F-203's planned `mpr.mjs` | `examples/folder-viewer/tests/browser/mpr.mjs` |
| browser | AC6 refusal case, the stack view staying whole-slice with the named error | same file |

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
(`docs/lld/feature-availability.md`, "One declaration per feature"). No
other LLD file changes. `docs/lld/cache.md` is unchanged because the
fractional index is not a cache input, and `docs/lld/benchmarks.md` is
unchanged because no new subject is defined.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the delivery row at `more.html:158`
  moves from "Not yet" to the delivered workflow with its limits, and the
  between-slice paragraph at `more.html:299` is rewritten to describe what
  is built, including the refusal cases and the tier answer.
- `examples/folder-viewer/src/use.html`: new reader text for the
  between-slice control in the acquired mode. The file has no interpolation
  text today, so this is a new paragraph, not an edit of an existing one.

## Open questions

1. Control shape and step. Whether the acquired mode's fractional position
   is driven by the scroll gesture with a fixed step (0.5 proposed, so the
   halfway fixture is directly reachable), by an explicit numeric input, or
   both. Affects AC8 and AC13, not the numeric rows. Decision owner: the
   implementation design round. Consequence of deferral: the browser case's
   selector wording waits, nothing else.
2. Named-plane reach. Patient axial mode resolves its still axis to the
   volume's slice axis on an axially acquired volume, where the same
   fractional field would work unchanged. This plan scopes it out
   (Scope decision 3). Affects AC7's independence case only positively.
   Decision owner: the design review. Consequence of deferral: none, the
   mechanism is additive later.
3. The reply fact's exact field name and shape (index plus patient
   position, or position only with the index in the corner text). Affects
   AC5's route assertion. Decision owner: the implementation design round
   with F-203's post-pass owner. Consequence of deferral: the route test
   row waits for the name.
