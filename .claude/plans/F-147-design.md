# F-147, Unified viewport model for whole-slide images and volumes

**Status**: approved
**Epic ref**: E35.5
**Sprint**: S80
**Estimate**: 14w

## Normative source, transcribed

HLD [section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> The viewport model gains a **`Pyramid` source** alongside Stack and Volume.

> A slide layer and a volume layer **share the annotation coordinate model** through the frame of reference. That is what makes correlation possible rather than merely adjacent.

HLD [section 16](../../docs/hld/13-core-types.md#16-core-types-coordinate-spaces):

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

The [S80 integration plan](../../docs/sprints/SPRINT_PLAN.md#sprint-s80)
places mixed layouts in Compare and assigns Navigate to the active viewport.
[PS3.3 C.7.4.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.4.html)
identifies a coordinate frame with Frame of Reference UID. A study can
contain several frames.
[PS3.3 C.8.12.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.2.html)
defines slide coordinates with X and Y in millimetres and Z in micrometres.
The scene carries the frame convention and available source metadata.

## What the specification does not cover

The HLD leaves the first mixed layout, placement controls, replacement
policy, and focus behavior to the design. Use one focused viewport for
Navigate and independent cameras. Open mixed Compare with one slide and one volume side by side. Allow
opening a volume in the first cell for the default entry, then placing
the open slide or volume in other cells of the existing Compare
grid, within existing renderer and layout limits.

## Problem and reproducer

At S79 merge `606c301d`, load the Folder viewer synthetic volume and open
a synthetic DICOMweb whole slide. Volume presentation uses viewport
cells. Whole-slide presentation mounts into a global overlay and the
global tools route to the slide whenever that overlay is active. There
is no Compare layout in which both sources remain visible and a viewport
selection determines the navigation target.

## Scope, API and compatibility

Use a bounded Rust scene model alongside the existing viewport code.
Represent a placement with a viewport ID, a revision and a typed source
of kind Stack, Volume or Pyramid. Attach source identity and optional
frame metadata. Treat patient and slide spatial conventions as distinct,
including when archive data omits a frame UID. F-148 owns explicit
correlation and cross-modality annotation behavior.

Use the existing Folder viewer volume provider and DICOMweb slide
provider. Preserve standalone entry points and controls. Enter the mixed
layout through Compare. The scene contract exchanges structural
operations and metadata at the native viewer boundary. Each accepted
operation produces a scene snapshot with focused viewport, viewport
identities, placements and revisions. Cameras, paint scheduling, frame
transport and pointer handling remain owned by the existing providers.
A navigation event resolves its active placement locally. The browser
uses the current scene snapshot and the owning provider's request or
worker identities to verify publication. The native route checks the
Pyramid identity and coordinate metadata against its live session. The
browser verifies each local placement against its current series
inventory. A new volume placement waits for its worker's first
accepted draw before the layout commits. Keep the current renderers and
Wasm export surface.

## Consumer and provider map

| Consumer | Concrete provider | Caller context and policy | Observable output |
| --- | --- | --- | --- |
| Compare | Rust viewport scene and Folder viewer layout | Validate available inputs, placements and focus | Slide and volume visible with distinct viewport identities |
| Whole-slide cell | `mountSlide` and native slide session | Own slide pan, zoom, level and accepted frame jobs | Draw slide tiles inside the owning cell |
| Volume cell | Existing volume layout and rendering provider | Own volume selection, camera and render jobs | Draw volume output inside the owning cell |
| Navigate | Active scene placement and its provider | Resolve tools against the active source and tier | Only the focused viewport responds to a supported command |
| Standalone routes | Existing slide and volume owners | Keep their entry points and settings | Existing browser contract |
| Coordinate consumers | Rust scene placement and typed core spaces | Pair frame metadata with source identity and coordinate convention | Missing frame stays unknown, available UIDs stay attached to the right source |

## State transitions and invariants

| Starting state | Event | Result | Refusal and preserved state |
| --- | --- | --- | --- |
| Standalone source or existing scene | Enter mixed Compare | One accepted layout with a resolvable focus | Missing or incompatible placement leaves the current display usable |
| Mixed Compare | Focus another cell | Active tools derive from the new placement | Hidden or retired IDs cannot acquire focus |
| Mixed Compare | Resize or repeat the same placement | Update cell dimensions through existing owners | Retain source identity and camera for the current placements, and keep a newer focus where visible |
| Mixed Compare | Replace or retire a placement | Advance its revision at commit and retire obsolete work | Failed replacement leaves the previous placement usable |
| Provider work in flight | Result arrives | Publish to its current owning cell | Ignore obsolete placement and provider revisions |
| Mixed Compare | Exit | Retire mixed ownership and return to a supported layout | Late work cannot paint into a reused cell |

## Ownership, commit and recovery

| Resource | Owner | Lifetime identity | Commit point | Failure and replay |
| --- | --- | --- | --- | --- |
| Source placement and focus | Rust viewport scene | Viewport ID and placement revision | Validated scene update | Rejected updates preserve the prior scene. Identical placements retain ownership. |
| Slide tiles and colour settings | Current slide controller and native session | Placement revision plus slide session and request | Current controller paints at the admitted placement revision | Existing partial-display and recovery policy applies. Retirement aborts pending work. |
| Volume surface and camera | Current volume renderer and cell owner | Placement revision plus worker and render identity | First current provider presentation admits a new volume placement | Preserve valid state on a refused transition and retire work before reuse. |
| Presentation bindings | Folder viewer scene adapter | Current accepted snapshot | Bind cells and Navigate together | Keep prior visible bindings when staging fails. |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Stage |
| --- | --- | --- | --- | --- |
| AC1 | Open mixed Compare with a synthetic DICOMweb slide and a synthetic volume | Actual Chromium sees live, distinct slide and volume output at disjoint cell bounds | Global overlay or placeholder image | Feature and integrated |
| AC2 | Focus each cell and exercise its Navigate controls | Browser verifies slide zoom or pan and volume navigation alter the targeted image independently | Global focus or camera coupling | Feature and integrated |
| AC3 | Delay provider work while replacing, resizing, refusing a placement and exiting | Rust scene lifecycle tests and browser stale-publication case include recovery and repeat | Reused DOM position accepts a retired payload, or refusal clears the usable layout | Feature and integrated |
| AC4 | Admit slide and patient sources with known, absent and coincident frame metadata | Native typed placement cases preserve identities and conventions | Coordinate compatibility inferred from a study or equal UID alone | Feature |
| AC5 | Open standalone slide and volume again | Existing slide colour, pan and zoom cases and supported volume acceptance | Mixed layout regresses either standalone route | Feature and integrated |
| AC6 | Exercise the initial two-up layout and relocate sources into other grid cells | Browser verifies placement and refusal behavior at that limit | Additional modes exposed but fail, or valid grid placements disappear | Feature and integrated |
| AC7 | Stage the final tree and run consolidated verification | Sprint profile, baseline comparison, installed-browser evidence and size gate | Unstaged checks or unsupported tier claims | Integrated |

## Approach

Add source placement and lifecycle transitions to `ocelli-viewport`.
Wire the structural scene through the native Folder viewer and expose
the accepted placements to `page.html`. Adapt the current whole-slide
controller to mount in its owning cell when Compare is active. Preserve
the existing standalone target. Reuse volume cell layout and provider
ownership. Make focus resolve the active source for Navigate. Use the
same scene placement model for the existing source kinds and share its
coordinate envelope with later annotation work. A global slide overlay
above the volume cannot provide independently selectable cells.

## Dependencies, write ownership and resources

F-144 supplies the slide session. F-145 and F-146 supply its profile
and channel behavior. The existing volume layout and worker supply
rendering and camera state. This story owns the shared Rust placement
model, Folder viewer layout and route integration, focused tests and
documentation. F-148 consumes the frame-aware model in S81. S80 builds
serially. Equipped verification uses the local browser and GPU.

## Verification and evidence reuse

Keep synthetic source inputs and browser selectors in permanent tests.
Inspect mixed layout pixels and placement behavior through the actual
Folder viewer in Chromium. Run the focused native viewport and Folder
viewer tests via `bin/ocelli.sh test ocelli-viewport` and
`bin/ocelli.sh test ocelli-folder-viewer`. Run the existing
`tests/browser/whole-slide.mjs` and `tests/browser/mpr.mjs` cases and
the standing `whole-slide.mjs --mixed` receipt on the release Folder viewer. Run
the staged sprint profile with the
established comparison workload and thresholds on the equipped host.
Keep the S79 comparison baseline until the verification procedure
authorizes an update. The release Wasm gate retains the 2,317,649 B
ceiling. Re-run affected acceptance and the required final gates after
relevant source, test, build or completion metadata changes.
The existing 74-view reference gate has no mixed slide and volume case.
AC1 through AC3 and AC6 require the dedicated browser results.

## Boundary and tier

- wasm-bindgen: untouched
- Pixels across the boundary: existing providers and transports
- Render-loop allocation: existing provider allocations and surfaces
- unsafe: none
- Tier A (WebGPU): mixed presentation with existing Tier A volume support
- Tier B (WebGL2): mixed presentation with existing supported volume modes
- Tier C (CPU): mixed presentation for inputs supported by the CPU volume provider, with the existing lower-tier mode limits

## Tests

| Category | What it proves | Where |
| --- | --- | --- |
| Model | Placement uniqueness, focus, refusal, revision and frame convention | `ocelli-viewport` native tests |
| Integration | Structural scene operations, stale results and existing provider ownership | Folder viewer native and browser tests |
| Fixture | Visible asymmetric slide and volume data through existing geometry providers | Existing synthetic DICOMweb, slide and volume inputs |

## Parity surface covered

Existing STACK, ORTHOGRAPHIC and WHOLE_SLIDE viewport types in
[Appendix B](../../docs/hld/B-parity-surface.md), as applicable to their
source and renderer. This story adds mixed presentation.

## Deviations

None.

## LLD impact

Update `docs/lld/viewport.md` for scene placement and focus and
`docs/lld/dicomweb.md` for slide placement and retirement in Compare.

## User-facing documentation impact

Update README, the Folder viewer capability matrix, Use and More for
the supported Compare layout and active viewport controls. Add the
feature entry to CHANGELOG.

## Open questions

Resolved in the S80 design round. The operator approved mixed sources
throughout the Compare grid and asked to start with one slide and one
volume side by side. The two-up arrangement is the default. Grid
placement is available after entry.
