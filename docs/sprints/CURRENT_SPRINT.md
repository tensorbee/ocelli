# Current sprint, S81

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s81`
**Opened**: 2026-12-26
**Goal**: Cross-modality annotation correlation.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-148 | E35.6 | Cross-modality annotation correlation | Rust | 12w | pending |

## What this sprint is

Correlate annotations across whole-slide and volume viewports. Keep
correlation controls with the selected annotation in Annotations and use
Compare for linked viewports.

## What is carried in

S80 closed at tag `s80` with F-147 complete. Compare can place a whole
slide and a local volume in the same grid with independent navigation.
F-152 and F-153 remain deferred.

## Dependency order

F-148 depends on the unified viewport model delivered by F-147 in S80.

## The defect class this sprint is exposed to

A point in slide coordinates can look plausible after being projected
into the wrong patient frame, especially when axes, units or registration
direction are confused. A delayed result can also outlive its source
or the selected annotation.

## What done means

Exercise correlation from the selected annotation in the Folder viewer
with synthetic sources and known spatial coordinates. Verify the expected
position in the linked viewport and show what happens when the required
correlation is unavailable or the source changes.
