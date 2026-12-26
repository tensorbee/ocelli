# F-148, Cross-modality annotation correlation

**Status**: approved
**Epic ref**: E35.6
**Sprint**: S81
**Estimate**: 12w

## Normative source, transcribed

[HLD section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> A slide layer and a volume layer **share the annotation coordinate model** through the frame of reference. That is what makes correlation possible rather than merely adjacent.

[HLD section 16](../../docs/hld/13-core-types.md#16-core-types-coordinate-spaces):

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

The [S81 viewer plan](../../docs/sprints/SPRINT_PLAN.md#sprint-s81)
places correlation controls with the selected annotation in Annotations
and uses Compare for linked viewports.

[PS3.3 C.7.4.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.4.html)
defines the spatial frame identifier.
[PS3.3 C.8.12.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.2.html)
defines native slide X and Y in millimetres and Z in micrometres.
[PS3.3 C.8.12.14.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.14.html)
defines the slide matrix origin and orientation.
[PS3.3 C.7.6.2.1.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.2.html)
defines patient-space pixel-center positions and direction cosines.
[PS3.3 C.20.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.20.2.html)
defines a row-major homogeneous transform from the source frame to the
registered frame. A common study UID supplies no spatial correspondence.

## What the specification does not cover

The HLD leaves the source of correspondence, initial annotation shapes,
persistence, display behavior and refusal policy to the design. Deliver
point annotations as the first shape. Keep correlation records local to
the current mixed Compare session. Admit a supplied registration when
available. Otherwise let the reader explicitly pair two points.

## Problem and reproducer

At S80 merge `d8b7aff9`, open a synthetic DICOMweb slide and a local
synthetic CT in mixed Compare. Each viewport carries a source revision
and frame convention. Annotations has no action to relate a point on
the slide to a point in the volume. The slide renderer has a displayed
camera and visible tile plan. The volume worker publishes acquired plane
geometry. Each supplies the point in its own spatial frame.

## Scope, API and compatibility

Use a local point correspondence between the open slide and an acquired
volume view. The selected annotation in Annotations opens its
correspondence in Compare. Pan, Zoom, and volume slice controls preserve
their viewport ownership. Use the current slide session and acquired
volume provider. Keep existing annotation documents and rendering
providers usable through their established routes.

A bounded native route accepts a source-qualified slide observation with
its live session, level, tile SOP and frame. The browser admits or rejects
the result against its current scene placement revision and rendered
snapshot. Rust resolves physical coordinates under typed slide and
patient conventions. Store each point with source identity, frame UID,
coordinate convention and millimetre-normalized position. A missing frame,
unknown orientation, missing acquisition or obsolete presentation
refuses correlation. Expose selected correspondence and a distinct
derived indicator at the target. Restrict the first consumer to
supported acquired geometry. A target uses its nearest in-range acquired
slice. A moved target is checked against the matching DICOM plane and its
marker is calculated again after that slice presents. The existing
linked-cursor distance and extent policy bounds navigation.

Registration import accepts a small local file with explicit slide
and patient Frame of Reference UIDs, coordinate units and a single
row-major affine from slide millimetres to patient LPS millimetres.
Check the finite homogeneous affine and its inverse in Rust. Convert
slide Z from micrometres once at this boundary. Establish validity for
this scene pair before projection. The wire contract is Ocelli's
registration import. DICOM REG object parsing requires separate scope.

Manual pairing records two operator-selected physical points from
the two acquired sources. Each pair is an explicit correspondence.
More pairs add independent correspondences. They do not define a
projection for a third location.

## Consumer and provider map

| Consumer | Provider | Caller policy | Observable output |
| --- | --- | --- | --- |
| Selected annotation in Annotations | Point correlation model | Select the current source and a qualified destination | Paired point and status |
| Whole-slide cell | Existing slide plan, camera and frame geometry | Resolve the committed tile and focal plane | Slide position and marker |
| Acquired volume cell | Existing worker plane and spatial facts | Use its current acquired geometry and frame | Patient position and marker |
| Compare focus action | Current scene placement and provider navigation | Recheck the selected point, pair, frame and placement | Focus the destination when the user requests it |
| Existing marks and document flows | Existing annotation owners | Preserve their entry points and data model | Existing marks and export behavior |

## State transitions and invariants

| Entry | Event | Result | Refusal |
| --- | --- | --- | --- |
| Mixed Compare with a drawn source | Record or select a point | A source-scoped physical point is available | A stale draw or unsupported geometry leaves no new point |
| Selected point | Resolve correspondence | The qualified destination receives a derived locator | Missing mapping, frame mismatch or out-of-bounds destination keeps the current usable presentation |
| Resolved target | Zoom, pan, or move within the grid | The physical point reprojects in its current owning view | Off-screen or off-plane indicators are hidden |
| Request in flight | Select another point, replace source or exit | Current selection and placement own future output | Delayed output is discarded |
| Committed correspondence | Deselect, remove or close | Remove the derived indicator and retire pending work | Retry resolves a new current observation |

## Ownership, commit and recovery

| Resource | Owner | Lifetime | Commit point | Failure and replay |
| --- | --- | --- | --- | --- |
| Slide observation | Native slide session and committed camera | Source session, accepted draw and placement | Qualified physical point | Refuse stale positions and unacquired tiles |
| Volume observation | Current acquired renderer | Worker generation, residency, acquired draw and placement | Qualified physical point | Refuse unavailable or stale geometry |
| Correspondence | Rust coordinate model and active client selection | Source pair and selection revision | Accepted pair or approved transform and point | Preserve last accepted correspondence after refusal |
| Destination locator | Compare placement presenter | Accepted correspondence and currently presented target | Marker published or navigation accepted | Hide retired markers, ignore overwritten work |
| Import or manual pairing | Annotations control | Current mixed session and source pair | Rust accepts the complete input | Repeated matching input retains one entry |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Stage |
| --- | --- | --- | --- | --- |
| AC1 | Mark or select a physical point in the live mixed Compare scene | Chromium drives the public Annotations controls | Static markers or metadata-only route | Feature and integrated |
| AC2 | Resolve a counterpart and show or focus its qualified target | Asymmetric synthetic slide and CT cover both physical coordinate conventions | Pixel-to-pixel copying, reversed axes, wrong units or stale slice | Feature and integrated |
| AC3 | Refuse a missing frame, unsupported point, registration mismatch or incomplete manual pair | Native cases and actual browser route | Guessing another frame or applying a partial pairing | Feature and integrated |
| AC4 | Change selection, move the slide, replace source and release a held response | Chromium checks retirement and valid retry | Wrong-source marker or stale navigation | Feature and integrated |
| AC5 | Reopen standalone slide and acquired volume and exercise S80 controls | Standing slide, mixed Compare and volume cases | Overwritten camera or annotation behavior | Feature and integrated |
| AC6 | Exercise both correspondence inputs and use its output in Compare | Actual stable browser control and native fixture | Capability only reachable through a development API | Feature and integrated |
| AC7 | Stage the final tree and run required verification | Equipped sprint gates, exact browser coverage and reference comparison | Stale or unbound evidence | Integrated |

## Approach

Build on `ocelli-viewport::scene`, `ocelli-core::space`, the native
Folder viewer slide session and the acquired volume observation provider.
Keep physical frame qualification and transform arithmetic in Rust.
Use the committed renderer facts for UI projection. Add the smallest
annotation interaction that selects and inspects a point correspondence,
and publish markers through each viewport's existing presentation
bounds. The S61 translation search assumes comparable scalar volumes.
Slide-to-volume correspondence uses its own spatial evidence.

## Dependencies, write ownership and resources

F-147 is complete and supplies the three source variants, the scene
placement revisions and mixed Compare. The slide and volume providers
own their current draw identities. F-148 owns the point model, source
conversion, annotation controls, fixtures, standing workflow receipt and
documentation. The one-story build wave is serial. Browser and GPU
verification run on the equipped host.

## Verification and evidence reuse

Use synthetic slide metadata and synthetic CT frames. Hand-check
asymmetric row and column spacings, nonzero origins and rotated axes
against the cited modules. In a slide fixture with origin (14, 9) mm,
column direction (0, 1), row direction (-1, 0), column spacing 0.02 mm
and row spacing 0.03 mm, zero-based center indices (25, 10) give
(13.7, 9.5) mm. A 250 micrometre focal offset gives Z 0.25 mm when
normalizing for the registration option. Pin the appropriate independent
destination expectation from the independent affine and manually selected volume point.

Run focused viewport and native Folder viewer tests, and exercise the
actual Folder viewer in Chromium. Capture semantic RED at the S80 merge
and restore GREEN after a targeted coordinate or placement-binding
mutation. Retain the standing whole-slide, mixed Compare and MPR
acceptance. Run the staged feature floor and corpus, then the equipped
sprint profile and the established reference comparison. The reference
workload has no mixed annotation case. Verify AC1, AC2, AC4 and AC6
through the dedicated browser evidence. The release Wasm budget applies.

## Boundary and tier

- wasm-bindgen: existing exports
- Pixels across the boundary: existing renderer paths
- Render-loop allocation: existing renderers, marker updates on selection or redraw
- unsafe: none
- Tier A, WebGPU: use acquired geometry and the native point model
- Tier B, WebGL2: use acquired geometry and the native point model
- Tier C, CPU: use acquired geometry and the native point model

## Tests

| Category | What it proves | Where |
| --- | --- | --- |
| Fixture | Physical point and destination expectations from PS3.3 C.8.12.2, C.8.12.14.1.2, C.7.6.2.1.1 and C.20.2 where applicable | Native scene and Folder viewer |
| Lifecycle | Missing frame, superseded selection, duplicate and refusal recovery | Native tests and public Chromium case |
| Integration | Actual markers, source identity and viewport movement | Standing Folder viewer browser suite |

## Parity surface covered

Point annotation and navigation across the existing WHOLE_SLIDE and
volume viewport types in [Appendix B](../../docs/hld/B-parity-surface.md).

## Deviations

None.

## LLD impact

Update `docs/lld/viewport.md` for point annotations, source identity,
and destination navigation. Update `docs/lld/dicomweb.md` for the slide
observation and its session lifetime.

## User-facing documentation impact

Update README, Use, More and CHANGELOG for the registration import and manual pairing, supported sources and the destination action.

## Open questions

Resolved in the S81 design round. The operator chose both methods.
Apply an admitted registration for matching open sources when supplied.
Otherwise use manual point pairs. A refused import preserves the
currently usable method. Removing a registration permits new manual
pairs. The viewer identifies projected and manually paired positions.
