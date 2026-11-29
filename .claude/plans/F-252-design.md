# F-252, Patient-space linked cursor in the showcase

**Status**: draft
**Epic ref**: E38.47
**Sprint**: S49
**Estimate**: 4w

Scheduling and one-viewer scope were authorized by the operator on
2026-11-08, and the operator started F-252 in S49 on 2026-11-29 (the lead
rulings of that date, at the end of this plan). The estimate is a
provisional lead engineering estimate, not measured capacity or a calendar
promise, and its reasoning is in "Approach as slices".

This plan is redesigned in place against the route F-203 delivered. It was
written against branch `work/f-252-glm-s49` at `f4ad43a0`, which carries
`sprint/s49` with F-203's volume worker integrated at `40cc0b87`. Every
`file:line` below was read on that tree. `page.html` has 16,227 lines and
moves under every same-sprint writer, so page functions are cited by name
beside the line. Rotation of the other viewports and oblique cells following
the cursor are F-293 (`docs/sprints/BACKLOG.md:462`) by the Q2 ruling of
2026-11-29, and are not in this story.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, line 20, verbatim:

```text
- **Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section 26, lines 20 to 28, verbatim:

```text
- No allocation in the render loop.

- One queue.submit() per frame.

- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

The pointer rule at line 26 is the one this story builds on: a cursor follows
the pointer, so its requests are batched once per animation frame and never
cross a boundary per event.

`docs/hld/13-core-types.md`, section 16, lines 22 to 48, verbatim:

```rust
// ocelli-core/src/space.rs
use core::marker::PhantomData;
/// CSS pixels inside a viewport element. Origin top-left, y increases down.
pub enum Canvas {}
/// DICOM patient coordinate system (LPS), millimetres.
pub enum World {}
/// Voxel indices within a volume. Origin at voxel (0,0,0).
pub enum Index {}
#[derive(Debug, PartialEq)]
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
// NOTE: derive(Clone, Copy) would add an S: Clone bound that the marker
// types do not satisfy. Implement by hand.
impl<S> Clone for Pt<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for Pt<S> {}
impl<S> Pt<S> {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, _s: PhantomData }
    }
}
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
    pub fn then<C>(&self, next: &Transform<B, C>) -> Transform<A, C> { /* ... */ }
}
```

DICOM PS3.3, fetched from dicom.nema.org on 2026-11-24 for this transcription
(the standard renders its equations as images, so the mapping below is the
algebraic form of the fetched definitions, and every quoted sentence is
verbatim from the fetched text).

PS3.3 C.7.6.2.1.1, the image plane mapping. The standard says the mapping of
an integer pixel location `(i,j)` to the reference coordinate system is
Equation C.7.6.2.1-1, computed from these terms, whose Where-clause is
transcribed verbatim:

```text
Pxyz  The coordinates of the voxel (i,j) in the Frame's image plane in units of mm.
Sxyz  The three Values of Image Position (Patient) (0020,0032). It is the
      location in mm from the origin of the RCS.
Xxyz  The Values from the row (X) direction cosine of Image Orientation
      (Patient) (0020,0037).
Yxyz  The Values from the column (Y) direction cosine of Image Orientation
      (Patient) (0020,0037).
i     Column integer index to the image plane. The first (entire) column is index zero.
Δi    Column pixel resolution of Pixel Spacing (0028,0030) in units of mm.
j     Row integer index to the image plane. The first (entire) row index is zero.
Δj    Row pixel resolution of Pixel Spacing (0028,0030) in units of mm.
```

In algebraic form the mapping is `Pxyz = Sxyz + Xxyz * Δi * i + Yxyz * Δj * j`,
and the standard adds two constraints, verbatim: "The row and column direction
cosine vectors shall be orthogonal, i.e., their dot product shall be zero." and
"The row and column direction cosine vectors shall be normal, i.e., the dot
product of each direction cosine vector with itself shall be unity."
`ImagePlane::index_to_world` implements exactly this mapping, with a unit
normal as a third column so the transform is invertible
(`crates/ocelli-pixel/src/image_plane.rs:197-204`, `:218-227`).

PS3.3 10.7.1.3, Pixel Spacing Value Order and Valid Values, verbatim:

```text
The first Value is the row spacing in mm, that is the spacing between the
centers of adjacent rows, or vertical spacing.

The second Value is the column spacing in mm, that is the spacing between the
centers of adjacent columns, or horizontal spacing.

All pixel spacing related Attributes shall have positive non-zero Values,
except when there is only a single row or column or pixel of data present, in
which case the corresponding Value may be zero.
```

`ImagePlane` keeps that order: `crates/ocelli-viewport/src/link.rs:9-10`
states it and `PixelSpacing::new` takes the row spacing first
(`crates/ocelli-pixel/src/image_plane.rs:82-87`, as F-203's "Scope, API and
compatibility" also records).

PS3.3 C.7.6.2 Table C.7-10, Pixel Spacing (0028,0030), verbatim: "Physical
distance in the patient between the center of each pixel, specified by a
numeric pair - adjacent row spacing (delimiter) adjacent column spacing in
mm." And Spacing Between Slices (0018,0088), verbatim: "Spacing between
adjacent slices, in mm. The spacing is measured from the center-to-center of
each slice." with "If present, shall not be negative, unless specialized to
define the meaning of the sign in a specialized IOD, e.g., as in the Section
C.8.4.15."

The slice spacing the volume crate uses, quoted from its one source,
`crates/ocelli-volume/src/lib.rs:5-8`:

```text
F-033 assembles a volume from decoded frames. Spacing comes from
`ImagePositionPatient` projected on the slice normal, DICOM PS3.3
C.7.6.2.1.1, and never from `SpacingBetweenSlices` or `SliceThickness`,
which are not read here at all.
```

The cornerstone3D 5.8.2 parity pin (D-11), for the behaviour this story
mirrors. The pin is confirmed by
`tools/oracle/node_modules/@cornerstonejs/tools/package.json:3`, read in the
main checkout because the worktree has no oracle install. Every line below
is in
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/ReferenceCursors.js`
unless another file is named.

- `class ReferenceCursors extends AnnotationDisplayTool` (`:14`), with the
  configuration defaults `shadow: true`, `preventHandleOutsideImage: false`,
  `displayThreshold: 5`, `positionSync: true` and `disableCursor: false`
  (`:17-23`).
- The pointer's world point is the event's `currentPoints.world` (`:35`),
  recomputed after a camera change as
  `viewport.canvasToWorld(this._currentCanvasPosition)` (`:128`), and the
  element under the pointer is recorded as `_elementWithCursor` (`:37`).
  Neither is clamped to the image.
- Every render syncs only the other elements:
  `if (this.configuration.positionSync && !isElementWithCursor)
  this.updateViewportImage(viewport)` (`:135-137`).
- The filter keeps the annotation only when
  `distance < this.configuration.displayThreshold` (`:275`), where
  `distance` is `planeDistanceToPoint(plane, worldPos)` against the
  viewport camera's plane (`:273-274`). `planeDistanceToPoint` is
  `Math.abs(numerator) / Math.sqrt(A * A + B * B + C * C)` unless signed
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/planar.js:38-43`).
- `updateViewportImage` (`:277-310`) scrolls a stack viewport to
  `getClosestStackImageIndexForPoint` (`:283`) only when
  `closestIndex !== viewport.getCurrentImageIdIndex()` (`:287-288`), and
  for a volume viewport reads the signed plane distance (`:297`), returns
  when `Math.abs(currentDistance) < 0.5` (`:298`), otherwise moves the focal
  point along the normal by that distance, with `const isInBounds = true`
  (`:304`), so the move is never bounded by the volume.
- The glyph is four segments around the point, `centerSpace` 20 and
  `lineLength` 5 on the element with the cursor and 7 and 7 elsewhere
  (`:186-191`).
