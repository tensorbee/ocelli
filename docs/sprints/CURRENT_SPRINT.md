# Current sprint, S57

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s57`
**Opened**: 2026-12-20
**Goal**: Deliver region growing and interactive segmentation kernels.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-126 | E31.2 | Region growing and interactive segmentation kernels | Rust | 12w | pending |

## What this sprint is

F-126 builds region growing and interactive segmentation kernels on the
compute dispatch and scratch pool delivered in S56. Place any interactive
region-growing controls in the folder viewer's Segmentation tab.

## What is carried in

S56 closed at tag `s56` with F-125 complete.

## Dependency order

F-126 depends on F-125, which is complete.

## The defect class this sprint is exposed to

A region can leak through a threshold or connect voxels across the wrong
neighbors. A late kernel result can also overwrite a newer segmentation
edit. Exercise independent masks with deliberate threshold boundaries,
isolated regions and edits made while an older request is pending.

## What done means

Verify the grown label mask from a known seed against independently
expected output. Exercise any interactive controls through Segmentation,
including edit ordering and the declared behavior on each rendering tier.
