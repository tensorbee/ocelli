# F-252, Patient-space linked cursor in the showcase

**Status**: draft
**Epic ref**: E38.47
**Sprint**: S49
**Estimate**: 3w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7, line 20:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section 26, lines 20 to 28, in full:

```text
- No allocation in the render loop.

- One queue.submit() per frame.

- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

The pointer rule at line 26 is the one this story builds on: a cursor follows
the pointer, and pointer events are batched, never crossed per event.

`docs/hld/13-core-types.md`, section 16, the coordinate contract, quoted in
the intake draft and verified at line 26 (`pub enum Canvas {}`):

```rust
pub enum Canvas {}
pub enum World {}
pub enum Index {}
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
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
mirrors. `CrosshairsTool` draws one shared world tool centre into each
viewport through `viewport.worldToCanvas(this.toolCenter)`
(`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/CrosshairsTool.js:378`).
`ReferenceCursors` is `class ReferenceCursors extends AnnotationDisplayTool`
(`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/ReferenceCursors.js:14`),
whose configuration defaults, verbatim from `ReferenceCursors.js:17-23`, are
`shadow: true`, `preventHandleOutsideImage: false`, `displayThreshold: 5`,
`positionSync: true` and `disableCursor: false`. On every render it syncs only
the elements other than the one the pointer is over
(`ReferenceCursors.js:135-137`), keeps an annotation only when
`distance < this.configuration.displayThreshold`
(`ReferenceCursors.js:274-275`), and `updateViewportImage`
(`ReferenceCursors.js:277-310`) scrolls a stack viewport to
`getClosestStackImageIndexForPoint` (`ReferenceCursors.js:283-288`) and moves
a volume viewport's focal point along its plane normal by the signed plane
distance, with no move when its absolute value is below 0.5 mm
(`ReferenceCursors.js:291-310`).

## What the specification does not cover

The HLD names no linked-cursor feature. `docs/hld/B-parity-surface.md:24`
counts "Tool classes | ~63" without naming the crosshair family or any of its
rules. The HLD is silent on every rule this story needs, so the plan states
the ruled answers. Questions 1 to 4 below were resolved by the lead rulings
of 2026-11-23 and are carried into the body. Only the remote question is
still open.

1. The projection rule for a source point that is off a target plane:
   resolved. The cursor point is projected orthogonally onto each target
   plane, and the target shows it only within the plane's slab tolerance
   that a named Rust function states (lead ruling 2, 2026-11-23).
2. What is drawn when the projected point falls outside a target image:
   resolved. Hidden, and the image-membership decision belongs to Rust
   against the target's Rows and Columns, with F-088's viewport rule kept
   only for the drawing (lead ruling 3, 2026-11-23).
3. The wire contract for the cursor geometry: resolved. A new
   `POST /cursor` route, and the F-209 `/link` body stays frozen (lead
   ruling 1, 2026-11-23).
4. Whether the cursor works on F-203's MPR cells: resolved. From the start,
   on stack cells and on F-203's MPR cells, with the patient position of an
   MPR cell resolved by F-203's Rust plane provider (lead ruling 4,
   2026-11-23).
5. The remote route: still open, held with F-203's open question 1 (lead
   ruling 5, 2026-11-23).

Differences from cornerstone3D 5.8.2's `ReferenceCursors`, each with its
evidence, as ruling 3 requires:

- Display threshold. Adopted: a target shows the cursor only when the point
  lies within 5 mm of its plane, the `displayThreshold: 5` default
  (`ReferenceCursors.js:20`), applied as a strict comparison like the
  filter at `ReferenceCursors.js:274-275`.
- Position sync. Adopted: a stack target scrolls to the slice nearest the
  point and an MPR cell's plane moves through the point, the
  `positionSync: true` default (`ReferenceCursors.js:21`), gated to the
  elements other than the one the pointer is over
  (`ReferenceCursors.js:135-137`), with the stack scroll at
  `ReferenceCursors.js:282-289` and the volume focal move at
  `ReferenceCursors.js:291-310`.
- Outside-image behaviour. A stated difference: cornerstone ships
  `preventHandleOutsideImage: false` (`ReferenceCursors.js:19`), while this
  plan hides the cursor whenever the projected point falls outside the
  target image, per ruling 3.
- Dead zone. Adopted for the MPR plane move: no move when the absolute
  plane distance is below 0.5 mm, cornerstone's volume-path guard
  (`ReferenceCursors.js:297-299`).