- `getClosestStackImageIndexForPoint`
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getClosestStackImageIndexForPoint.js:5-59`)
  measures each image against its own plane normal and position
  (`:15-23`), starts from the current index (`:24-27`), walks up replacing
  on `distance <= closestStack.distance` (`:35`) and breaks on the first
  increase (`:39-41`), then walks down skipping an equal distance (`:47`)
  and replacing only on a smaller one (`:50`).

## What the specification does not cover

The HLD names no linked-cursor feature. `docs/hld/B-parity-surface.md:25`
counts "Tool classes | ~63" without naming the crosshair family or any of its
rules. Every rule this story needs is therefore a plan decision, each settled
by a lead ruling at the end of this plan:

1. Where the geometry runs (Q1 of 2026-11-29). A patient point, `Pt<World>`
   in millimetres, is the one value that crosses between the two sides. The
   native `POST /cursor` route answers stack targets. A new volume worker
   message, backed by new exports in `ocelli-wasm`'s volume module, answers
   MPR targets. This is F-203's own contract: "F-252's later cursor is to
   read positions from the worker's volume geometry, never from a page-side
   copy" (`.claude/plans/F-203-design.md:1058-1059`).
2. Projection (ruling 2 of 2026-11-23, design pass 1 ruling D2). The point is
   projected orthogonally onto each target plane, and the target shows it
   only while the absolute plane distance is strictly below
   `DISPLAY_THRESHOLD_MM`, 5.0, cornerstone's default.
3. Outside the target image (ruling 3 of 2026-11-23). Hidden, decided in Rust
   against the target's extent in page coordinates, edges included.
4. The stack wire (ruling 1 of 2026-11-23). A new `POST /cursor`. The
   `/link` body stays frozen.
5. MPR cells (ruling 4 of 2026-11-23, reshaped by Q1). From the start, every
   held MPR cell is a source and a target, through the volume worker.
6. Activation (Q3 of 2026-11-29). A toolbar toggle, off at every page open,
   so hovering never scrolls another viewport unless the reader turned it on.
7. Named-plane rounding, dead zone and edge (Q4 of 2026-11-29). Stated in
   Scope item 1 with fixture rows at each boundary in AC8.
8. Oblique cells and rotation (Q2 of 2026-11-29). An oblique target draws the
   cursor when the threshold admits it and refuses to follow by the name
   `oblique-fixed-centre`. Rotation is F-293.
9. The remote route. Settled by default, see "Open questions" item 1.

Differences from cornerstone3D 5.8.2's `ReferenceCursors`, each with its
evidence, as ruling 3 of 2026-11-23 requires:

- Display threshold. Adopted: strict `< 5.0` mm, `ReferenceCursors.js:20`
  and `:275`.
- Position sync. Adopted for stack targets and named MPR targets, as the
  `positionSync: true` default (`:21`), gated to the cells other than the
  one under the pointer (`:135-137`). It is part of the tool and has no
  separate control, because the default it mirrors is on.
- Dead zone. Adopted for MPR targets: no move while the absolute plane
  distance is below 0.5 mm (`:298`), tested before any rounding.
- Named-plane quantisation. A stated difference. cornerstone moves the focal
  point by the continuous distance (`:300-306`). F-203's named plane is held
  at a whole still index (`named_plane(volume, name, index: u32)`,
  `crates/ocelli-volume/src/ortho.rs:379-383`, and the worker refuses a
  fractional index, `crates/ocelli-wasm/src/volume.rs:2804-2806`), so the
  plane moves to the nearest whole index by the rule of Scope item 1, and
  after the move the point lies at most half that axis's spacing off the
  plane. The bound is the volume's own spacing, not a chosen number.
- Volume edge. A stated difference. cornerstone moves the camera with
  `isInBounds = true` (`:304`), so its plane can leave the volume. Here a
  rounded index outside `[0, extent - 1]` refuses the move by the name
  `edge` and the plane stays, per Q4.
- Outside-image behaviour. A stated difference. cornerstone ships
  `preventHandleOutsideImage: false` (`:19`). This plan hides the cursor
  when the projection falls outside the target, per ruling 3.
- Slice choice. A stated difference in method. cornerstone's walk breaks on
  the first increase (`getClosestStackImageIndexForPoint.js:39-41`), which
  assumes the list is in spatial order. This plan scans the whole list,
  ties to the highest index. On a spatially ordered list the two agree
  (AC2's rows are checked against the walk for every shown index). On a
  list that is not in spatial order the scan names the nearest slice and the
  walk can stop early, AC3's second row.
- Source point. Two stated differences. A stack source sends the page point
  `clampedImagePoint` produces (`page.html:10488-10495`), so a pointer
  beyond the image edge is clamped to it, where `canvasToWorld` is not
  clamped. An MPR source sends the integer plane pixel `volumeProbePixel`
  produces (`page.html:15371-15380`), and the worker emits that pixel
  centre's patient point through `ObliquePlane::pixel_world`
  (`ortho.rs:618-629`), the point F-203's readout cross already marks
  (`volumePoint`, `page.html:16080-16086`). The point differs from the
  continuous pointer by at most half a plane pixel on each display axis,
  half the facts reply's `columnMm` and `rowMm`, which the geometry states
  and nothing measures.
- Glyph. A stated difference, Open question 2. cornerstone draws a small
  four-arm glyph (`:186-191`) on every element, the source included. This
  plan draws F-088's `crosshairLines` and `referenceCursor`
  (`packages/core/src/crosshair.ts:38-67`) in each target, and nothing new in
  the source, which keeps the browser pointer and, when the reader turned it
  on, the existing pointer cross.
- `shadow: true` is a drawing style and is not adopted. `disableCursor:
  false` is adopted: the browser pointer is never hidden.

## Problem and reproducer

At source tree `f4ad43a0caaa00df4c25e13cdf158a9fb9c53191` (2026-11-29), open
the folder viewer, choose a 1 by 2 layout with an axial and a sagittal series
of one Frame of Reference, and move the pointer over the axial cell.
Expected: the sagittal cell marks where the pointer sits in patient space and
scrolls to the slice through it. Observed: nothing in the sagittal cell. The
same holds between the cells of F-203's MPR preset.

What the showcase has today:

- The local pointer cross, `#cross-h` and `#cross-v` (CSS at
  `page.html:407-415`, element at `:1047`), placed by `pointReadout`
  (`page.html:10529-10605`) in the cell under the pointer only, stack or MPR,
  behind the Pointer cross toggle (`showCross` at `page.html:1675`, its
  listener at `:4633-4637`, its tooltip at `:1369`). F-203's `volumePoint`
  feeds that cross on an MPR cell (`page.html:16080-16086`). This is the
  "local pointer crosshair" the allocation note names
  (`docs/sprints/allocation.json:5549`, "F-203 cursor remainder, beyond
  current reference lines and a local pointer crosshair"). F-252 keeps it as
  the source cell's marker.
- Reference lines: the `toggle-reference` button (`page.html:962`),
  `referenceButton` (`page.html:1528`), its tooltip (`page.html:1385`),
  drawing from `POST /link` (`examples/folder-viewer/src/serve.rs:642`,
  `link_route` at `serve.rs:2643-2648`) through
  `ocelli_viewport::link::reference_segment`
  (`crates/ocelli-viewport/src/link.rs:113`). An MPR cell is neither a link
  source nor a link target and is named with the reason `mpr`
  (`linkRequest`, `page.html:14638`, `:14651-14653`, `:14689-14697`).
- The F-088 functions `crosshairLines`, `referenceLines` and
  `referenceCursor` are exported from `packages/core/src/index.ts:351` and
  defined in `packages/core/src/crosshair.ts:38`, `:54` and `:57`. The page
  does not call them. It loads `@ocelli/core` through the import map
  (`page.html:7`) in `loadLibrary` (`page.html:9406-9415`).
- The More matrix row: `examples/folder-viewer/src/more.html:160`, F-252,
  "Reference lines work. Shared cursor is missing".

This is a story because the patient-space projection is geometry that must
run once in Rust, on each side of a boundary that already exists: the native
process rebuilds a stack plane from the token the page posts
(`plane_from_token`, `examples/folder-viewer/src/link.rs:81`), and the volume worker alone holds
an MPR cell's plane (`CellPlane`, `crates/ocelli-wasm/src/volume.rs:716-723`).
No route answers the question today.

## Scope, API and compatibility

In scope:

1. **`ocelli-volume`, the cursor rules and the MPR plane inverse.** Plain
   functions and two constants, no trait. Proposed signatures, final wording
   is a design-completion decision:

   ```rust
   // crates/ocelli-volume/src/sync.rs
   /// cornerstone3D 5.8.2 ReferenceCursors `displayThreshold`.
   pub const DISPLAY_THRESHOLD_MM: f64 = 5.0;
   /// cornerstone3D 5.8.2 ReferenceCursors volume dead zone.
   pub const DEAD_ZONE_MM: f64 = 0.5;

   /// Where a patient point sits against one plane: the orthogonal
   /// projection as a fractional pixel, first pixel centre 0, and the
   /// signed distance along the plane's unit normal.
   pub struct PlaneLocation { pub column: f64, pub row: f64, pub distance_mm: f64 }

   /// `distance_mm.abs() < DISPLAY_THRESHOLD_MM`.
   pub fn within_display_threshold(distance_mm: f64) -> bool

   /// The integer nearest `fractional`, the higher one on an exact half.
   pub fn nearest_index(fractional: f64) -> f64

   pub enum Follow { Kept, Moved(u32) }
   pub enum FollowRefusal { Edge, Unavailable }

   impl HeldPlane {
       /// The whole still index this held plane moves to for `point`.
       pub fn follow(&self, point: Pt<World>, extent: u32) -> Result<Follow, FollowRefusal>
   }

   // crates/ocelli-volume/src/ortho.rs
   impl ObliquePlane {
       /// The inverse of `pixel_world`.
       pub fn locate(&self, point: Pt<World>) -> Option<PlaneLocation>
   }

   /// The held still axis of one named plane and that axis's extent.
   pub fn named_hold(volume: &Volume, name: PlaneName, index: u32)
       -> Result<(HeldPlane, u32), VolumeError>
   ```

   The rules, each with its fixture in AC7 to AC10:

   - **`locate`** builds the three columns `row * column_mm`,
     `column * row_mm` and the unit `row x column`, the construction
     `ImagePlane::index_to_world` uses for a stack plane
     (`crates/ocelli-pixel/src/image_plane.rs:197-229`), and applies the
     inverse of that 3 by 3 matrix to `point - origin`. The first two
     components are `column` and `row`. `distance_mm` is
     `unit_normal . (point - origin)`. It returns `None` when the
     determinant is zero or not finite or any result is not finite.
     `pixel_world` (`ortho.rs:626-629`, through `patient_point` at
     `:691-696`) stays the one forward equation and is not rewritten, and a
     property row proves `locate(pixel_world(c, r))` returns `(c, r, 0)`.
   - **`nearest_index`** is the integer `k` nearest `f`, and on an exact
     half the higher one, written as `k = f.floor()` and `k + 1` when
     `f - k >= 0.5`. It is not `(f + 0.5).floor()`, which maps
     `0.49999999999999994` to 1, and not `f.round()`, which maps `-0.5` to
     `-1`. The tie direction is the stack rule's, highest index, so both
     sides name the higher slice on a tie.
   - **`follow`**, in this order: read the signed millimetre offset of
     `point` from the held plane through the private helper
     `index_through_point` already computes it with (`sync.rs:57-63`), so
     the dead zone compares the offset itself and not a product rebuilt
     from an index. If `offset.abs() < DEAD_ZONE_MM`, `Kept`. Otherwise
     `f = index + offset / spacing_mm` exactly as `index_through_point`
     returns it (`sync.rs:64`), `k = nearest_index(f)`. If `k < 0` or
     `k > extent - 1`, `Err(Edge)` and the plane stays. If `k` equals the
     held index, `Kept`. Otherwise `Moved(k)`. Every non-finite input or a
     zero normal or spacing is `Err(Unavailable)`, the cases
     `index_through_point` refuses (`sync.rs:42-56`).
   - **`named_hold`** resolves the still axis through the same private
     resolver `named_plane` uses (the `still` match at `ortho.rs:392-400`,
     extracted, not copied), so the axis a named cell holds and the axis it
     follows cannot disagree. The hold's anchor is `volume.voxel_world` of
     still index 0, its normal `volume.direction.col(still)`, its spacing
     `volume.spacing[still]` and its index the held index. The extent is
     `volume.dims[still]`. The direction columns are the orientation's row
     and column and the unit slice normal (`crates/ocelli-volume/src/lib.rs:1259`),
     so the normal is unit length.
   - **`within_display_threshold`** is the one threshold comparison both
     sides call. `ocelli_viewport::link` re-exports it with the two
     constants and `PlaneLocation`, as it already re-exports
     `FrameOfReferenceUid` from this crate (`link.rs:23-25`), so the rule
     exists once.

2. **`ocelli-viewport`, the stack cursor.** In `ocelli_viewport::link`,
   the section the LLD documents as "Linked viewports"
   (`docs/lld/viewport.md:355-360`):

   ```rust
   /// The orthogonal projection of `point` onto `plane` in its index
   /// space, first pixel centre 0, and its signed distance along
   /// `slice_normal`.
   pub fn locate_on_plane(point: Pt<World>, plane: &ImagePlane)
       -> Result<PlaneLocation, LinkError>

   /// The index into `stack` whose plane is nearest `point`, each slice
   /// measured against its own `slice_normal`, ties to the highest index.
   /// A `None` entry has no geometry and is skipped.
   pub fn nearest_slice_to_point(point: Pt<World>, stack: &[Option<ImagePlane>])
       -> Result<usize, LinkError>
   ```

   Both measure the plane distance as `slice_normal . (point - IPP)`
   through one private helper, the absolute value for the scan, so a stack
   plane's distance has one home. `locate_on_plane` reads the index back
   through `plane.index_to_world().inverse()`, the pattern
   `reference_segment` uses (`link.rs:149`). It refuses
   `LinkError::Degenerate` for a non-finite point or result and, before
   projecting, for a zero spacing on either axis, checked as
   `spacing.row_mm() <= 0.0 || spacing.column_mm() <= 0.0` exactly as
   `reference_segment` checks (`link.rs:121-124`), because
   `index_to_world` substitutes 1.0 for a zero spacing
   (`image_plane.rs:205-217`) and the inverse would read a millimetre value
   as an index. It does not reuse the `COPLANAR_DOT` admission of
   `closest_coplanar` (`link.rs:77-84`), because orthogonal planes, the
   primary cursor case, have dot 0. `nearest_slice_to_point` refuses
   `Degenerate` when no entry has a finite distance, an empty list
   included. Its tie rule deliberately differs from `closest_coplanar`'s,
   which keeps the lower index for a different question, IPP-to-IPP
   distance from a source plane (`link.rs:61-65`). The list entries are
   `Option` because a page list can carry `-` for an image without a plane
   token, and cornerstone skips an image with no plane metadata
   (`getClosestStackImageIndexForPoint.js:32-34`). The earlier draft's
   `project_point` and `plane_through_point` are dropped: the source point
   is composed by the route from existing providers, and no plane is moved
   through a point on the stack side.

3. **`POST /cursor`, the native route for stack targets.** A new module
   `examples/folder-viewer/src/cursor.rs`, beside `link.rs` rather than in
   it, so F-283's continuing writes to `link.rs` and this story do not
   share a file. It reuses `plane_from_token` (`link.rs:81`), `listed`
   (`link.rs:442`), `small_number` (`link.rs:432`), `common_frame`
   (`link.rs:238`) and `ImagePoint` (`examples/folder-viewer/src/value.rs:51-79`),
   made `pub(crate)` where they are private today. The route arm joins the
   table beside `("POST", "/link")` (`serve.rs:642-646`). The body grammar,
   ASCII lines joined by `\n`, one space between fields, refused whole on
   any departure, the discipline of `/link` (`link.rs:11-29`):

   ```text
   source <cell> <uid> <plane> <x> <y>
   point <uid> <x> <y> <z>
   target <cell> <shown> <uid> <plane> <uid> <plane> ...
   ```

   Exactly one `source` or `point` line comes first, then zero or more
   `target` lines, each `<cell>` at most once and never the source's.
   `source` is a stack source: `<x> <y>` are page coordinates in the source
   image, which the route converts with `ImagePoint::to_index` and
   `source.index_to_world().apply`, the HLD section 16 contract, into the
   patient point. `point` is an MPR source: the patient point the volume
   worker answered and the source residency's Frame of Reference UID, both
   forwarded unread by the page. A target line pairs a UID with every
   plane, mirroring `/link`'s target line (`link.rs:15`), and `<shown>` is
   the index the target shows into its own list. Every number field is
   parsed as `f64` and must be finite, because Rust's `f64` parse accepts
   `NaN` and `inf`. The longest number field is the longest text
   JavaScript's `String(number)` writes for a finite `f64`, which the
   implementer measures over the extreme values by test, as
   `FLOAT_FIELD_CHARS` is measured (`link.rs:44-47`), never guessed.

   Reply, JSON, targets in request order:

   ```text
   {"point":[<x>,<y>,<z>],"targets":[
     {"cell":<c>,"shown":<k>,"x":<px>,"y":<py>},
     {"cell":<c>,"shown":<k>,"refused":"<reason>"}]}
   ```

   `point` is present only after a `source` line, written with Rust's `{}`
   for `f64`, which prints the shortest text that parses back to the same
   value, and JavaScript's `JSON.parse` and `String` both round-trip it, so
   the point the worker receives is bit-identical to the one Rust computed
   (AC6's round-trip row). Per target, in this order: `frame-of-reference`
   when `same_frame_of_reference` (`link.rs:51-59`) is false between the
   source UID and `common_frame` of the target list, then
   `k = nearest_slice_to_point`, `shown` set to `k`, which the page treats
   as a move only when it differs from the request's `<shown>`
   (`ReferenceCursors.js:287`), then `locate_on_plane` against plane `k`,
   then `threshold` when `within_display_threshold` is false, then
   `outside` when the page point `ImagePoint::from_index` writes falls
   outside `[0, Columns] x [0, Rows]` of plane `k`, edges included
   (`value.rs:53-54`). A `degenerate` refusal covers every `LinkError`. A
   `threshold` or `outside` refusal still carries the new `shown`, so a
   target scrolls even where the cursor is not drawn, as cornerstone syncs
   before it filters (`:135-137` before `:275`). A `frame-of-reference`,
   `no-plane` or `degenerate` refusal arises before a slice is chosen and
   echoes the request's `<shown>`, so nothing moves across frames or on a
   failed projection. A `source` line whose `<plane>` is `-` answers every
   target `no-plane` and writes no `point`. The refusal names reuse `/link`'s words
   (`reason_of`, `link.rs:306-312`, and `answer`'s `frame-of-reference`,
   `link.rs:267-268`, and `no-plane`, `link.rs:270-275`) and add
   `threshold` and `outside`.

   The body cap, `CURSOR_BODY_CAP`, sits beside `LINK_BODY_CAP`
   (`serve.rs:4957-4962`) and is derived the same way from the grammar's
   longest lines, one source or point line and `CELLS` target lines, with
   its `const` assertions. It is enforced twice, as `/link`'s is: from the
   declared length in `parse_header`'s per-path arm beside the `/link` arm
   (`serve.rs:3953-3959`), before any body byte is read, and by the parse.

4. **The volume worker's `cursor` message, for MPR sources and targets.**
   New exports in `ocelli-wasm` only (decision D2), in
   `crates/ocelli-wasm/src/volume.rs` beside `volume_probe` (`:3825-3836`):

   ```rust
   /// The cursor from an MPR source pixel: the patient point of the cell's
   /// held plane pixel, its residency's Frame of Reference UID, and one
   /// fixed answer per target viewport.
   #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_cursor_cell))]
   pub fn volume_cursor_cell(handle: u32, viewport: u32, column: u32, row: u32,
       targets: &[u32]) -> Vec<u8>

   /// The cursor from a patient point a stack source produced, with the
   /// source's Frame of Reference UID as text, `-` when missing.
   #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = volume_cursor_point))]
   pub fn volume_cursor_point(x: f64, y: f64, z: f64, frame: &str,
       targets: &[u32]) -> Vec<u8>
   ```

   Both call one worker method. The residency gains the series' Frame of
   Reference UID at construct, from the grouped candidate
   (`crates/ocelli-volume/src/lib.rs:243`), where a missing UID already
   refuses the construct (`volume.rs:5996-6018`, code 24). Per target
   viewport, in this order:

   - `frame-of-reference` when `same_frame_of_reference` between the
     source UID and the target residency's is false. A cell source compares
     its own residency's UID with each target's. `-` or an empty text is
     `None`, which links nothing. A refusal here, or a `degenerate` from
     `locate` below, names no move.
   - `locate` on the cell's held geometry (`CellPlane.geometry`,
     `volume.rs:716-723`), which is an `ObliquePlane` for every mode
     (`resolve_plane`, `volume.rs:2830-2855`). `None` is `degenerate`.
   - The follow. A named cell, acquired, axial, sagittal or coronal, calls
     `named_hold` with the cell's held spatial index and then `follow`. An
     acquired cell's moved spatial index is mapped back to the staged
     stack position through the inverse of `stack_slice`
     (`volume.rs:589-595`, built at `:1310-1321`), because the page's
     acquired index is a stack position (`plane_draw`'s D6 mapping,
     `volume.rs:2092-2112`). An oblique cell answers the follow refusal
     `oblique-fixed-centre`, because `oblique_plane` is centred on the
     volume whatever the request (`ortho.rs:530-532`, `:569-574`) and the
     wire offers no centre (`volume_plane`, `volume.rs:3771-3778`).
     `Edge` is `edge`, `Unavailable` is `degenerate`.
   - The draw, against the plane the answer names: the moved plane for
     `Moved(k)`, whose in-plane `column` and `row` are those of the held
     plane because a named plane's origin moves only along the still axis
     (`named_plane`'s origin index, `ortho.rs:477-488`). A named cell's
     draw distance is the hold's own signed offset of `point`, through the
     same helper `follow` reads, at index `k` after a move and at the held
     index otherwise, so the dead zone and the threshold read one quantity.
     An oblique cell's draw distance is `locate`'s `distance_mm`. `threshold` when
     `within_display_threshold` is false, then `outside` when
     `column + 0.5` or `row + 0.5` falls outside `[0, width] x [0, height]`
     of the held plane, edges included. The `+ 0.5` is the page-pixel
     convention of `value.rs:43-49`, applied in Rust.

   Each answer echoes the target's residency id and the held plane's
   stamp, mode and index in the page's terms (`CellPlane.stamp`,
   `volume.rs:719-722`), so the page applies it only against the plane it
   was computed on. The reply is one fixed header, the point as three
   `f64` and the UID as at most 64 bytes (PS3.5 Table 6.2-1,
   `UID_MAX_CHARS` at `examples/folder-viewer/src/preview.rs:138-140`),
   then one fixed record per target. The layout is the implementer's,
   pinned by a host test, and parsed in `volume-worker.js` by exact length,
   as `parseFactsRecord` and `parseProbeRecord` parse theirs
   (`examples/folder-viewer/src/volume-worker.js:590-638`). No record
   carries a pixel.

   `volume-worker.js` gains one message kind, its exact key list in
   `REQUEST_KEYS` (`volume-worker.js:158`) beside `probe` (`:174`), and its dispatch
   arm (`dispatch`, `volume-worker.js:1076-1110`):

   ```text
   cursor { kind, id, source, targets }
     source   { kind: "cell", viewport, generation, series, column, row }
            | { kind: "point", x, y, z, frame }
     targets  [ { viewport, generation, series }, ... ]
   ```

   Each nested object is checked against its own exact key list, refused
   the F-230 way like every message (`refuseUnknownOptions`,
   `volume-worker.js:677`). Each cell
   is checked with `requireCell` (`:456`) and `checkedGeneration` (`:446`),
   and each series names its residency through `requireResidency`
   (`:900`), as `runProbe` does
   (`volume-worker.js:992-996`). The reply is
   `cursor { kind, id, ok, point?, frame?, targets }`, `point` and `frame`
   present for a cell source so the page can forward them to `/cursor`.
   The message lands no ring event, as a refused probe lands none
   (`volume-worker.js:73-79`), because a pointer's moves would flood the
   ring.

5. **The page.** All in `examples/folder-viewer/src/page.html`:

   - A toolbar toggle `toggle-cursor`, `aria-label="Linked cursor"`,
     `aria-pressed="false"`, beside the reference-line toggles
     (`page.html:962-964`), off at every page open and not a preference,
     with no key, and its sentence in the tooltip table beside
     `toggle-reference` (`page.html:1385`). Turning it off clears every
     cursor layer and bumps the cursor ticket.
   - Its own state, `cursorState = { on, busy, want, ticket }`,
     independent of `linkState` (`page.html:1793`), entered from the single
     `pointermove` listener (`page.html:4833`, `onPointerMove` at `:9854`),
     with its own one-request-per-animation-frame slot in the style of
     `schedulePreview` (`page.html:10232-10235`). One cursor exchange is in
     flight at a time. A newer pointer state replaces `want`.
   - The source is the cell under the pointer (`viewportAt`,
     `page.html:14140`). A stack source sends `clampedImagePoint`'s point
     with the displayed image's `frameUid` and `planeToken`
     (`page.html:14566-14575`). An MPR source sends `volumeProbePixel`'s
     integer pixel. A cell that is remote-owned (`remoteOwns`,
     `page.html:2557`), signal-displayed, in tile mode, empty, or an MPR
     cell without a residency is no source, and the layers clear.
   - The target set, stated once in one request builder: every shown cell
     (`shownViewports`, `page.html:14132`) other than the source that is not
     remote-owned, not signal-displayed and not in tile mode, and that
     shows either a stack image whose series is at most `FRAME_LIST_CAP`
     long (`page.html:1228`), sent with `linkList`'s cached list
     (`page.html:14577-14584`), or an MPR plane with a residency
     (`vp.mprResidency`) and facts (`vp.mprFacts`). It does not depend on
     any F-209 link state.
   - The exchange. A stack source posts `/cursor` with its stack targets,
     then, when MPR targets exist, queues the worker `cursor` message with
     the reply's `point` and the source UID it sent. An MPR source queues
     the worker `cursor` message, then posts `/cursor` with a `point` line
     built from the worker reply's `point` and `frame` and the stack
     targets. The worker message rides `volumeFlush`
     (`page.html:15510-15534`), the frame's one flush that already carries
     the plane, window and probe messages before the ring drain, so the
     volume worker still sees one batch per animation frame.
   - The moves. A stack target whose reply `shown` differs from what it
     shows is scrolled through `showIndex` (`page.html:6607`). A named MPR
     target's moved index goes through the same `showIndex`, whose MPR
     branch already sets `vp.mprIndex` and marks the plane dirty
     (`page.html:6620-6650`). For an acquired cell the worker's index is a
     staged stack position, and the page finds the series image holding it
     by lookup in `volumeStagePlan` (`page.html:15320-15329`), the inverse
     of `volumeStagedPosition`'s lookup (`page.html:15334-15345`), with no
     arithmetic.
   - The drawing. A new per-cell SVG layer, `.cursor-layer`, in viewport
     pixels, a sibling of `.mpr-wrap` in the cell template
     (`page.html:1020`), above the stage and above the plane canvas
     (`.mpr-wrap` is `z-index: 3`, `page.html:465-469`), with
     `pointer-events: none`. A stack target's reply point is placed through
     `imageToClient` (`page.html:10515-10526`), the layout transform the
     marks already use, and an MPR target's through a new
     `volumePlaneClient(facts, rect, x, y)`, the exact inverse of
     `volumeProbePixel`'s box mapping over the same plane canvas box and the
     same facts extent, with no floor because the reply carries the page
     pixel. Both then subtract the cell's box origin and call
     `crosshairLines` and `referenceCursor` with the cell's width and height.
     These two are the only page arithmetic, both display layout. The layer
     is cleared when the cell enters or leaves an MPR mode.
   - The commit rule. A reply is applied only while its ticket is the
     latest, and per target only while that target still shows what the
     request carried: for a stack target the `loadToken` and `viewIndex` the
     `/link` targets already snapshot (`page.html:14711`), for an MPR target
     the generation and residency id (`volumePlaneReply`,
     `page.html:15963-15966`) and the echoed stamp. A target whose answer
     names a move draws its cursor only once that move has landed, the
     stack target's new image painted or the MPR target's matching facts
     reply accepted, and a refused move clears that target's cursor, so the
     cursor never sits on a plane the cell does not show.
   - The follow refusals are named in the target cell in words,
     `oblique-fixed-centre` as "This oblique plane does not follow the
     cursor yet." and `edge` as "The cursor is beyond this volume.", never
     silent. The wording is final at implementation and lands in `use.html`.

6. **Documents and the bench subject.** `more.html`, `use.html`, `README.md`,
   and one new subject in `tools/bench/subjects.json` with its runner,
   listed under "Verification and evidence reuse".

Explicit non-goals:

- Rotation by dragging a crosshair, a rotated or rolled plane, and an oblique
  cell following the cursor. F-293 (`BACKLOG.md:462`) lands the
  `ocelli-volume` oblique provider with a centre and a roll they need.
- Slab-thickness handles and the dedicated rotation-handle widgets of
  `CrosshairsTool`. Slabs are F-253 (`BACKLOG.md:443`).
- The remote DICOMweb route, Open questions item 1.
- Cursor persistence, a key binding, readout changes and any new annotation.
- A separate demo page, refused by the operator's one-viewer ruling.
- Any JavaScript geometry. Ruled out by name: a page-side UID comparison, a
  page-side projection or distance, a page-side half-pixel offset, a plane
  index rounded or stepped in JavaScript, and any angle written into
  `vp.mprHorizontal` or `vp.mprVertical` by the cursor.

Compatibility: the `/link` request and reply are frozen, and F-283's
multi-source grammar (`link.rs:11-29`, landed in `d87c99b4`) is not touched.
F-203's message contract keeps every existing kind and record unchanged and
gains `cursor` only. While the toggle is off, nothing in the page changes:
no request is built, no cell scrolls on hover, and every existing suite is
the regression. While it is on, a stack target scrolls and a named MPR
target steps under the cursor's own ticket. When linked scroll is also on,
`/link` and `/cursor` can both name a move for one target in one frame. Each
applies under its own ticket, the later-applied one wins that frame, and the
next pointer frame recomputes. An MPR cell still refuses `/link` by name
while it is a cursor source and target.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Pointer move over a stack cell, toggle on | `POST /cursor` (new, `cursor.rs`), composing `ImagePoint::to_index`, `ImagePlane::index_to_world`, `same_frame_of_reference`, new `nearest_slice_to_point`, `locate_on_plane`, `within_display_threshold` | The cursor's own animation-frame slot and ticket, entered from `onPointerMove` (`page.html:9854`) | `point`, and per stack target `shown` plus a page point or a named refusal |
| Pointer move over an MPR cell, toggle on | New `volume_cursor_cell`, the worker's `cursor` message with a cell source, composing `ObliquePlane::pixel_world` (`ortho.rs:626`), new `locate`, `named_hold`, `follow` | The same slot, the worker message riding `volumeFlush` (`page.html:15510`) | `point` and `frame`, and per MPR target a page pixel or a named refusal, plus a follow answer |
| MPR targets of a stack source | New `volume_cursor_point`, the `cursor` message with a point source | After the `/cursor` reply, same ticket | Per MPR target as above |
| Stack targets of an MPR source | `POST /cursor` with a `point` line | After the worker reply, same ticket | Per stack target as above |
| Stack target scroll | Existing `showIndex` (`page.html:6607`), decode and paint unchanged | Only when `shown` differs from what the target shows | The target shows slice `k` |
| Named MPR target step | Existing `showIndex` MPR branch (`page.html:6620-6650`), then the existing `plane` message and `volume_plane` (`volume.rs:3771`) | Only on `Moved(k)`, acquired `k` already a stack position | The cell shows plane `k`, under F-203's tier rows |
| Cursor drawing | `crosshairLines`, `referenceCursor` (`crosshair.ts:38`, `:57`) on the new `.cursor-layer` | Display layout only, `imageToClient` and `volumePlaneClient` | Lines and point in each admitted target |
| Linked scroll, reference lines, slice intersection, overlay grid | Existing `/link` (`serve.rs:642`), unchanged | Frozen contract | Unchanged |
| F-203 probe, readout and pointer cross | Existing `probe` message and `pointReadout`, unchanged | Not shared with the cursor | Unchanged |
| More, Use book, README | `more.html:160`, `use.html:854`, `README.md:429-476` | Viewer availability, not library availability | Rows and sentences naming the limits and F-293 |

Units and conversion ownership. The page owns page coordinates, the integer
plane pixel it already computes, and display layout. Rust owns everything
else: the half-pixel conversions (`ImagePoint` on the native side, the
`+ 0.5` in the worker), the patient point, every distance, the threshold,
the nearest slice, the dead zone, the rounding rule, the edge, the
Frame of Reference comparison and the image-membership decision. The
patient point and the UID text are carried by the page between the two
replies without being read. The F-088 functions keep only their
viewport-membership rule for the drawing (`crosshair.ts:18-31`) and decide
nothing about the target image.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Toggle off | Pointer moves anywhere | Nothing is built or sent, no cell scrolls or steps | Every layer stays empty |
| Toggle off to on | Click | `cursorState.on` true, next pointer frame builds a request | No request until the pointer moves |
| Toggle on to off | Click | Ticket bumped, every `.cursor-layer` cleared | Late replies are dropped by ticket, no move is applied |
| Stack source, stack target | Pointer frame | `/cursor` answers, the target draws and scrolls to `shown` when it differs | `frame-of-reference`, `degenerate`, `threshold`, `outside` per target, the target's layer cleared, the scroll still applied |
| Stack source, MPR targets | `/cursor` reply then worker reply | Each named target draws and steps on `Moved(k)` | Per-target draw refusal, follow refusal `edge`, `oblique-fixed-centre` or `degenerate`, plane kept |
| MPR source | Pointer frame | Worker reply first, then `/cursor` for stack targets with the forwarded point | As above per side |
| MPR target, offset below 0.5 mm | Same | `Kept`, plane unchanged, draw decided against it | None |
| MPR target, rounded index outside the extent | Same | `edge` named in the cell, plane kept | Draw decided against the kept plane |
| Target changed mid-flight through `/link`, linked scroll, the reader, a mode change or a series replace | Late reply | That target's answer dropped by `loadToken` and `viewIndex`, or generation, residency and stamp | No stale cursor and no stale move |
| Newer pointer state while busy | Pointer frame | `want` replaced, sent after the in-flight exchange ends | The in-flight reply applies only if still the latest ticket |
| Move named, then the move refuses | Plane refusal or paint failure | That target's layer cleared, F-203's refusal sentence as today | The cell keeps its last plane or image |
| Worker trap mid-exchange | `trap` reply | F-203's respawn path runs (`volumeTrap`, `page.html:16145`), generations bump, the exchange ends, `busy` clears | The next pointer frame starts a fresh exchange |
| Pointer leaves every eligible source | Pointer frame | Every layer cleared, no request | None |
| Linked scroll on, both routes move one target | Both replies | Each under its own ticket, later-applied wins that frame, the next frame recomputes | Neither blocks the other's slot |

Invariant spanning consumers: one patient point per pointer state, computed
once in Rust on the source's side, and every target, stack or MPR, either
draws from that one point or draws nothing. No target recomputes the point.
The cursor's state, ticket and slot are not shared with `linkState` or with
F-203's per-cell dirty flags beyond the plane step the move itself requests.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Cursor exchange | `cursorState`, entered from `onPointerMove`, one slot per animation frame | One ticket per exchange, bumped at each send and at toggle off | The reply applied under the latest ticket with each target unchanged | A refusal or a dropped reply leaves that target's layer cleared, the next pointer frame is a fresh exchange. An identical pointer state yields an identical reply and repaints the same segments |
| `.cursor-layer` content | The page drawing through the F-088 functions | Redrawn whole per applied answer | The SVG repaint | A repeated answer repaints identical nodes |
| Stack target scroll | `showIndex` | The target's `loadToken` | The new image painted | A move equal to the shown index is not issued, so a repeated answer is a no-op |
| MPR target step | `showIndex` MPR branch, the existing `plane` message | The cell's generation and the plane stamp | The matching facts reply accepted (`volumePlaneReply`) | A refused plane keeps the last plane (F-203), the cursor is not drawn on it. `Kept` issues no message |
| `/cursor` geometry | `cursor.rs`, stateless per call | None between requests | The JSON reply written | Refused whole on a malformed body, per-target refusals otherwise |
| Worker cursor answer | The worker method behind the two exports, reading the cell table and residencies only | None between calls, the residency id and stamp echoed | The reply posted | Writes no cell, plane, window or ring state. A refused target answers its refusal, the others still answer |

No device, GPU resource, buffer or canvas is created by this story. The only
new long-lived field is the residency's Frame of Reference UID, written at
construct and dropped with the residency.

## Numbered acceptance inventory

Geometry fixtures use power-of-two spacings so every value below is exact in
binary `f64`, and each row is hand-computed here from PS3.3 C.7.6.2.1.1 and
10.7.1.3 (transcribed above), not from code output. The stack fixture S is:
source Columns 4, Rows 3, IOP `1\0\0\0\1\0`, PixelSpacing `0.5\2` (row
spacing 0.5, column spacing 2.0), IPP of slice `k` `(0, 0, 4k)` for k 0 to 2,
source plane slice 1, IPP `(0, 0, 4)`. Target T1 is one sagittal plane, IPP
`(6, 0, 8)`, row cosine `(0, 1, 0)`, column cosine `(0, 0, -1)`, PixelSpacing
`0.5\2`, Columns 8, Rows 20, so its normal is
`(0,1,0) x (0,0,-1) = (-1, 0, 0)`. The volume fixture V is: dims `[4, 4, 5]`,
spacing `[0.5, 0.5, 2.0]`, origin `(0, 0, 0)`, identity direction, so voxel
`(i, j, k)` is `(0.5i, 0.5j, 2k)`. On V, axial at `k` has origin `(0, 0, 2k)`,
row `(1,0,0)`, column `(0,1,0)`, both steps 0.5, 4 by 4, hold normal
`(0,0,1)`, spacing 2, extent 5. Sagittal at `i` has origin `(0.5i, 0, 8)`,
row `(0,1,0)`, column `(0,0,-1)` (the flip of `ortho.rs:428-429`, so
superior is at the top), column step 0.5, row step 2.0,
4 by 5, unit normal `(0,1,0) x (0,0,-1) = (-1,0,0)`, hold normal `(1,0,0)`,
spacing 0.5, extent 4. These follow `named_plane`'s rules at
`ortho.rs:385-500` worked by hand.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Stack projection, PS3.3 C.7.6.2.1.1 and 10.7.1.3. Source page point `(2.5, 1.5)`, `to_index` `(2, 1, 0)` (`value.rs:67-69`), world `(0,0,4) + (1,0,0)*2.0*2 + (0,1,0)*0.5*1 = (4, 0.5, 4)`. On T1, `p - IPP = (-2, 0.5, -4)`, `i = 0.5 / 2.0 = 0.25`, `j = 4 / 0.5 = 8`, distance `2`, page `(0.75, 8.5)`, inside 8 by 20, drawn | `crates/ocelli-viewport/tests/cursor.rs`, new, cites PS3.3 C.7.6.2.1.1 and 10.7.1.3, plus the route row composing the same point from page `(2.5, 1.5)` | The full swap, row cosine by PixelSpacing[0] and column cosine by PixelSpacing[1] on both planes, gives world `(1, 2, 4)`, distance exactly 5 and so `threshold`, or page `(4.5, 2.5)` if its threshold is also wrong. Both cosines by the column spacing give world `(4, 2, 4)` and page `(1.5, 2.5)`. The row asserts `(0.75, 8.5)` drawn | implementation, `ocelli-viewport` and route |
| AC2 | Nearest slice and tie, PS3.3 C.7.6.2 Table C.7-10. Axial stack at z 0, 10, 20 with Spacing Between Slices 5. Point z 10 names 1, where the tag gives `10/5 = 2`. Point z 5 ties 0 and 1 and names 1. Point z 15 ties 1 and 2 and names 2. Worked against the walk for shown index 0, 1 and 2: each names the same index (`getClosestStackImageIndexForPoint.js:35`, `:47`) | Same file | The tag-derived index, a tie to the lower index, or reuse of `closest_coplanar`'s IPP-to-IPP distance (`link.rs:85-93`) | implementation |
| AC3 | Discriminating stacks. Row 1: z 0, 10, 30, 40, point z 30 names 2, where the tag gives 6 (out of range), the first gap gives `30/10 = 3` and the median of 10, 20, 10 gives 3. Row 2, the stated method difference: the list z 0, 30, 10, 20 not in spatial order, point z 10, shown 0. The scan names 2 (distance 0). The walk from 0 stops at index 1's increase (20 against 10) and names 0. Row 3: a list with a `None` entry is skipped, and an all-`None` list is `Degenerate` | Same file | Uniform-spacing choices, an early break that assumes spatial order, or a `None` entry read as distance 0 | implementation |
| AC4 | Stack threshold, `ReferenceCursors.js:275`. Source S and target T1, page y 1.5 throughout. Page x 1.125: `i 0.625`, world x 1.25, distance 4.75, drawn. Page x 1.0: `i 0.5`, world x 1.0, distance exactly 5.0, `threshold`. Page x 0.5: world x 0, distance 6, `threshold` | Same file through `within_display_threshold`, and one route row | No threshold, `<=` in place of `<` (the 5.0 row goes red), or a threshold in the page | implementation |
| AC5 | Stack membership and refusals. T2 as T1 with IPP `(6, 0, 7.75)` and Rows 8: AC1's point gives `j = 3.75/0.5 = 7.5`, page y exactly 8.0, inside, drawn at `(0.75, 8.0)`. T3 as T1 with Rows 8: `j = 8`, page y 8.5, `outside`. A zero spacing on either axis of either plane is `degenerate` before projecting, with a one-row target that would otherwise return a millimetre value read as an index (`image_plane.rs:205-217`). A non-finite point is `degenerate` | Route rows for `outside`, crate rows for `degenerate` | A page-side inside test, an exclusive edge, or a zero-spacing projection read as an index | implementation, route |
| AC6 | The route. A target with a different or missing UID is `frame-of-reference` (`link.rs:51-59`). A body with two source lines, a target naming the source cell, a repeated cell, a non-finite or `NaN` number, an over-long field, or a non-ASCII byte is refused whole. A body over `CURSOR_BODY_CAP` is refused from its declared length before any body byte is read, and one byte under is parsed. The `point` field round-trips bit-identically: a source page point whose world coordinate has no short decimal form, such as page x 0.65 on S, is echoed, parsed with `JSON.parse`, re-sent on a `point` line written with `String(x)`, and the route reads back the same three `f64` bit patterns and answers the same projection. `/link` replies are unchanged | Route rows beside the F-209 `/link` rows in `examples/folder-viewer/tests/preview.rs` (`:4350`, the `exchange` harness at `:4664`) | A page-side UID test, a body read before its cap is checked, `NaN` accepted because Rust parses it, a point printed with fixed decimals that no longer round-trips | implementation, route |
| AC7 | MPR inverse, PS3.3 C.7.6.2.1.1. On V, axial `k = 2` pixel `(1, 3)`: `pixel_world` gives `(0,0,4) + 1*0.5*(1,0,0) + 3*0.5*(0,1,0) = (0.5, 1.5, 4)`. `locate` on sagittal `i = 2`, origin `(1, 0, 8)`: `p - origin = (-0.5, 1.5, -4)`, `column = 1.5/0.5 = 3`, `row = 4/2 = 2`, `distance = (-0.5)(-1) = 0.5`. Property rows: `locate(pixel_world(c, r))` is `(c, r, 0)` on axial and sagittal planes of V for the four corners. A plane with a zero `column_mm` is `None` | `crates/ocelli-volume/tests/cursor.rs`, new | A `locate` that swaps `column_mm` and `row_mm` gives `column 0.75`, `row 8` here. One that takes the column cosine with the wrong sign reads `row -2` | implementation, `ocelli-volume` |
| AC8 | Follow on a named plane, the Q4 rule, PS3.3 C.7.6.2.1.1 for the plane, `ReferenceCursors.js:298` for the dead zone. Sagittal held at `i = 2` (x 1.0), spacing 0.5, extent 4, points `(x, 1.5, 4)` so the in-plane answer is `column 3`, `row 2` throughout, offset `x - 1`, `f = 2 + 2(x - 1)`. x 0.75: offset 0.25, `Kept` (dead zone). x 0.5: offset exactly 0.5, not in the dead zone, `f = 1`, `Moved(1)`. x 0.25: `f = 0.5`, tie, `Moved(1)`. x -0.25: `f = -0.5`, tie, `Moved(0)`. x -0.375: `f = -0.75`, nearest -1, `edge`, kept at 2. x 1.625: `f = 3.25`, `Moved(3)`. x 1.75: `f = 3.5`, tie to 4, which is the extent, `edge`, kept. Axial held at `k = 2` (z 4), spacing 2, point `(0.5, 1.5, 4.75)`: offset 0.75, `f = 2.375`, nearest 2, `Kept`. `nearest_index` directly: `0.49999999999999994` is 0, `0.5` is 1, `-0.5` is 0, `2.5` is 3 | Same file, plus `nearest_index` unit rows | `<=` in the dead zone (x 0.5 stays `Kept`), round half to even or half down (x 0.25 names 0), `f64::round` (x -0.25 names -1 and refuses), `(f + 0.5).floor()` (`0.49999999999999994` names 1), an inclusive upper edge (x 1.75 moves to 4), rounding before the dead zone | implementation, `ocelli-volume` |
| AC9 | MPR draw rules. Axial held at `k = 2`, point `(0.5, 1.5, 20)`: offset 16, `f = 10`, `edge`, distance 16, `threshold`. Point `(0.5, 1.5, 9)`: offset 5, `f = 4.5`, tie to 5, `edge`, kept, distance exactly 5, `threshold`. Axial held at `k = 4` (z 8), point `(0.5, 1.5, 12.75)`: offset 4.75, `f = 4 + 2.375 = 6.375`, nearest 6, `edge`, kept, distance 4.75, drawn at page `(1.5, 3.5)`. Sagittal at `i = 2`, point `(1, 1.75, 4)`: `column 3.5`, page x exactly 4.0, the width, inside, drawn. Point `(1, 2.0, 4)`: page x 4.5, `outside`. After a move the distance is read against the moved plane: AC8's x 0.25 draws at distance 0.25 | Worker host rows in `crates/ocelli-wasm/src/volume.rs` tests over V, beside the crate rows | A threshold against the old plane after a move, `<=` at 5, an exclusive right edge, or the half pixel added in the page | implementation, `ocelli-wasm` |
| AC10 | Oblique. On V, oblique `0, 0` over axial: centre index `(1.5, 1.5, 2)`, world `(0.75, 0.75, 4)`, spacing 0.5, `odd_sample_count(1.5, 0.5)` is 4 then 5, origin `(-0.25, -0.25, 4)` (`ortho.rs:544-611`). As a target, point `(0.75, 0.75, 6)`: `column 2`, `row 2`, distance 2, drawn at `(2.5, 2.5)`, follow `oblique-fixed-centre`, plane unchanged. As a source, pixel `(2, 2)` gives `(0.75, 0.75, 4)`, and an axial target held at `k = 1` (z 2) answers `f = 2`, `Moved(2)`, page `(2.0, 2.0)` | Worker host rows | An oblique target silently not drawn, an oblique that follows by changing its angles, or an oblique source refused | implementation, `ocelli-wasm` |
| AC11 | The worker export. An acquired cell over a series staged in reverse, stack position `p` holding spatial slice `4 - p` of 5, held at stack position 2: a point that moves it to spatial 1 answers stack position 3. A target residency of UID `2.25.203` and a source of `2.25.777` or `-` answer `frame-of-reference`. Each answer echoes the residency id and the stamp. The record length is fixed and pinned. `volume-worker.js` refuses an unknown key on the message, on `source` and on each target, refuses a stale generation, and parses by exact length | Host tests in `volume.rs`, worker rows in `examples/folder-viewer/src/volume-worker.test.ts` | The spatial index sent as the acquired stack position (the cell would draw spatial 3), a page-side UID test, a record that grows silently | implementation, `ocelli-wasm` and worker |
| AC12 | Activation, Q3. At page open the toggle is off and pressed false. Moving the pointer over a stack cell beside a same-frame stack and over the MPR preset scrolls and steps nothing and posts no `/cursor` and no worker `cursor` message. On, the cursor appears. Off again, every layer clears and a reply in flight is dropped | `examples/folder-viewer/tests/browser/cursor.mjs`, new, counting requests through the page's network and worker hooks | An always-on cursor, a toggle that leaves a layer drawn, or a late reply applied after off | integrated browser |
| AC13 | Stack to stack in the canonical viewer: a 1 by 2 layout, axial and sagittal synthetic series of one frame, written by the test as `link.mjs` writes its own (`tests/browser/link.mjs:10-14`). The target draws the lines and point at the reply's page point and scrolls to the named slice | `cursor.mjs` | A JavaScript projection, a text-only readout, a detached demo control | integrated browser |
| AC14 | Lifecycle. Pointer frames faster than replies leave one exchange in flight. A late reply under an old ticket is dropped. A target whose shown slice, mode, series or generation changed mid-flight draws nothing stale and is not moved. A refused MPR move leaves that cell's layer empty | `cursor.mjs` lifecycle section | A late reply overwriting a newer state, an answer applied to a changed plane, a cursor drawn on a plane the cell refused | integrated browser |
| AC15 | MPR preset, the 3 by 1 layout of F-203 (`F-203-design.md:1031`, `mpr-preset` at `page.html:960`, its listener at `:16206-16210`). The pointer over the axial cell draws in the sagittal and coronal cells and steps them through the point, subject to the threshold, the dead zone and the edge. One cell switched to oblique draws and names `oblique-fixed-centre` | `cursor.mjs` rows over a runner-written volume series | A stack-only cursor, an MPR cursor computed in JavaScript, an oblique that is silently skipped | integrated browser |
| AC16 | Mixed directions in a 2 by 2 layout, three MPR cells and one stack cell of the same frame. Stack source: the MPR cells draw and step. MPR source: the stack cell scrolls to AC2's nearest slice and draws | `cursor.mjs` | A cursor that works only within one side, or an MPR source that never reaches `/cursor` | integrated browser |
| AC17 | Independence. With the toggle on, an MPR cell still refuses `/link` by name (`mpr`) while it is a cursor source and target, and the cursor works with no F-209 link set | Existing `link.mjs` and `mpr.mjs` rows for the refusal, `cursor.mjs` for the cursor | Coupling the cursor to `linkState` or to any link result | integrated browser |
| AC18 | Target-set rule: empty cell, remote-owned cell, signal cell, tile-mode cell, an MPR cell without a residency, and a series over `FRAME_LIST_CAP` are neither source nor target. The request builder, `volumePlaneClient` and the acquired lookup are pure page functions | `examples/folder-viewer/src/page-cursor.test.ts`, new, the extraction harness of `page-volume.test.ts:26-40` | A remote cell posted to `/cursor`, a page that floors the reply pixel, an acquired index treated as an image index | implementation, `packages` gate |
| AC19 | Regression. `link.mjs`, `window-link.mjs` with its `--browser` variant, `mpr.mjs` and every other `viewer-browser` suite pass on the final tree, and the F-203 host suites under `--features volume-worker` pass | Existing suites | The cursor layer breaking reference lines, linked scroll, window link or MPR | integration |
| AC20 | Documents: the More F-252 row, the `use.html` paragraph and the README toolbar list state the viewer behaviour, the toggle, its default, the refusals, the oblique gap against cornerstone with F-293, and the remote cut | Single-viewer inventory rows | Library status passed off as viewer availability, the oblique gap or the remote cut left unstated | integration |
| AC21 | Tier answer, "Boundary and tier". The browser rows record the tier the run resolves and claim no other | `cursor.mjs` records the tier, declarations in `docs/lld/feature-availability.md` | A tier branch that draws differently, or a headless run recorded as tier A or B evidence | integrated browser observation, declaration |
| AC22 | Size. The volume module stays inside `ci/wasm-volume-size.json`'s ceiling, measured, and the growth is attributed to the two exports and the cursor method | `bin/ocelli.sh wasm-volume`, `scripts/pin_and_size_check.py`, the `VOLUME_EXPORTS` tuple grown by exactly the two names | An unmeasured size claim, a third unnamed export | integration |
| AC23 | Performance. `viewer.cursor_sync` measured in the end-of-sprint batch on an idle host, with `viewer.scroll_rate` and `viewer.mpr_plane_step` re-measured beside it | `tools/bench/subjects.json`, new subject and runner | A figure from a busy host, a figure on one tier claimed for another | external, end-of-sprint batch |

## Approach as slices

The smallest implementation in terms of the transcribed source, in seven
slices, each one implementer can finish and test in one bounded run. A slice
does not start until the slices it depends on are integrated. Every slice
runs its own checks and the review loop, and the whole gate set runs once
at sprint end.

**Slice A, `ocelli-volume` cursor rules and inverse.** Depends on nothing in
this story. Write AC7 and AC8's fixtures first, in
`crates/ocelli-volume/tests/cursor.rs`, from the values above. Then the two
constants, `PlaneLocation`, `within_display_threshold`, `nearest_index`,
`Follow`, `FollowRefusal` and `HeldPlane::follow` in `sync.rs`, with the
offset helper shared with `index_through_point`. Then `ObliquePlane::locate`
and `named_hold` in `ortho.rs`, with the still-axis resolver extracted from
`named_plane` so both call it. Re-export from `lib.rs:42`. Checks:

- `bin/ocelli.sh check ocelli-volume` and `bin/ocelli.sh test ocelli-volume`.
- `cargo clippy -p ocelli-volume --all-targets -- -D warnings`.
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`,
  the regression for the extracted resolver.
- `cargo test -p ocelli-viewport`, whose `SyncScene` uses `HeldPlane`
  (`docs/lld/viewport.md:332-353`).
- Mutation, each made, run red and reverted, recorded in the handoff: `<` to
  `<=` in the dead zone and in the threshold, the tie to the lower index,
  `nearest_index` as `f.round()` and as `(f + 0.5).floor()`, the upper edge
  inclusive, `column_mm` and `row_mm` swapped in `locate`.

**Slice B, `ocelli-viewport` stack cursor.** Depends on A. Write AC1 to AC5's
crate rows first in `crates/ocelli-viewport/tests/cursor.rs`. Then
`locate_on_plane` and `nearest_slice_to_point` in `link.rs`, the shared
distance helper, and the re-exports. Checks:

- `bin/ocelli.sh check ocelli-viewport`, `bin/ocelli.sh test ocelli-viewport`,
  `cargo clippy -p ocelli-viewport --all-targets -- -D warnings`.
- `cargo test -p ocelli-folder-viewer`, the `/link` rows unchanged.
- Mutation: the PixelSpacing swap in a test-local plane, the tie to the
  lower index, the early break, `<=` at 5.0, the zero-spacing check removed.

**Slice C, `POST /cursor`.** Depends on B. `cursor.rs`, `mod cursor;` in
`examples/folder-viewer/src/lib.rs:18`, the route arm, `CURSOR_BODY_CAP` and
the header arm in `serve.rs`, the `pub(crate)` helpers in `link.rs`, and
AC1, AC4, AC5 and AC6's route rows. Checks:

- `bin/ocelli.sh check ocelli-folder-viewer`, `bin/ocelli.sh test ocelli-folder-viewer`,
  `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`.
- The measured number-field length test and the cap rows at the cap and one
  byte over.
- `python3 scripts/prose_check.py` for any doc comment carried into tracked
  prose files.

**Slice D, the volume worker.** Depends on A, independent of B and C. The
residency's UID field, the worker method, the two exports, AC9 to AC11's
host rows in `volume.rs`, the `cursor` kind in `volume-worker.js` with its
worker test rows, and the two names in `VOLUME_EXPORTS`
(`scripts/pin_and_size_check.py:733-805`). Checks:

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`
  and its clippy line, as `bin/ocelli.sh test` runs them (`bin/ocelli.sh:189-190`).
- `cargo test -p ocelli-wasm` default features, so the render module is
  proven untouched.
- `bin/ocelli.sh wasm-volume`, then `python3 scripts/pin_and_size_check.py`
  for the export tuple and the size against the record. The implementer
  reports the measured byte count and its difference from 4,364,767. The
  record is not re-baselined in this slice.
- `npm run test` for `volume-worker.test.ts`.
- `bin/ocelli.sh wasm` and `bin/ocelli.sh wasm-decode`, the other modules'
  budgets unchanged.

**Slice E1, the page, stack side.** Depends on C. The toggle, its tooltip,
`cursorState`, the request builder and target set, `.cursor-layer`, the
stack drawing through `imageToClient`, the stack scroll, the commit rule
for stack targets, `page-cursor.test.ts` for the pure helpers, and
`cursor.mjs` with AC12, AC13, AC14's stack rows, wired into the
`viewer-browser` arm after `mpr.mjs` (`bin/ocelli.sh:395`) and named in the
arm's description (`bin/ocelli.sh:70`). `cursor.mjs` has no `--browser`
variant, as `link.mjs` and `mpr.mjs` have none (`bin/ocelli.sh:367`,
`:395`). Checks, mirroring the gate arm:

- The arm's build chain in order: `bin/ocelli.sh wasm`, `wasm-decode`,
  `wasm-volume`, `npm run build --workspace @ocelli/core`, and the three
  trap builds (`bin/ocelli.sh:337-362`), then `node .../cursor.mjs`,
  `node .../link.mjs` and `node .../mpr.mjs`.
- `npm run test` and `npx tsc --build --force` in the worktree.
- The duplicate top-level declaration scan over `page.html` after the edit.

**Slice E2, the page, MPR side.** Depends on D and E1. The worker phase in
`volumeFlush`, the MPR source, MPR targets, `volumePlaneClient`, the
acquired lookup, the deferred draw on the facts reply, the follow refusal
sentences, and `cursor.mjs` AC14's MPR rows, AC15, AC16, AC17 and AC21.
Checks: as E1, plus `node .../mpr.mjs` and `link.mjs` for AC17 and AC19, and
the full arm once before review.

**Slice F, documents and the bench subject.** Depends on E2. `more.html:160`,
the `use.html:854` paragraph, the README toolbar list (`README.md:429-476`),
and `viewer.cursor_sync` in `tools/bench/subjects.json` with a runner in the
pattern of `tools/bench/src/viewer_mpr_work.mjs`. Checks:
`python3 scripts/prose_check.py`, `python3 scripts/bench_check.py`, the
runner's own self-test, and `npm run test`.

Order: A, then B and D in parallel, then C after B, E1 after C, E2 after D
and E1, F last.

Estimate, 4w, with the reasoning. The earlier 3w covered a larger scope on a
provider that did not exist. The scope is now smaller by rotation and oblique
follow, and larger by what the delivered route requires: geometry on two
sides of a boundary instead of one, two exports with a size record, a worker
message, and a two-phase page exchange. By slice, as lead judgement and not
a measurement: A and B are small pure-geometry slices with fixtures written
first, about two to three days each. C is a route in an established pattern,
about three days. D is the riskiest Rust slice because it touches the
module F-203 needed many review passes on, about four days. E1 and E2 are
page work in a 16,227-line file shared with F-283, F-253 and F-254, which is
where F-203's review loop spent most of its passes (slice D's lead rulings after
eleven review passes, `F-203-design.md:1954-2107`, before pass 12 came
back clean), about four to five days each. F is about two
days. That sums to about 22 working days, so 4w, with E2 the most likely to
run over.

