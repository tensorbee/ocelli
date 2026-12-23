# Current sprint, S65

**Milestone**: M16, Prompted segmentation and standards-native annotations.
**Branch**: `sprint/s65`
**Opened**: 2026-12-23
**Goal**: Annotation provenance: tool, version, algorithm, operator.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-142 | E34.4 | Annotation provenance: tool, version, algorithm, operator | Rust | 5w | pending |

## What this sprint is

Record the tool, version, algorithm and operator associated with an
annotation. If the Folder viewer exposes provenance, show it with the
selected annotation's properties.

## What is carried in

S64 closed at tag `s64` with F-134 and F-141 complete.

## Dependency order

F-142 depends on F-094, which is complete.

## The defect class this sprint is exposed to

A valid annotation can retain its geometry and measurements while losing
its provenance or associating it with a different annotation during
editing or persistence.

## What done means

Verify that the provenance fields stay attached to the intended
annotation through the supported authoring and persistence paths.
Exercise existing annotations that lack provenance. Any viewer
integration needs acceptance through the selected annotation and an
accurate capability entry.
