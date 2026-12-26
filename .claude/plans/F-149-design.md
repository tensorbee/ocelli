# F-149, Multi-server data sources within one study

**Status**: approved
**Epic ref**: E35.7
**Sprint**: S82
**Estimate**: 8w

## Normative source, transcribed

HLD 03, Architecture and crates:

> The shell is TypeScript on the main thread: DOM, pointer events, the SVG annotation layer, tool interaction state, framework bindings, and DICOMweb fetch and authentication. The core is Rust running in workers. Between them sits a deliberately narrow boundary carrying commands down, bulk bytes down, and events up.

HLD 26, section 35, Whole-slide imaging in the same scene graph:

> - A slide layer and a volume layer **share the annotation coordinate model** through the frame of reference. That is what makes correlation possible rather than merely adjacent.

Allocation E35.7:

> Images, annotations and AI results on three DICOMweb servers

The sprint plan places source selection with existing controls and active
image provenance in Inspect. PS3.18 section 10 defines the Studies Service
resources. PS3.3 A.35 and A.51 define SR and SEG. A.87 and C.37.1.2
define Microscopy Bulk Simple Annotations and their coordinate conventions.

## What the specification does not cover

The HLD does not define multi-archive configuration, discovery policy,
supported derived-object classes, or precedence when endpoint contents overlap.

## Problem and reproducer

Configure the native Folder viewer with one image archive. Use synthetic
archives with the same Study Instance UID and disjoint series. The current
DICOMweb panel can browse only the configured image archive. An SR and a SEG
on separate services therefore cannot be selected from that study.
The current SR placement code addresses folder images. The existing remote
SEG command retrieves the SEG remotely but applies it to a local volume.
Remote volume construction currently refuses retention of the source planes
used for SEG alignment. The new browser case must use the image archive too.

## Scope, API and compatibility

Use administrator-configured roles for images, annotations and AI results,
with result selection under DICOMweb. Existing installations
use the same image configuration and browse path. Supplementary archives
use explicit read operations for the open study. Support TID 1500 SR measurement annotations and binary DICOM SEG AI outlines
on a matching acquired remote image. Support whole-slide Microscopy Bulk
Simple Annotations with 2D VOLUME coordinates referenced to the displayed
pyramid, using its existing coordinate mapping. Limit ANN to exact referenced
image geometry and supported primitives. Report unsupported coordinates,
references, or geometry before any overlay is committed.
Source identity and the study selection constrain every result. Native
configuration validates URLs and supplies only configured browser origins.

## Consumer and provider map

| Consumer | Provider | Context | Observable output |
|----------|----------|---------|-------------------|
| DICOMweb image panel, Inspect, whole slide | Current image provider and slide session | Selected image archive plus normal instance validation | Image source and existing browsing behavior |
| Annotation discovery and selection | Independent configured Studies Service and existing SR reader | Exact study and supported referenced image or frame | Archive-qualified SR measurements |
| Whole-slide ANN selection | Annotations Studies Service and native ANN projection | Selected study and exact referenced source image matrix | ANN graphics follow the slide camera |
| AI discovery and selection | Independent configured Studies Service and existing SEG ingestion | Exact study and qualified source references or spatial frame | Archive-qualified SEG outline through the supported viewer route |

## State transitions and invariants

| Entry point | Input | Result | Refusal |
|-------------|-------|--------|---------|
| DICOMweb study | Choose a result source | Query that service for the selected study | Keep the open image on network or validation failure |
| Results | Load a qualified object | Publish in the captured image context with its archive provenance | Reject a stale or mismatched reply before publication |
| Image or source switch | Replace the active context | Retire pending work and obsolete result state | Late replies have no effect |

## Ownership, commit and recovery