Rejected alternatives:

- Page-side projection or rounding in JavaScript. Geometry exists once, in
  Rust.
- A native volume route. Superseded by the operator's GPU route ruling
  (`F-203-design.md:1675-1682`), and the native process holds no volume.
- Answering MPR targets from the native route with a page copy of the plane.
  F-203 forbids a page-side copy (`F-203-design.md:1058-1059`).
- Converting an MPR plane into an `ImagePlane` to reuse the stack functions.
  `ImageOrientationPatient::new` renormalises and orthogonalises
  (`image_plane.rs:38-54`) while `ObliquePlane`'s cosines are not
  renormalised (`ortho.rs:18-19`), so the copy would be a second
  representation with different values.
- Extending `volume_probe`'s record with a UID. It changes F-203's frozen
  probe record and refuses an absent sample (`volume.rs:2511-2514`), which an
  oblique source over the background would hit.
- Reusing `closest_coplanar` for admission. It refuses orthogonal planes
  (`link.rs:77-84`, `COPLANAR_DOT` 0.9 at `link.rs:28`).
- Extending the `/link` body. It reopens F-283's grammar for no gain.

## Dependencies, write ownership and resources

Declared dependencies (`docs/sprints/BACKLOG.md:442`): F-203, F-209, F-088.
F-209 is done (`BACKLOG.md:358`), F-088 is done (`BACKLOG.md:279`). F-203 is
`in-progress` at `BACKLOG.md:432` on this tree although its integration has
landed (`40cc0b87`). `/start-feature` requires a same-sprint dependency to be
done, so whether F-252's implementation may begin before F-203's
`/complete-feature` is the coordinator's call, and nothing in this plan
assumes it. F-293 depends on this story (`BACKLOG.md:462`).

