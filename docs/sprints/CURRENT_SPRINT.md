# Current sprint, S82

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s82`
**Opened**: 2026-12-26
**Goal**: Multi-server data sources within one study.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-149 | E35.7 | Multi-server data sources within one study | Rust | 8w | pending |

## What this sprint is

Allow one study in the Folder viewer to use images, annotations and AI
results from separate DICOMweb servers. Keep study-source selection with
the existing source controls. If the viewer reports the active image's
source, show it in Inspect.

## What is carried in

S81 closed at tag `s81` with F-148 complete. Mixed Compare supports point
correlation through a matching registration file or a manual point pair.
F-152 and F-153 remain deferred.

## Dependency order

F-149 depends on DICOMweb frame retrieval and tile caching, delivered by
F-144 in S77.

## The defect class this sprint is exposed to

When objects or responses come from different servers, a cache or late
response can attach an image, annotation or AI result to the wrong study
or viewport if it loses the identity of its source.

## What done means

Use the Folder viewer to open one study backed by separate synthetic
DICOMweb endpoints for images, annotations and AI results. Verify source
selection and ownership through the relevant viewer controls. Exercise
source changes and an unavailable source, then update the capability
matrix and standing browser acceptance.