| Resource | Acquired by | Lifetime identity | Commit point | Failure or duplicate |
|----------|-------------|-------------------|--------------|----------------------|
| Discovery | Separate role provider | Role, configured source, selected study and request | Current shortlist publication | Failure preserves the image and permits retry |
| Object payload | Its configured provider | Source and study, series and instance identity | Validated read in the captured context | Abandon stale payloads, avoid repeating identical committed marks |
| Result display | Active image or volume consumer | Source and viewport owner | Qualified visible result | Refusal retains prior usable view |

## Numbered acceptance inventory

| ID | Expected behavior | Evidence | Wrong implementation rejected | Stage |
|----|-------------------|----------|-------------------------------|-------|
| AC1 | Three configured servers contribute to a single study, each for its role | Browser clicks and per-origin request witnesses | All operations use the image base URL | Feature and equipped sprint |
| AC2 | Supported SR and SEG are opened from their independent sources and visibly qualified | Synthetic references, known mark coordinates and segmentation outline | Listing an object counts as consuming it | Feature and equipped sprint |
| AC5 | Whole-slide ANN from the annotations archive overlays the referenced slide | Known image-relative geometry and actual whole-slide draw, then pan and change source | ANN from another image is drawn in this matrix | Feature and equipped sprint |
| AC3 | Wrong study or source reference, unavailable endpoint, repeated action and stale reply have safe observable outcomes | Native config/route tests and delayed HTTP browser responses | UID-only result cache and premature image replacement | Feature and equipped sprint |
| AC4 | Unconfigured and single-source routes retain their existing behavior | Existing native and browser cases | Multi-source configuration required everywhere | Feature and equipped sprint |

## Approach

Reuse the native viewer configuration and CSP origin validation in
`dicomweb.rs` and `serve.rs`, the shell's existing DICOMweb provider and
per-request identity validation, and the current generated SR and SEG reader
artifacts. Put multi-source selection beside existing DICOMweb controls.
For SR, qualify the document against the actual displayed image and publish
marks without writing into the local folder's annotation store. For SEG,
bind reference validation to the acquired archive image or volume. Do not
route around that check by feeding the result to an unrelated local volume.
Exercise rendered results and observe endpoint requests before qualifying
the capability.

## Dependencies, write ownership and resources

F-144 is complete. The wave is serial and owns Folder viewer code,
DICOMweb configuration, its standing browser harness and associated sprint
and user documentation. Browser and GPU runs are serial.

## Verification and evidence reuse

Observe semantic RED against the S81 release with the multi-server case.
Run targeted native configuration, identity and browser checks. The fixture
uses three loopback origins, generated DICOM data and deterministic geometry.
Challenge one wrong-provider implementation with the same fixture. Finish
with the feature floor and corpus, then the equipped sprint verification,
comparison and independent review against the exact staged tree.

## Boundary and tier

- wasm-bindgen: existing releases only
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): source routing is independent of tier. Existing render support applies.
- Tier B (WebGL2): source routing is independent of tier. Existing render support applies.
- Tier C (CPU): source routing is independent of tier. Existing render support applies.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Unit | Bounded configuration and archive identity | Folder viewer native tests |
| Browser | Actual separate archives, rendered result and stale/refused paths | Folder viewer standing Chromium workflow |
| Fixture | Known SR reference and SEG mask on generated images, PS3.3 A.35, A.51 and C.37.1.2 | Synthetic browser source generators |

## Parity surface covered

Appendix B, Adapters. Qualify only the selected SR TID 1500 and SEG routes.
Source federation has no standalone Appendix B row.

## Deviations

None proposed.

## LLD impact

DICOMweb configuration, lifecycle and result provenance.

## User-facing documentation impact

README, Use, More and CHANGELOG will show setup, source selection and the
supported result types. The viewer inventory and standing workflow will
record the exercised route.

## Open questions

Resolved by the operator in the consolidated S82 design round. Configure
approved servers at launch, keep TID 1500 SR measurements and binary SEG AI
outlines, and include whole-slide ANN overlays.