Source-level dependencies: F-088's `crosshair.ts`, the page's `@ocelli/core`
import (`page.html:7`, `loadLibrary`), the plane tokens `/file` reports
(`planeToken`, `page.html:14566-14570`), F-203's cell table, held geometry,
stamp and residency in `volume.rs`, its message contract in
`volume-worker.js`, and its page helpers `volumeProbePixel`,
`volumeStagePlan`, `volumeFlush` and `volumePlaneReply`.

Files with a single writer at a time: `crates/ocelli-volume/src/sync.rs`,
`ortho.rs`, `lib.rs`, `crates/ocelli-viewport/src/link.rs`,
`examples/folder-viewer/src/cursor.rs` (new), `link.rs`, `lib.rs`,
`serve.rs`, `page.html`, `volume-worker.js`, `crates/ocelli-wasm/src/volume.rs`,
`scripts/pin_and_size_check.py`, `ci/wasm-volume-size.json`, `bin/ocelli.sh`,
`tools/bench/subjects.json`, `more.html`, `use.html`, `README.md`, and the
new test files. Same-sprint writers named in their own plans on this tree:
F-283 names `page.html` and `serve.rs` (its plan cites `page.html` 109 times)
and wrote the folder viewer's `link.rs` (`d87c99b4`). F-253, F-254 and F-246
name `page.html` and `serve.rs`. None of those plans names `volume.rs` or
`volume-worker.js` yet, but F-253 and F-254 depend on F-203 and will put
their passes on the same module, so the volume module files and its size
record are shared and their order is the coordinator's. No ledger, shader or
GPU resource is written. No exclusive browser or GPU slot is needed beyond
the `viewer-browser` arm's own.

