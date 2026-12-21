# Current sprint, S60

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s60`
**Opened**: 2026-12-21
**Goal**: Full-resolution MPR and oblique resampling on compute.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-129 | E31.5 | Full-resolution MPR and oblique resampling on compute | Rust | 10w | pending |

## What this sprint is

F-129 uses GPU compute to reconstruct full-resolution planes through a
volume, including oblique planes. Use Compare for MPR layout and
orientation entry points. Keep controls that act on one plane with its
viewport.

## What is carried in

S59 closed at tag `s59` with F-128 and F-131 complete. Nothing was carried
forward.

## Dependency order

F-129 depends on F-125, which is complete.

## The defect class this sprint is exposed to

A row and column spacing swap or a half-voxel offset can make a plane
look plausible while shifting the anatomy. An oblique plane can also
sample the wrong source slice at a volume edge or lose resolution by
using canvas dimensions as its source sampling grid. A late result from
a previous plane orientation can overwrite the current view.

## What done means

Verify full-resolution and oblique sampling against hand-calculated
voxels in anisotropic and non-square synthetic volumes. Include a
source larger than the destination, an oblique boundary, an orientation
change and a late result. Exercise layout and orientation through the
release viewer on the equipped Mac, check the declared behavior on
each tier, and update the capability matrix and browser workflow
coverage.
