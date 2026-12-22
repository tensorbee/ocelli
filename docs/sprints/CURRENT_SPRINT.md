# Current sprint, S61

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s61`
**Opened**: 2026-12-22
**Goal**: Registration refinement kernels.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-130 | E31.6 | Registration refinement kernels | Rust | 10w | pending |

## What this sprint is

F-130 adds compute kernels that refine an existing registration between
volumes. If refinement gains a viewer action, place it with the
registration comparison in Compare.

## What is carried in

S60 closed at tag `s60` with F-129 complete. Nothing was carried forward.

## Dependency order

F-130 depends on F-127, which is complete.

## The defect class this sprint is exposed to

Swapping the fixed and moving volumes can reverse the correction.
Mixing voxel indices with patient-space distances can shift the result
on anisotropic volumes even when a unit-spacing fixture looks correct.

## What done means

Verify refinement on synthetic inputs with a known nonzero displacement.
Use asymmetric geometry and anisotropic spacing to distinguish a
correct update from a reversed or mis-scaled update. Verify WebGPU
execution and the declared behavior on WebGL2 and CPU.