## Verification and evidence reuse

Focused checks are each slice's list above. By the project's sprint rule, the
whole gate set runs once at sprint end, `bin/ocelli.sh gate --sprint` on the
final staged integration tree, recorded with exact source, binary, selected
tests, direct exits and observations. Any later plan, metadata, status or
provider change invalidates prior evidence.

The volume module's size rule. `ci/wasm-volume-size.json` records 4,364,767
bytes with a tolerance of 0.05 and a ceiling of 4,583,005, re-baselined only
by `scripts/pin_and_size_check.py --accept-volume` after
`bin/ocelli.sh wasm-volume` (`bin/ocelli.sh:936-957`, the record's own
note). Slice D measures the built module and reports the bytes and the
difference. The integrated tree is measured again after all five modules are
rebuilt, and the record is re-baselined at integration with the cause named,
the two exports and the cursor method. A build over the ceiling is a stop,
not a re-baseline. The implementer measures. No byte count in this plan is a
prediction.

Performance. Position sync makes a pointer frame a possible scroll of every
stack target, a decode and a paint, and a possible plane step of every named
MPR target, a reslice and an upload (`volume_plane`, `volume.rs:3771-3786`).
That is hot-path work. One new subject, `viewer.cursor_sync`, is registered in
`tools/bench/subjects.json` beside `viewer.mpr_plane_step`
(`subjects.json:272`): it starts when the cursor's animation-frame slot sends
an exchange and ends when the last target's answer is applied, its move
landed and its layer drawn, timed with `performance.now()` in the page
against the release modules, over the runner's own series in two
configurations, a 1 by 2 stack pair and the 3 by 1 MPR preset. A sample is
invalid when any target's answer is dropped as stale or refused, or the tier
differs from the run's first sample, as `viewer.mpr_plane_step` states
(`subjects.json:275`). A headless run resolves tier C and fills only that
row. The figure is a median over fresh pages. No threshold is set, because no
incumbent figure exists. `viewer.scroll_rate` (`subjects.json:188`) and
`viewer.mpr_plane_step` are re-measured in the same idle-host batch at sprint
end, and a regression is reported with its figure, never passed on a busy
machine. The per-request body size, which re-sends each stack target's plane
list, is part of what this subject measures (Open question 3).

