# Current sprint, S77

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s77`
**Opened**: 2026-12-26
**Goal**: Frame-level DICOMweb tile retrieval and tile cache.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-144 | E35.2 | Frame-level DICOMweb tile retrieval and tile cache | Rust | 10w | pending |

## What this sprint is

Retrieve and cache the individual DICOMweb frames that supply visible
whole-slide tiles. Use the discovered pyramid to select a resolution
and request only the frames needed for the view. Exercise tile loading
through the existing Navigate zoom and pan controls.

## What is carried in

S76 closed at tag `s76` with F-143 complete. The Rust metadata API
provides the discovered levels, per-instance tile sizes and SOP-local
frame addresses. Sparse positions and missing frames are represented
explicitly. F-152 and F-153 remain deferred.

## Dependency order

F-144 depends on F-143, which is done. F-147 and F-149 depend on F-144.

## The defect class this sprint is exposed to

A request or cache entry can confuse the same frame number from two
different SOP instances, or a tile from a different resolution or
optical path. A late response after pan or zoom can also fill the
current view with tiles selected for the previous view.

## What done means

Through the showcase viewer, zoom and pan a synthetic whole-slide
source against DICOMweb. Observe requests for the individual visible
frames, cache reuse when returning to a view, and correct handling of
missing tiles and late responses. Verify that the viewer uses
frame retrieval throughout this workflow.
