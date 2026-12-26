# F-144, Retrieve and cache visible whole-slide frames

**Status**: approved
**Epic ref**: E35.2
**Sprint**: S77
**Estimate**: 10w

## Normative source, transcribed

From [HLD section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> **Frame-level DICOMweb retrieval** [ … ] pull the individual frames that fill viewport tiles, never whole instances. Mandatory at gigapixel scale.

[PS3.18 10.4](https://dicom.nema.org/medical/Dicom/current/output/chtml/part18/sect_10.4.html)
defines series metadata as a JSON array excluding bulk data and file
meta information. WADO-RS Frames uses one-based SOP-local frame numbers.
For a single native frame, require the matching multipart part and
negotiate Explicit VR Little Endian octet-stream. The response's
Content-Location supplies frame identity. The metadata's tile shape
and pixel module bound the accepted payload.

## What the specification does not cover

Use the configured DICOMweb Studies service root for both metadata
and Frames. One explicit Open whole slide action in the selected
series opens a single slide in Images. Start with archives that provide
8-bit interleaved RGB or MONOCHROME2 through the requested native
representation. Report unsupported pixel layouts and response syntaxes.
Archives can transcode a stored compressed instance to the requested
wire representation. F-145 owns the slide ICC pipeline, F-146 owns
optical path blending, and F-147 owns a unified scene. Select a single
optical path and focal plane automatically and keep that selection
consistent across used levels by matching the declared optical channel
and resolving one physical plane per level. State the active scope in help and
the capability matrix.

## Problem and reproducer

F-143 resolves acquired tile dimensions and frame positions from local
Part 10 inputs. The showcase DICOMweb panel can select a series, but
its instance workflow loads a whole file. A gigapixel slide must open
its metadata, then fetch and cache exactly the frames demanded by
the visible view when navigating.

## Scope, API and compatibility

Add a metadata-only DICOM JSON admission path in ocelli-dicom that
reuses F-143's discovery, preserves its existing Part 10 API and keeps
transfer negotiation separate from source metadata. Add a bounded
single-frame response reader beside the existing WADO multipart
parser. The native Folder viewer owns slide source admission,
visible-address planning, and a byte-budgeted LRU. The browser owns
HTTP and its current view generation. Reuse its configured DICOMweb
origin and existing Navigate Pan, Zoom, and Fit controls. A local view
can be restored from the DICOMweb panel.

## Consumer and provider map

| Consumer | Provider | Policy | Observable output |
|----------|----------|--------|-------------------|
| DICOMweb series selection | Metadata-only native admission | Bind study, series and SOP; honor sparse gaps | Admitted levels and a slide session |
| Active slide camera | F-143 geometry and Rust culling | Select level by physical sampling; keep lens in finest-level coordinates | Addresses and destinations for intersecting tiles |
| Frame retrieval | Browser configured origin and native WADO parser | One frame per request; bind URI, syntax, exact dimensions and length | Accepted tile or explicit missing/refused result |
| Revisit or late reply | Native byte budget and browser view generation | Cache within the original source session; retire old painting work | Reuse valid tiles and preserve the current view |

## State transitions and invariants

The browser creates a fresh source generation before an explicit open.
A pan or zoom advances its view generation and cancels stale fetches.
A frame response can enter only its original live source's cache and
can draw only into the camera generation still asking for it. Each
tile key identifies its admitted SOP-local frame, independently of
its screen position. A missing tile stays blank and other tiles keep
drawing. An invalid response does not replace a valid cached frame.

Only visible tile rows and columns are enumerated for full layouts.
Sparse data uses its retained addresses. Respect matrix bounds and
encoded edge padding separately when sizing a source rectangle.
Use a fixed request concurrency and cap metadata, each frame response,
the plan size, the decoded cache and live source sessions.

## Ownership, commit and recovery

The configured browser transport performs CORS GETs. The native process
has no archive client. Only the admitted source and response payload
reach its slide routes. Admission and the cache are in memory. Closing
the slide or changing sources aborts jobs, releases the session, and
restores the existing local content. Failed or unsupported requests
preserve other completed tiles and may be retried on a later view.

## Numbered acceptance inventory

| ID | Trigger and expected result | Observation | Wrong implementation rejected | Stage |
|----|-----------------------------|-------------|------------------------------|-------|
| AC1 | A real browser selects a synthetic DICOMweb whole-slide series | Series metadata and individual one-based Frames requests, with colored tiles painted | Downloading whole instances or treating metadata as one image | Feature browser |
| AC2 | Navigate Zoom and Pan at distinct resolutions and positions | Hand-derived visible source IDs and final canvas samples, including edge or sparse holes | Global grid assumptions, fetching all tiles or swapping coordinates | Feature browser |
| AC3 | Return to a view, and deliver or abort an older request after navigation | Reused requests and current canvas samples, source generation matches | Cache keyed only by frame ordinal or stale painting | Feature browser |
| AC4 | Wrong media type, response identity, declared shape or bytes | Native refuses and retains prior cache; valid adjacent response succeeds | Cache poisoning or a wrong-sized tile drawn as valid | Feature native/browser |
| AC5 | Large full grids and cache pressure | Bounded range enumeration and LRU eviction/revisit | Allocation proportional to the entire full matrix or unbounded cache | Feature native |
| AC6 | Existing viewer and oracle routes | Equipped standing browser, sprint gate and standard comparison | Changes to existing navigation and package consumers | Sprint |

## Approach

Reuse the JSON parser and F-143 validation through a shared metadata
reader. Use the existing byte-accounted LRU for accepted display
tiles. Serve the slide controllers lazily as a Folder viewer module.
Place the opening action on the DICOMweb series choice and use the
Navigate ribbon for interaction. Add a scope leaf, rendered capability
row, sealed workflow receipt and explicit source limitations to the
existing standing browser gate.

## Dependencies, write ownership and resources

F-143 is complete. One serial story touches DICOM discovery, the
folder viewer's native request routes and browser code, and the delivery
records. Use an independent read-only microscope and serialize all
equipped GPU runs.

## Verification and evidence reuse

Use entirely synthetic Part 10 and DICOM JSON geometry and synthetic
WADO parts, with documented frame and canvas expectations. Run the
focused native and actual Chromium tests, then the feature floor and
corpus. Run the full equipped sprint profile and the standard candidate
comparison on the final staged tree.

## Boundary and tier

- wasm-bindgen: unchanged.
- Pixels across the Wasm boundary: none.
- Render-loop allocation: none added to the existing renderer.
- unsafe: none.
The dedicated native frame and Canvas 2D route runs independently of the
stack and volume renderer tiers.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | Derived tile locations and visible frame numbers under PS3.3 C.7.6.17.3 and PS3.18 10.4 | Rust metadata, planning and WADO tests |
| Lifecycle | Identity, eviction, source rejection, and late response handling | Native and real Chromium |
| Standing | The existing Navigate controls cause actual frame-only requests | Folder viewer browser catalogue |

## Parity surface covered

Frame fetching for the whole-slide route. Existing raster reference
qualification has no paired whole-slide observation.

## Deviations

None proposed.

## LLD impact

Update the DICOM ingest and DICOMweb LLD for shared discovery, tile
transport, render ownership and cache bounds.

## User-facing documentation impact

README, Use, More and changelog describe the observed slide workflow
and supported representations.

## Open questions

None.