- Slice choice. A stated difference in method: cornerstone walks outward
  from the current image index and stops at the first increase
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getClosestStackImageIndexForPoint.js:28-56`),
  while this plan scans the whole stack with ties resolved to the highest
  index. The tie outcome matches the walk when distances are monotonic,
  because the walk replaces on `<=` above the shown index
  (`getClosestStackImageIndexForPoint.js:35`) and skips equal distances
  below it (`:47`).
- Rotation. Adopted for the MPR cells, per the lead ruling of 2026-11-24:
  dragging the cursor's line handle rotates the linked oblique planes about
  the cursor point. Cornerstone computes the angle from the drag directions
  about the centre, signs it by the drag's clockwise sense and rounds it
  (`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/CrosshairsTool.js:1064-1071`),
  and rotates about the centre with the viewport's view plane normal as the
  axis (`CrosshairsTool.js:1072-1077`), updating the other viewports
  (`:1078-1088`).

## Problem and reproducer

At source tree `410a747f4412b7bca8d157fe57f8b061fbce3aa9` (2026-11-23), open
the folder viewer, link two viewports and move the pointer over the source.
Expected, as this plan states it: each linked target shows where the pointer
sits in patient space, as a crosshair pair and a cursor point. The
allocation note for this story (`docs/sprints/allocation.json:5549`) scopes
it as "F-203 cursor remainder, beyond current reference lines and a local
pointer crosshair", and that note's "local pointer crosshair" names no
existing page behaviour: a grep of `examples/folder-viewer/src/page.html`
finds no crosshair of any kind today. Observed: nothing. The showcase has
reference lines only:

- the `toggle-reference` button (`examples/folder-viewer/src/page.html:888`),
  its handler (`page.html:1412`, `page.html:4306`) and its tooltip
  (`page.html:1271`), drawing the line from `POST /link`
  (`examples/folder-viewer/src/serve.rs:617`, route comment
  `serve.rs:2292`) through `ocelli_viewport::link::reference_segment`
  (`crates/ocelli-viewport/src/link.rs:113`).
- the link ticket state `linkState` (`page.html:1670-1676`).

The `@ocelli/core` crosshair functions exist and are unused by the page:
`crosshairLines`, `referenceCursor` and `referenceLines` are exported from
`packages/core/src/index.ts:340`, defined in
`packages/core/src/crosshair.ts:38,57,54`, and the page imports `@ocelli/core`
through the import map (`page.html:7`) today only for other features
(`page.html:8702`).

The More matrix records the gap:
`examples/folder-viewer/src/more.html:160`, F-252 row, "Reference lines work.
Shared cursor is missing".

This is a story because the patient-space projection is geometry arithmetic
that must run once in Rust, and no route delivers it today. The reproducer
starts from linked viewports because that is where the gap is visible, but
the cursor's enable state does not depend on the F-209 link: it works in any
outlined cell, including an MPR cell, where F-203's plan refuses F-209 links
by name (F-203, "Lead rulings for design pass 1, 2026-11-23", Readout and
other consumers).

## Scope, API and compatibility

In scope:

1. New plain functions in `ocelli_viewport::link`, the crate section the LLD
   documents as "Linked viewports" (`docs/lld/viewport.md:331-336`). No
   trait. Proposed signatures, final wording is a design-completion
   decision:

   ```rust
   /// The orthogonal projection of a source-plane point onto a target
   /// plane, read back in the target's index space, first pixel centre 0.
   /// The point is an index into the source plane with `z` 0, which the
   /// caller obtains from a page point through `ImagePoint::to_index`.
   pub fn project_point(
       source: &ImagePlane,
       point: Pt<Index>,
       target: &ImagePlane,
   ) -> Result<Pt<Index>, LinkError>

   /// True when the point lies within `DISPLAY_THRESHOLD_MM` of the
   /// target plane, absolute plane distance, strict comparison.
   pub fn within_display_threshold(point: Pt<World>, target: &ImagePlane) -> bool

   /// The index into `stack` whose plane is nearest the point by absolute
   /// plane distance, ties to the highest index.
   pub fn nearest_slice_to_point(point: Pt<World>, stack: &[ImagePlane]) -> Option<usize>

   /// The plane moved through the point along its own normal, orientation
   /// unchanged. The caller applies the dead zone.
   pub fn plane_through_point(plane: &ImagePlane, point: Pt<World>) -> ImagePlane
   ```

   `DISPLAY_THRESHOLD_MM` is a named constant in the same module, `5.0`,
   cornerstone3D 5.8.2's `displayThreshold` default
   (`ReferenceCursors.js:20`), applied as a strict comparison like the
   filter at `ReferenceCursors.js:274-275`. It is the pin's own number, not
   one this plan picks.

   `project_point` composes existing providers only: it converts the index
   point through `source.index_to_world().apply` (HLD section 16 contract,
   `image_plane.rs:204`), projects orthogonally onto the target plane using
   the target normal from `ImagePlane::slice_normal` (`image_plane.rs:180-190`,
   whose doc comment at lines 182-184 already names this consumer, "so a
   cross-frame consumer can project an inter-frame vector onto it without
   re-deriving"), and reads back through the inverse of
   `target.index_to_world()`, the same pattern `reference_segment` uses
   (`link.rs:103-104`). It refuses `LinkError::Degenerate` for a non-finite
   point or a non-finite result, and, before projecting, for a zero spacing
   on either plane, checked as `spacing.row_mm() <= 0.0 ||
   spacing.column_mm() <= 0.0` exactly as `reference_segment` checks the
   target (`link.rs:121-124`). The explicit spacing check is required,
   not optional: `index_to_world` substitutes a spacing of 1.0 for a zero
   spacing (`image_plane.rs:205-217`), so the inverse stays finite and a
   non-finite check alone would return a millimetre value read as an index.
   The zero case is legal only on a single row or column (PS3.3 10.7.1.3,
   transcribed above), and the crate already refuses it on the same grounds.
   It deliberately does not reuse the `COPLANAR_DOT` admission of
   `closest_coplanar` (`link.rs:77-84`), because orthogonal planes, the
   primary cursor case, have dot 0 and would be refused.

   `nearest_slice_to_point` computes the absolute plane distance
   `|n . (p - IPP_k)|` for every slice of the stack and returns the nearest,
   ties to the highest index. That tie rule is checked against
   cornerstone's walk in `getClosestStackImageIndexForPoint.js:24-56`,
   which replaces on `<=` above the shown index (`:35`) and skips equal
   distances below it (`:47`), so the highest index wins a tie when
   distances are monotonic. The full scan drops the walk's early break,
   which assumes monotonic distances. Its tie rule deliberately differs
   from `closest_coplanar`'s, which keeps the lower index for a different
   question, IPP-to-IPP distance from a source plane (`link.rs:61-65`).

2. A new `POST /cursor` route in the server's route table
   (`examples/folder-viewer/src/serve.rs:599-617`, where `/preview`,
   `/file` and `/link` are declared), implemented in
   `examples/folder-viewer/src/link.rs`, reusing `plane_from_token`
   (`examples/folder-viewer/src/link.rs:69`) and the body discipline of
   `/link` (ASCII lines, one space separators, refused whole,
   `examples/folder-viewer/src/link.rs:11-23`). Draft wire grammar, final
   at implementation design:

   ```text
   cursor <uid> <plane> <x> <y>
   cursor mpr <mode> <id> [<id> ...] <x> <y>
   target <cell> <uid> <plane> [<plane> ...]
   target <cell> mpr <mode> <id> [<id> ...]
   rotate <cell> <mode> <id> [<id> ...] <x0> <y0> <x1> <y1>
   ```

   The `rotate` line carries the cursor-line-handle drag in an MPR cell,
   the previous and current pointer page coordinates, and the rotation
   angle is computed in Rust beside F-203's plane provider with a
   hand-computed fixture, per the lead ruling of 2026-11-24. The angle
   follows cornerstone's computation from the drag directions about the
   rotation centre, signed by the drag's clockwise sense and rounded
   (`CrosshairsTool.js:1064-1071`), and the rotation is about the cursor
   point with the plane's normal as the axis
   (`CrosshairsTool.js:1072-1077`). The other MPR cells follow. Final wire
   wording at implementation design.

   `<x> <y>` are page coordinates, the edge-origin space
   `clampedImagePoint` produces, 0 to `imageWidth` and `imageHeight`
   (`page.html:9658-9665`). Rust owns the half-pixel convention: it
   converts with `ImagePoint::to_index` and `from_index`
   (`examples/folder-viewer/src/value.rs:67-79`, `PAGE_PIXEL_CENTRE` at
   `value.rs:49`), the conversion the `/link` reply already applies
   (`examples/folder-viewer/src/link.rs:190`). The stack target's `<plane>`
   list is in stack order, the order the page lists planes for `/link`
   (`examples/folder-viewer/src/link.rs:16`), whose `<shown>` indexes that
   same list (`:19-21`). For an MPR line, `<mode>` is one of F-203's five
   orientation modes (F-203, "Scope, API and compatibility": acquired,
   axial, sagittal, coronal or oblique) and the `<id>` list is the file ids
   the page received from `POST /file` and posted to `/mpr` (F-203,
   "Scope, API and compatibility"). The route resolves each MPR cell's
   current plane, its volume and its Frame of Reference UID through F-203's
   Rust plane provider beside the `/mpr` route (F-203, "Consumer and
   provider map", the row "Pointer value and patient position in an MPR
   cell", which serves per cell, and F-203, "Lead rulings for design pass
   1, 2026-11-23", Readout and other consumers). The provider's concrete
   name is F-203's to land, and F-252 names it at implementation design.

   Reply, one line per target in request order, draft:

   ```text
   drawn <cell> <x> <y> <shown>
   refused <cell> <reason>
   ```

   `<x> <y>` are page coordinates of the cursor point in that target,
   `<shown>` the slice index a stack target moves to and `-` for an MPR
   target. Refusal reasons reuse the named reasons `reason_of` already
   writes for `/link` (`examples/folder-viewer/src/link.rs:185`) and add
   `threshold` and `outside`. The body cap is derived from the grammar's
   longest lines like `LINK_BODY_CAP` is
   (`examples/folder-viewer/src/serve.rs:4561-4564`).

3. Page drawing: one handler path entered from the page's single
   `pointermove` listener (`page.html:4443`, `onPointerMove` at
   `page.html:9069`). The cursor has its own state object with its own
   `busy`, `want` and ticket, independent of the `/link` `linkState`
   (`page.html:1674`), and its own one-request-per-animation-frame slot in
   the style of `schedulePreview` (`page.html:9405-9411`). The comment at
   `page.html:1133-1134` is F-263's preview draft and is not a batch the
   cursor rides. The ticket carries each target's plane identity, the plane
   list as sent, and a reply is applied only while its ticket is the latest
   and every target still shows the plane list the request carried. The
   segments draw through the F-088 functions `crosshairLines` and
   `referenceCursor` (`packages/core/src/crosshair.ts:38,57`) on the
   overlay layer the reference lines already use
   (`examples/folder-viewer/tests/browser/link.mjs:10` names the
   `.ref-lines` layer).

4. Cursor-line rotation in the MPR cells, per the lead ruling of
   2026-11-24: dragging the cursor's line handle in an F-203 MPR cell
   rotates the linked oblique planes about the cursor point. The angle is
   computed in Rust beside F-203's plane provider, with a hand-computed
   fixture, and the other MPR cells follow. The wire carries the drag on
   the `rotate` line of the grammar above. This is the cursor's own line
   handle, not CrosshairsTool's dedicated rotation-handle widgets
   (`CrosshairsTool.js:572`).

Explicit non-goals:

- The remote DICOMweb route. F-203 names remote MPR unavailable because
  `ocelli-wasm` exposes no reslice or volume surface today, and holds the
  cut in its open question 1 (F-203, "What the specification does not
  cover", the remote-route bullet, and F-203, "Open questions", question
  1). The same posture applies here until that question is answered.
- Slab-thickness handles and the dedicated rotation-handle widgets of
  `CrosshairsTool` (`CrosshairsTool.js:572`). Slabs are F-253
  (`docs/sprints/BACKLOG.md:441`). The cursor-line rotation of scope item 4
  is in scope by the lead ruling of 2026-11-24.
- Cursor annotation persistence, readout changes and any new tool state.
- A separate demo page. Refused by the operator's one-viewer ruling.
- Any JavaScript geometry. The page projects nothing and converts no
  half-pixel offset.

Compatibility: the `/link` request and reply are frozen. Existing S46 to S48
workflows, including linked scroll, window link and reference lines, are not
modified. What is new: a stack cursor target scrolls to the slice the reply
names and an MPR cursor target moves its plane through the cursor point,
each under the cursor's own ticket, so linked scroll's own behaviour is
unchanged. When linked scroll is on, `/link` and `/cursor` can both name a
move for the same target in one frame, each reply applies under its own
ticket, and the later-applied reply wins that frame. A viewport that refuses
the cursor keeps its prior overlay, which is no cursor. The cursor's enable
state does not depend on any F-209 link state, so it works in an MPR cell,
where F-203 refuses `/link` by name (F-203, "Lead rulings for design pass 1,
2026-11-23", Readout and other consumers).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Pointer move in the outlined viewport, `page.html` | New `project_point`, `within_display_threshold` and `nearest_slice_to_point` in `crates/ocelli-viewport/src/link.rs`, reached through new `POST /cursor` (`serve.rs:599-617` table) | The cursor's own animation-frame slot (`page.html:9405-9411` pattern), entered from `onPointerMove` (`page.html:9069`), reply applied only on the cursor's own latest ticket with unchanged target planes | Crosshair lines and a reference-cursor point in each admitted target, drawn via `crosshairLines` / `referenceCursor` (`packages/core/src/crosshair.ts:38,57`), a stack target scrolled to the named slice, an MPR target's plane moved through the point |
| Linked scroll and reference lines, `page.html` | Existing `closest_coplanar` and `reference_segment` (`link.rs:72,113`) via `/link` (`serve.rs:617`), unchanged | Frozen `/link` contract | Unchanged |
| F-203 MPR cells, source and target | F-203's Rust plane provider beside the `/mpr` route (F-203, "Consumer and provider map", the row "Pointer value and patient position in an MPR cell"), resolved by the cursor route from the wire's mode and file ids | Ruled in from the start (lead ruling 4, 2026-11-23, carried from F-203's ruling 2, "F-252 builds its cursor on these cells") | Cursor between MPR cells, stack to MPR and MPR to stack, with `/link` still refused in the MPR cell |
| Cursor-line-handle drag in an MPR cell, `page.html` | New Rust rotation beside F-203's plane provider, reached through the `rotate` line of `POST /cursor` | Angle from the drag directions about the cursor point, signed and rounded as cornerstone signs and rounds it (`CrosshairsTool.js:1064-1071`), rotation about the cursor point with the plane normal as axis (`:1072-1077`) | The linked oblique planes rotate about the cursor point in every MPR cell |
| More matrix and user docs | `more.html:160`, `use.html:844` | Actual viewer availability, not library availability | Updated rows naming limits |

Units and conversion ownership: the page owns page coordinates only, the
edge-origin space `clampedImagePoint` produces (`page.html:9658-9665`), and
sends them raw. Rust owns the half-pixel conversion through
`ImagePoint::to_index` and `from_index` (`value.rs:67-79`), the millimetre
arithmetic, the projection, the threshold, the nearest-slice choice and the
image-membership refusal, which is named `outside` per target against the
target's Rows and Columns in page coordinates, edges included
(`value.rs:53-54`). The reply is target page coordinates. The F-088
functions keep only their viewport-membership rule for the drawing
(`packages/core/src/crosshair.ts:18-31`) and decide nothing about the
target image.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Outlined viewport with an image, pointer moves | Page coordinates in the source cell's plane | `POST /cursor` replies, each admitted target draws the lines and the cursor point, a stack target scrolls to the slice the reply names, an MPR target's plane moves through the point | Non-finite point or result, a zero spacing on either plane, or a different or missing Frame of Reference UID refuses by name, the prior overlay stays |
| Stack target, cursor point off the shown slice | Reply names the nearest slice by plane distance (`nearest_slice_to_point`) | The target scrolls to the named slice, the position-sync default (lead ruling, design pass 1, 2026-11-23) | The shown slice is kept when the named slice is the one already shown (`getClosestStackImageIndexForPoint.js:11,24-27` starts the walk there) |
| MPR target, cursor point off the plane by 0.5 mm or more | Reply moves the plane through the point (`plane_through_point`), the signed shift along the plane normal | The cell's plane passes through the cursor point, as cornerstone's volume path moves its focal point (`ReferenceCursors.js:291-306`) | Below 0.5 mm absolute the plane stays, the dead zone (`ReferenceCursors.js:297-299`) |
| Cursor-line handle dragged in an MPR cell | The drag's previous and current page coordinates on the `rotate` line | The angle computed in Rust, the cell's oblique plane rotated about the cursor point, the other MPR cells follow | A non-finite or degenerate drag refuses by name, the planes stay |
| Pointer over a viewport whose series has a different or missing Frame of Reference UID | Same pointer move | That target is not a cursor target | `same_frame_of_reference` is false (`link.rs:51-59`), nothing drawn there |
| Cursor point beyond 5 mm of a target's plane | Same pointer move | That target draws nothing, refused `threshold` | `within_display_threshold` is false (`ReferenceCursors.js:20`, `:274-275`) |
| Projected point outside the target's Rows and Columns | Same pointer move | That target draws nothing, refused `outside` per target | Rust decides against Rows and Columns in page coordinates, edges included (`value.rs:53-54`), F-088's viewport rule applies only to the drawing (`crosshair.ts:18-31`) |
| Reply arrives after a newer pointer state, or a target's plane list changed mid-flight through `/link`, linked scroll or the user | Late reply | Dropped by the cursor's own ticket and the plane identity it carries | No stale cursor is drawn |
| Linked scroll on, `/link` and `/cursor` both name a move for one target in one frame | Both replies arrive | Each applies under its own ticket, the later-applied reply wins that frame, the next pointer move recomputes | Neither route blocks the other's request slot |

Invariant spanning consumers: one cursor geometry answer per pointer state,
computed once in Rust, and every target either draws from that one answer or
draws nothing. No target invents its own projection. The cursor state, its
ticket and its animation-frame slot are not shared with `/link`'s
`linkState` (`page.html:1674`).

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Cursor request state, own `busy`, `want` and ticket | The page's cursor state object, entered from `onPointerMove` (`page.html:9069`), one animation-frame slot in the `schedulePreview` pattern (`page.html:9405-9411`) | One ticket per request, bumped at each flush, each target's plane identity carried in the ticket | The reply applied to the overlay under the latest ticket with every target plane unchanged | A refusal or a dropped reply leaves the last drawn overlay and the next pointer state is a fresh request |
| Overlay segments and cursor point | The page drawing through `crosshairLines` and `referenceCursor` (`crosshair.ts:38,57`) on the `.ref-lines` layer (`link.mjs:10`) | Redrawn whole per applied reply | The repaint of the overlay layer | A repeated pointer state produces an identical reply and repaints the same segments, a harmless no-op on the DOM |
| Server-side cursor geometry | The `/cursor` route, stateless per call like `/link` (`serve.rs:2292`), through `ocelli_viewport::link` functions that hold no state (`link.rs:18`, `docs/lld/viewport.md:335-336`) | None between requests | The JSON reply is written | A named refusal per target, no partial geometry committed |
| Rotation angle for a line-handle drag | Rust beside F-203's plane provider, reached through the `rotate` line, stateless per call | None between requests | The rotated planes are applied by the page under the cursor's own ticket | A degenerate or non-finite drag refuses by name, the planes stay |

No device, no GPU resource and no buffer is created by this story. There is
no staged external operation to recover.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Non-square-pixel projection fixture. Source axial, 4 columns, 3 rows, 3 slices, IOP `1\0\0\0\1\0`, IPP of slice k `(0, 0, 10k)`, PixelSpacing `0.8\1.6` (row spacing 0.8, column spacing 1.6, PS3.3 10.7.1.3, transcribed above). The source plane is slice 1, IPP `(0, 0, 10)`. The page point `(2.5, 1.5)` converts through `ImagePoint::to_index` (`value.rs:67-69`) to index `(2, 1, 0)`, and `index_to_world` (`image_plane.rs:218-227`) gives `(0 + 1.6*2, 0 + 0.8*1, 10)` = `(3.2, 0.8, 10.0)`. Sagittal target with IPP `(6.4, 0, 20)`, row cosine `(0, 1, 0)`, column cosine `(0, 0, -1)`, 3 columns, 25 rows, PixelSpacing `0.8\1.6`. Orthogonal projection onto the target plane x = 6.4 gives `(6.4, 0.8, 10.0)`, read back through the inverse target transform to `i = 0.8/1.6 = 0.5`, `j = (20 - 10)/0.8 = 12.5`, index `(0.5, 12.5)`, page point `(1.0, 13.0)`. The point is 3.2 mm from the target plane, inside the 5 mm threshold, so the target shows the cursor | New fixture in `crates/ocelli-viewport/tests/link.rs` or a sibling file, hand-computed, cites PS3.3 C.7.6.2.1.1 and 10.7.1.3, `image_plane.rs:218-227` | The full PixelSpacing swap, row cosine by PixelSpacing[0] (0.8) and column cosine by PixelSpacing[1] (1.6), gives source world `(1.6, 1.6, 10)` and, read back through the same swapped transform, `(2.0, 6.25)`. Scaling only the column cosine by element 1 gives `(3.2, 1.6, 10)` and `(1.0, 6.25)`. The test asserts `(0.5, 12.5)` and rejects both wrong pairs, whose row error, 12.5 against 6.25, is the larger one | implementation |
| AC2 | Tag control and tie case. Same stack with slices at z = 0, 10, 20 and SpacingBetweenSlices (0018,0088) = 5.0. Cursor world z = 10.0 names slice index 1 by actual projected IPP, while the tag gives `10/5 = 2`. Tie case: cursor world z = 5.0 is equidistant from slices 0 and 1, and the tie rule names the highest index, 1 | Same fixture file, cites PS3.3 C.7.6.2 Table C.7-10 (transcribed above) and the walk's tie behaviour (`getClosestStackImageIndexForPoint.js:35,47`) | Deriving the slice index from the tag, or reusing `closest_coplanar`, which measures IPP-to-IPP distance from a source plane, not from the cursor point (`link.rs:85-93`) | implementation |
| AC3 | Discriminating-slice fixture. Stack at z = 0, 10, 30, 40 with SpacingBetweenSlices = 5.0, cursor world z = 30.0. Nearest by actual projected position names index 2. The tag gives `30/5 = 6`, out of range for a 4-slice stack. The first projected gap gives `30/10 = 3`. The median gap of 10, 20, 10 is 10, so a median rule also gives 3. Only nearest-by-plane-distance names 2 | Same fixture file, cites PS3.3 C.7.6.2 Table C.7-10 and `lib.rs:5-8` | A uniform-spacing slice choice taken from the tag, the first gap or the median gap, each of which names the wrong slice here | implementation |
| AC4 | Refusals: a target series with a different or missing Frame of Reference UID draws nothing (`link.rs:51-59`, PS3.3 C.7.4.1.1.1 wording at `link.rs:47-49`). A non-finite cursor point or result refuses `degenerate`. A zero spacing on either axis of either plane refuses `degenerate` before projecting, checked as `link.rs:121-124` checks, with a one-row target fixture that would return a millimetre value read as an index without the check, because `index_to_world` substitutes 1.0 (`image_plane.rs:205-217`). A projection outside the target's Rows and Columns refuses `outside` per target, in page coordinates, edges included (`value.rs:53-54`) | Route test in `examples/folder-viewer/tests/`, new file following the existing route-test pattern (`tests/preview.rs` exists) | Drawing a cursor across frames of reference, a page-side inside test, or a zero-spacing projection silently read as an index | implementation |
| AC5 | In the canonical viewer, moving the pointer in the outlined source shows crosshair lines and the reference-cursor point in each linked target, over synthetic files written by the test as `link.mjs` writes its own (`tests/browser/link.mjs:10-12`) | New browser case `examples/folder-viewer/tests/browser/cursor.mjs`, started with `OCELLI_PORT=0` through tools/bench's pinned Playwright, as `link.mjs:12-14` describes | A JavaScript projection, a text-only readout, or a detached demo control counted as the cursor | integrated browser |
| AC6 | Pointer moves faster than replies: one cursor request in flight, the latest cursor ticket applied, a late reply discarded, and a target whose shown slice or plane list changed mid-flight, through `/link`, linked scroll or the user, leaves no stale cursor | Lifecycle section of `cursor.mjs`, the cursor's own ticket and the plane identity it carries (Scope item 3) | A late reply overwriting a newer cursor state, or a reply applied against a target plane that changed | integrated browser |
| AC7 | Existing linked workflows stay intact: `link.mjs`, `window-link.mjs` and the other permanent browser suites pass on the final tree | Existing suites, `examples/folder-viewer/tests/browser/` | The cursor layer breaking reference lines, linked scroll or window link | integration |
| AC8 | More matrix F-252 row (`more.html:160`) and the `use.html` link paragraph (`use.html:844`) state the actual viewer behaviour and its limits | Single-viewer inventory rows | Library-only status passed off as viewer availability, or the remote-route cut left unstated | integration |
| AC9 | Tier answer: the cursor is identical on tiers A, B and C, because it reads no pixels and creates no device (`link.rs:18`, `docs/lld/viewport.md:335-336`), the same attribute-only reasoning as `docs/lld/feature-availability.md:40-41`. The browser case observes the cursor drawing in the gate's headless Chromium, whatever tier that browser resolves at startup (the tier rule transcribed above), and establishes that observation, not the tier answer, which the attribute-only argument carries for all three tiers | Declared in `docs/lld/feature-availability.md` and observed once in the browser case | A tier branch that draws differently or a claimed GPU dependency | integrated browser observation, declaration for the rows |
| AC10 | Display-threshold fixture. AC1's source point, 3.2 mm off the sagittal target plane, is inside 5 mm and the target draws. A second point 10.0 mm off the same plane is outside and the target draws nothing, refused `threshold` | Same fixture file, `within_display_threshold` with `DISPLAY_THRESHOLD_MM` 5.0, cites `ReferenceCursors.js:20` and `:274-275` | No threshold, a cursor on every target regardless of plane distance, or the threshold checked in the page | implementation |
| AC11 | MPR preset cursor. On F-203's 1 by 3 MPR preset (F-203, "Lead rulings on the open questions, 2026-11-23", ruling 2, "F-252 builds its cursor on these cells"), moving the pointer over one MPR cell shows the cursor in the other two MPR cells, each plane moved through the cursor point subject to the threshold and the dead zone, the geometry resolved through F-203's plane provider (F-203, "Consumer and provider map", the row "Pointer value and patient position in an MPR cell") | `cursor.mjs` rows over the preset, with the fixture files the preset needs | A stack-only cursor, an MPR cursor computed in JavaScript, or an MPR cell that must hold an F-209 link before the cursor works | integrated browser |
| AC12 | Mixed directions. Stack source to MPR target: the MPR cell draws the cursor. MPR source to stack target: the stack target scrolls to the slice the reply names, by AC2's nearest-by-plane-distance rule | `cursor.mjs` rows with one stack cell beside the preset | A cursor that only works stack to stack, or an MPR source that never names a stack slice | integrated browser |
| AC13 | Control: `/link` refuses by name in an MPR cell (F-203, "Lead rulings for design pass 1, 2026-11-23", Readout and other consumers) while the cursor still works there, so the cursor's enable state is independent of the F-209 link | Existing link browser suites for the refusal, `cursor.mjs` for the cursor in the same cell | Coupling the cursor's enable state to `linkState` (`page.html:1674`) or to any F-209 link result | integrated browser |
| AC14 | Cursor-line rotation, per the lead ruling of 2026-11-24. On the 1 by 3 preset, dragging the cursor's line handle in one MPR cell rotates that cell's oblique plane about the cursor point and the other two MPR cells follow. One named drag has its angle hand-computed in a fixture, sign included, following cornerstone's sign and rounding (`CrosshairsTool.js:1067-1071`), and the rotation is about the cursor point with the plane normal as axis (`:1072-1077`) | Crate or route fixture for the hand-computed angle, plus a `cursor.mjs` drag row on the preset | A JavaScript angle, a rotation about the volume centre instead of the cursor point, MPR cells that do not follow, or the dedicated rotation-handle widgets standing in for the line handle | implementation fixture, integrated browser |

## Approach

The smallest implementation in terms of the transcribed source:

1. Write the AC1 to AC4 and AC10 fixtures first against the proposed
   functions. If any hand-computed row fails, the defect is in the
   plan or the crate, and the plan stops for review before any viewer code.
2. Add `project_point`, `within_display_threshold`,
   `nearest_slice_to_point` and `plane_through_point` to
   `crates/ocelli-viewport/src/link.rs`, composing
   `ImagePlane::index_to_world`, `slice_normal` and the inverse read-back.
3. Add the `/cursor` route body in `examples/folder-viewer/src/link.rs` and
   the route-table entry in `serve.rs`, resolving MPR cells through
   F-203's plane provider (F-203, "Consumer and provider map", the row
   "Pointer value and patient position in an MPR cell").
4. Add the page cursor state, its animation-frame slot, the `@ocelli/core`
   import and the overlay drawing in `page.html`.
5. Add the rotation angle computation beside F-203's plane provider with
   its hand-computed fixture, and the `rotate` wire line, per the lead
   ruling of 2026-11-24.
6. Add `cursor.mjs`, wire it into the `viewer-browser` arm of
   `bin/ocelli.sh`, then update `more.html` and `use.html`.

Rejected alternatives:

- Page-side projection in JavaScript. Geometry arithmetic exists once, in
  Rust, the operator ruling this plan inherits from the pixel rule.
- A new wasm export so the remote route can project. It grows the module
  against the size budget for a route this story does not open, the same
  rejection F-203 records in its "Approach" section, the rejected
  wasm-export alternative.
- Reusing `closest_coplanar` for cursor admission. It refuses orthogonal
  planes (`link.rs:77-84`, dot 0 is not above `COPLANAR_DOT` 0.9,
  `link.rs:28`), which is the primary cursor case.
- Extending the `/link` body with cursor lines. It reopens a frozen S46
  contract (`docs/sprints/BACKLOG.md:358`) for no gain over a new route.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:440`: F-203, F-209,