## Boundary and tier

- wasm-bindgen: touched, in `ocelli-wasm` only (D2), two new exports in the
  volume module, `volume_cursor_cell` and `volume_cursor_point`. The render,
  decode and video modules gain nothing.
- Pixels across the boundary: none. Into the worker go a pixel index, a
  patient point, a UID text and viewport numbers. Out come a patient point,
  a UID text and per-target page positions, refusal names and indexes.
  Into and out of the native process go page points, plane tokens and the
  same verdicts.
- Render-loop allocation: none in a render loop. The worker method
  allocates its reply vector per call, outside any draw, as `volume_probe`
  does. A step it names runs F-203's existing plane path. The page batches
  pointer moves into the cursor's one slot per animation frame (HLD section
  26 line 26) and rides `volumeFlush` for the worker.
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): full. The cursor's geometry and drawing are
  attribute-only: they read no pixel, create no device, and draw on a DOM
  layer, the reasoning of `docs/lld/feature-availability.md:40-41`. A named
  MPR target's step inherits F-203's tier A row unchanged
  (`F-203-design.md:1396-1407`), refusals included.
- Tier B (WebGL2): full, with the same attribute-only reasoning. A step
  inherits F-203's tier B row, where a plane over `max_texture_dimension_2d`
  refuses `OrthoError::Upload` by name and keeps the last plane
  (`F-203-design.md:1408-1414`), and the cursor is then not drawn on that
  cell by the commit rule.
