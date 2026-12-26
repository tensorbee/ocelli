# Current sprint, S78

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s78`
**Opened**: 2026-12-26
**Goal**: ICC colour management pipeline.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-145 | E35.3 | ICC colour management pipeline | Rust | 10w | pending |

## What this sprint is

Apply embedded ICC profiles to the whole-slide display path so scanner
RGB is converted through the profile connection space into sRGB.
Apply supported lookup profiles to the existing stack colour path too.
Place slide colour-management details in Inspect.

## What is carried in

S77 closed at tag `s77` with F-144 complete. The Folder viewer retrieves
visible DICOMweb slide tiles, caches validated frames, and presents
compatible 8-bit slides in the dedicated canvas. F-152 and F-153 remain
deferred.

## Dependency order

The operator approved completed F-240 and F-144 as the practical
prerequisites for F-145. The original E4.9 reference remains recorded
as an import defect. F-146 is scheduled after F-145.

## The defect class this sprint is exposed to

A profile can be selected for the wrong optical path or applied twice,
which changes the displayed colour while leaving the tile geometry
intact. A profile that the pipeline cannot interpret can also leave
the viewer reporting managed colour for device RGB values.

## What done means

Open a compatible whole slide in the Folder viewer and verify that
embedded profiles produce the expected displayed colour across visible
tiles. Exercise Pan and Zoom to check that cache reuse and level changes
preserve colour handling. Report profile refusals accurately and update
the viewer capability matrix and browser acceptance evidence.