F-088. Status at planning: F-209 done (`BACKLOG.md:358`), F-088 done
(`BACKLOG.md:279`), F-203 pending in S49 (`BACKLOG.md:430`). Same-sprint
dependencies must be done before the consumer starts, as `/start-feature`
requires. A source review or partial checkpoint does not satisfy that
precondition.

Source-level dependencies: the F-088 crosshair functions in
`packages/core/src/crosshair.ts`, the `@ocelli/core` import path the page
already uses (`page.html:7`), the plane tokens `/file` reports
(`page.html:1670`), and F-203's plane provider for MPR cells (F-203,
"Consumer and provider map", the row "Pointer value and patient position in
an MPR cell").

Files that cannot have concurrent writers: `crates/ocelli-viewport/src/link.rs`,
`examples/folder-viewer/src/link.rs`, `serve.rs`, `page.html`, `more.html`,
`use.html`, `bin/ocelli.sh` and the new test files. The same-sprint writers
of `serve.rs` and `page.html`, named in their own plans: F-202 ("Dependencies,
write ownership and resources" lists `serve.rs` and `page.html`), F-245
("Named write map" lists both) and F-203 ("Dependencies, write ownership and
resources" lists both and names F-202 and F-245 as touching them too).
F-251 and F-253 declare in their own plans ("Approach and dependencies")
that no shared page, renderer, provider or ledger file has concurrent
writers. The implementation order and the shared-page rule of the sprint
plan apply. `bin/ocelli.sh` is in the write set because the `viewer-browser`
arm names its suites in the gate description (`bin/ocelli.sh:70`) and runs
each by path (`bin/ocelli.sh:336-356`), so an unwired `cursor.mjs` would
pass locally and never run in `gate --sprint`, and the invocation gets a
`--browser` variant where its siblings have one, as `window-link.mjs` has
(`bin/ocelli.sh:355-356`). No ledger, shader or GPU resource is written. No
browser or GPU exclusive slot is needed, because the cursor draws on the
existing overlay on every tier.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check` and
`bin/ocelli.sh test` for `ocelli-viewport`, the new route test file under
`examples/folder-viewer/tests/`, and
`node examples/folder-viewer/tests/browser/cursor.mjs` for the viewer.

Final required profile: the sprint gate set on the final staged integration
tree, recorded with exact source, binary, selected tests, direct exits and
observations. Any later plan, metadata, status or provider change invalidates
prior evidence.

Performance: this story adds no decode, no render and no GPU work. The
pointer requests ride the cursor's own animation-frame slot (Scope item 3),
so the viewer subjects of `tools/bench/subjects.json` are not expected to
move: `viewer.open` (`subjects.json:164`), `viewer.first_image` (`:176`),
`viewer.scroll_rate` (`:188`), `viewer.window_step` (`:200`),
`viewer.resident_memory` (`:212`), `viewer.colour_frame` (`:224`) and
`viewer.video_playback` (`:236`), plus the two MPR subjects F-203's ruling 5
registers this sprint (F-203, "Lead rulings on the open questions,
2026-11-23", ruling 5). If the implementation puts per-move work outside
that slot, that is a hot-path change and needs a named subject measured on
an idle host before and after, or it is recorded as open evidence, never
passed on a busy machine.

## Boundary and tier

- wasm-bindgen: not touched. The local route needs no export.
- Pixels across the boundary: not touched, no wasm export is added. On the
  local wire, page coordinates cross into Rust and back, converted by
  `ImagePoint::to_index` and `from_index` (`value.rs:67-79`), the
  conversion the `/link` reply already applies
  (`examples/folder-viewer/src/link.rs:190`).
- Render-loop allocation: none. Pointer events are batched into the
  cursor's own animation-frame slot (HLD section 26 rule,
  `docs/hld/23-performance-rules.md:26`), the route is stateless
  server-side, and the cursor path touches no GPU render loop.
- unsafe: none. No file in this story is one of the two permitted.
- Tier A (WebGPU): full. The cursor is a DOM overlay over the existing
  viewport drawing, reads no pixels and creates no device (`link.rs:18`),
  so it is identical to the tier C answer and needs no GPU branch. The
  argument is attribute-only, declared for all three tiers.
- Tier B (WebGL2): full. Same statement as tier A.
- Tier C (CPU): full. Same statement, the attribute-only precedent of
  `docs/lld/feature-availability.md:40-41`: a workflow that reads no pixels
  makes no difference to the tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1, the non-square-pixel projection `(0.5, 12.5)` against both wrong pairs `(2.0, 6.25)` and `(1.0, 6.25)`, hand-computed above, cites PS3.3 C.7.6.2.1.1 and 10.7.1.3 | `crates/ocelli-viewport/tests/link.rs` or sibling |
| fixture | AC2, the tag control and the tie naming the highest index, cites PS3.3 C.7.6.2 Table C.7-10 and `getClosestStackImageIndexForPoint.js:35,47` | same file |
| fixture | AC3, the discriminating stack where tag, first gap and median gap all name the wrong slice, cites PS3.3 C.7.6.2 Table C.7-10 and `lib.rs:5-8` | same file |
| fixture | AC10, the display threshold, 3.2 mm inside and 10.0 mm outside | same file |
| fixture | AC14, the hand-computed rotation angle for one named drag, sign included, cites `CrosshairsTool.js:1067-1077` | crate or route test beside F-203's plane provider |
| unit | AC4 refusals at the crate level: non-finite point, zero spacing refused before projecting, missing frame of reference, `outside` against Rows and Columns | same file |
| route | `/cursor` reply shape, per-target refusal names, frozen `/link` untouched, body cap derived like `/link`'s (`serve.rs:4561-4564` names the `/link` cap pattern) | `examples/folder-viewer/tests/`, new file |
| browser | AC5, AC6, AC9's observation, AC11, AC12, AC13, AC14's drag row, the canonical viewer workflow over the same fixture values | `examples/folder-viewer/tests/browser/cursor.mjs`, new |
| regression | AC7 suites | existing permanent suites |

## Parity surface covered

The "Tool classes | ~63" row of Appendix B
(`docs/hld/B-parity-surface.md:24`), the crosshair family. The reference pin
is cornerstone3D 5.8.2: `CrosshairsTool` draws one shared world tool centre
into each viewport (`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/CrosshairsTool.js:378`),
and `ReferenceCursors` is the closer pin for a pointer cursor, transcribed
with its configuration defaults, its sync gate, its threshold filter and its
`updateViewportImage` in "Normative source, transcribed" above
(`ReferenceCursors.js:14,17-23,135-137,274-275,277-310`), with the
differences from it listed in "What the specification does not cover". This
story establishes that a patient-space cursor propagates across linked
viewports of the showcase viewer, and, by the lead ruling of 2026-11-24,
that the cursor's line handle rotates the linked MPR planes about the
cursor point as cornerstone's centre rotation does
(`CrosshairsTool.js:1064-1077`). It does not establish CrosshairsTool's
dedicated rotation-handle widgets (`CrosshairsTool.js:572`), its
slab-thickness handles (F-253, `BACKLOG.md:441`) or ReferenceCursors'
reference-image-id labelling, and it does not touch the remote route.

## Deviations

The story states a tolerance, `DISPLAY_THRESHOLD_MM` at 5.0, but it is
cornerstone3D 5.8.2's own `ReferenceCursors` default
(`ReferenceCursors.js:20`), adopted by lead ruling, so it is a parity
adoption and introduces no deviation. The tier rows are full on all three
tiers, so D-07 is not engaged.

## LLD impact

`docs/lld/viewport.md` gains the cursor functions in its "Linked viewports"
section (`docs/lld/viewport.md:331-336`). `docs/lld/feature-availability.md`
gains the F-252 feature declaration row with its three tier states.
`docs/lld/public-api.md` gains the new functions beside the F-088
crosshair paragraph (`docs/lld/public-api.md:361`).

## User-facing documentation impact

`examples/folder-viewer/src/more.html`: the F-252 row at line 160 moves from
Partial to the actual state, naming local availability, the refusal rules,
the MPR availability from AC11 and the remote-route cut.
`examples/folder-viewer/src/use.html`: the link paragraph at line 844 gains
the cursor sentence the new functions justify. `README.md` only if its
feature list names the cursor, which is checked at implementation.

## Open questions

Questions 1 to 4 of the intake draft were resolved by the lead rulings of
2026-11-23 and are carried into the body: the route (ruling 1), the
projection and slab tolerance (ruling 2), the outside-target behaviour
(ruling 3) and the F-203 MPR cells (ruling 4). One question remains open.

1. Remote route. Default: follow F-203's cut and name the remote linked
   cursor unavailable (F-203, "What the specification does not cover", the
   remote-route bullet, and F-203, "Open questions", question 1). Affects
   AC8. Decision owner: operator, together with F-203 open question 1.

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
- **Q2.** Rotation of the other viewports and oblique cells following the cursor are split into a new story filed by the coordinator, with a new `ocelli-volume` oblique provider that can carry a centre and a roll, because F-203's two-angle oblique plane centred on the volume cannot represent cornerstone 5.8.2's CrosshairsTool rotation. In F-252 an oblique cell refuses to follow the cursor by name, and the More page names that gap against cornerstone with the new story's ID.
- **Q3.** The linked cursor is a toggled tool, off by default, as cornerstone's tools are activated, so hovering never scrolls other viewports unless the reader turns it on.
- **Q4.** The redesign states one rounding rule from the fractional still index that `HeldPlane::index_through_point` gives to a whole index, its order against the 0.5 mm dead zone, and the named refusal at the volume's edge, each with a hand-computed fixture row citing PS3.3 C.7.6.2, including a row exactly at each boundary.
- Every defect and smell in the review is applied in the redesign, its amendment text taken as the starting point and re-verified on the tree. The estimate is redone for the reduced scope.