- Tier C (CPU): full, with the same reasoning. A step inherits F-203's tier C
  row through `present_cpu_plane` (`F-203-design.md:1415-1418`). A headless
  run resolves tier C (`subjects.json:275`), so the browser rows observe tier
  C and claim no other tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC7, `locate` and its property rows, PS3.3 C.7.6.2.1.1 | `crates/ocelli-volume/tests/cursor.rs` |
| fixture | AC8, the dead zone, the rounding rule, the edge, each at its boundary, PS3.3 C.7.6.2.1.1 | same |
| unit | `nearest_index` on the four direct values of AC8 | `crates/ocelli-volume/src/sync.rs` tests |
| fixture | AC1, the stack projection against both swaps, PS3.3 C.7.6.2.1.1 and 10.7.1.3 | `crates/ocelli-viewport/tests/cursor.rs` |
| fixture | AC2, AC3, the nearest slice, the tie and the method difference, PS3.3 C.7.6.2 Table C.7-10 | same |
| fixture | AC4, the threshold at 4.75, 5.0 and 6 mm | same |
| fixture | AC5's `degenerate` rows | same |
| route | AC1, AC4, AC5's `outside`, AC6, the cap and the round trip | `examples/folder-viewer/tests/preview.rs` beside the `/link` rows |
| fixture | AC9, AC10, AC11, the worker's answers over V | `crates/ocelli-wasm/src/volume.rs` tests, `--features volume-worker` |
| unit | AC11's message validation and record parse | `examples/folder-viewer/src/volume-worker.test.ts` |
| unit | AC18, the target set, `volumePlaneClient`, the acquired lookup | `examples/folder-viewer/src/page-cursor.test.ts`, new |
| browser | AC12 to AC17, AC21 | `examples/folder-viewer/tests/browser/cursor.mjs`, new, in the `viewer-browser` arm |
| regression | AC19 | existing suites |
| size | AC22 | `bin/ocelli.sh wasm-volume`, `scripts/pin_and_size_check.py` |
| bench | AC23 | `tools/bench/subjects.json`, new runner |

## Parity surface covered

The "Tool classes | ~63" row of Appendix B (`docs/hld/B-parity-surface.md:25`),
the crosshair family, against cornerstone3D 5.8.2's `ReferenceCursors`,
transcribed in "Normative source, transcribed" with its differences listed
in "What the specification does not cover". This story can establish that a
patient-space cursor with position sync propagates across the showcase's
stack and named MPR cells, with cornerstone's threshold and dead zone. It
does not establish `CrosshairsTool`'s rotation, its rotation-handle widgets,
an oblique plane following the cursor (F-293), the slab handles (F-253),
`ReferenceCursors`' reference-image-id labelling, or the remote route.

## Deviations

None. `DISPLAY_THRESHOLD_MM` and `DEAD_ZONE_MM` are cornerstone3D 5.8.2's own
`ReferenceCursors` values (`ReferenceCursors.js:20`, `:298`), adopted by lead
ruling, so they are parity adoptions. The tier rows are full on A, B and C,
so D-07 is engaged only as the declared tier C row.

## LLD impact

`docs/lld/viewport.md`, "Linked viewports" (`:355-360`), gains
`locate_on_plane`, `nearest_slice_to_point` and the re-exports.
`docs/lld/volumes.md` gains the cursor rules beside "One patient point on a
held plane" (`:383`, where `HeldPlane::index_through_point` is documented),
`ObliquePlane::locate` beside "Oblique planes" (`:210`), and `named_hold`
beside "Named planes" (`:300`), and its types table (`:11-26`) gains
`PlaneLocation`, `Follow` and `FollowRefusal`.
`docs/lld/feature-availability.md` gains the F-252 row with its three tier
states. `docs/lld/public-api.md` gains the new functions beside the F-088
paragraph (`docs/lld/public-api.md:369`). The volume worker's message
contract comment (`volume-worker.js:16-120`) gains the `cursor` kind.

## User-facing documentation impact

`examples/folder-viewer/src/more.html:160`: the F-252 row moves from Partial
to the actual state, naming the toggle, its default, local stack and named
MPR availability, the refusals, the oblique gap against cornerstone with
F-293, and the remote cut. `examples/folder-viewer/src/use.html:854`: the
linked-viewport paragraph gains the cursor's rules, the refusal names and
the two follow sentences. `README.md:429-476`: the toolbar list gains Linked
cursor beside Reference lines, with no key.

## Open questions

1. **Remote route.** Settled by default, no decision needed unless the lead
   overrides it: a remote-owned cell is neither a cursor source nor a
   target, as `/link` skips it (`page.html:14638`, `:14689`), and a DICOMweb
   series cannot enter MPR until F-203's phase 2 (`volumeEntryRefusal`,
   `page.html:15384-15388`). The More row and `use.html` name the cut. When
   F-203's phase 2 lands, remote MPR cells join through the same worker
   message without a wire change, as a follow-up row. Affects AC18 and AC20.
2. **The target glyph.** cornerstone draws a small four-arm glyph on every
   element (`ReferenceCursors.js:186-191`). This plan draws F-088's
   full-span `crosshairLines` and `referenceCursor` on targets, the declared
   F-088 dependency, and nothing new on the source. Recommendation: keep
   F-088's lines, stated as a style difference, because the geometry is the
   same and F-088 is the library's crosshair. Decision owner: lead. Affects
   AC13, AC15 and AC20. Deferral keeps the recommendation.
3. **Body size per pointer frame.** `/cursor` re-sends each stack target's
   whole plane list per exchange, as `/link` does per change, so a long
   series makes a large body per frame, throttled by the one-in-flight
   rule. Recommendation: keep the stateless body, which reuses `/link`'s
   proven parsing, and let `viewer.cursor_sync` measure it. If the measured
   span is dominated by the body, a follow-up adds a cached list, which
   changes the wire and is its own row. Decision owner: lead. Affects AC23.
   Deferral keeps the recommendation.

## Lead rulings on the open questions, 2026-11-23

1. **Route.** A new `POST /cursor` route. The `/link` body stays as it is.
2. **Projection.** A cursor point is projected orthogonally onto each target
   plane, and the target shows it only within the plane's slab tolerance
   that the provider states, cited by line.
3. **Outside the target.** Hidden when the projected point falls outside
   the target image, per F-088's inside rule. Any difference from
   cornerstone3D 5.8.2's reference cursor behaviour is stated with its
   evidence in "What the specification does not cover".
4. **F-203 cells.** The cursor works on stack cells and on F-203's MPR cells
   from the start. On an MPR cell the patient position comes from F-203's
   Rust plane provider (F-203 lead rulings for design pass 1, readout), and
   each MPR cell is a target. F-203's plan is being revised in the same
   round, so cite its sections by heading.
5. **Remote.** Follows F-203's held question 1, and the plan stays draft on
   that point alone.

## Lead rulings for design pass 1, 2026-11-23

`.claude/reviews/F-252-design-pass-1.md` found the gaps the fix round
closes. These rulings settle its choices, and each is carried into the body
and the acceptance inventory.

- **Display threshold (D2).** The cursor shows on a target only when the
  cursor point lies within 5 mm of the target plane, cornerstone3D 5.8.2's
  ReferenceCursors default (`ReferenceCursors.js:20` and `:274` to `:275`,
  verify by line). The distance is computed in Rust by a named function
  with its own fixture, inside and outside.
- **Position sync (D3).** As cornerstone3D 5.8.2's default, a stack target
  scrolls to the slice nearest the cursor point by plane distance, chosen in
  Rust with cornerstone's tie rule, cited by line. A target that is an MPR
  cell moves its plane through the cursor point. Each has state rows.
- **Wire (D5, D10).** Page coordinates go to Rust and come back as page
  coordinates. The half-pixel convention is owned by Rust through the
  existing `ImagePoint` and `PAGE_PIXEL_CENTRE` route. The request carries
  the source plane and each target's full plane list.
- **Own state (S2, D4).** The cursor has its own state, ticket and
  animation-frame slot, entered from the page's one `onPointerMove`, and is
  independent of the F-209 link ticket, so it works in MPR cells where F-203
  refuses `/link`.

## Lead ruling on crosshair rotation, 2026-11-24

F-203's ruling 3 left free rotation of an oblique plane by dragging a
crosshair to F-252 and F-283, and F-283's design pass 1 (S2) found both
excluding it. It is F-252's: dragging the cursor's line handle in an F-203
MPR cell rotates the linked oblique planes about the cursor point, the
angle is computed in Rust beside the plane provider with a hand-computed
fixture, and the other MPR cells follow. cornerstone3D 5.8.2's
CrosshairsTool rotation is the parity reference, cited by line.

## Lead rulings after the current-tree design review, 2026-11-29

The review (.claude/reviews/F-252-design-pass-S49-current.md) found the plan written against F-203's removed native `/mpr` route. The operator started F-252 in S49 on 2026-11-29. The plan is redesigned against the volume worker route F-203 delivered, and these rulings settle the four blocking questions.

- **Q1.** Confirmed. A patient point is the one value that crosses between the two sides. The native `/cursor` route answers stack targets, and a new volume worker message, backed by a new export in `ocelli-wasm`'s volume module, answers MPR targets. The volume module's growth is measured with `bin/ocelli.sh wasm-volume` against ci/wasm-volume-size.json and stays inside its ceiling, and is recorded with its cause at integration.
- **Q2.** Rotation of the other viewports and oblique cells following the cursor are split into F-293, filed on 2026-11-29, with a new `ocelli-volume` oblique provider that can carry a centre and a roll, because F-203's two-angle oblique plane centred on the volume cannot represent cornerstone 5.8.2's CrosshairsTool rotation. In F-252 an oblique cell refuses to follow the cursor by name, and the More page names that gap against cornerstone with F-293.
- **Q3.** The linked cursor is a toggled tool, off by default, as cornerstone's tools are activated, so hovering never scrolls other viewports unless the reader turns it on.
- **Q4.** The redesign states one rounding rule from the fractional still index that `HeldPlane::index_through_point` gives to a whole index, its order against the 0.5 mm dead zone, and the named refusal at the volume's edge, each with a hand-computed fixture row citing PS3.3 C.7.6.2, including a row exactly at each boundary.
- Every defect and smell in the review is applied in the redesign, its amendment text taken as the starting point and re-verified on the tree. The estimate is redone for the reduced scope.

## Lead rulings on the redraft's open questions, 2026-11-29

- **OQ1.** The default stands. A remote cell is neither a cursor source nor a target, and it says so by name.
- **OQ2.** The cursor keeps F-088's full-span lines rather than cornerstone's four-arm cross. It is a style difference and not a capability loss, and the More page states it against cornerstone3D 5.8.2.
- **OQ3.** `/cursor` keeps its stateless body, and `viewer.cursor_sync` measures it in the end-of-sprint batch with no threshold.
- **Start.** F-203 is integrated on sprint/s49 and only its measurement rows remain, so it is code-complete, and under the operator's code-complete gating F-252's slices may start, in the plan's dependency order.
