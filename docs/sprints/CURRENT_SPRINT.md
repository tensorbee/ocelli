# Current sprint, S59

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s59`
**Opened**: 2026-12-21
**Goal**: Compute per-frame histograms and region statistics on the GPU
and provide a Tier B fallback for every kernel.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-128 | E31.4 | Per-frame histogram and ROI statistics on GPU | Rust | 8w | pending |
| F-131 | E31.7 | Tier-B fallback path for every kernel | Rust | 8w | pending |

## What this sprint is

F-128 connects the GPU histogram to View and the statistics for a selected
region of interest to Annotations. F-131 gives each compute kernel a CPU or
worker path on Tier B, where WebGL2 lacks compute shaders. Keep the same
viewer controls across tiers.

## What is carried in

S58 closed at tag `s58` with F-127 complete. Nothing was carried forward.

## Dependency order

F-128 depends on F-125 and F-131 depends on F-126. Both prerequisites
are done. F-128 runs first so F-131 can exercise its kernels alongside the existing
filters and region growing. Run the two stories serially on the equipped Mac.

## The defect class this sprint is exposed to

A pixel on a bin or region boundary can be counted twice or omitted.
Reusing a histogram buffer without clearing it can add counts from the
previous frame. Changing the frame or selection during a GPU readback
can put old statistics beside a new image. A fallback that measures
filtered display pixels can silently disagree with the source values.

## What done means

Check bin counts and region statistics against hand-calculated examples
on the GPU and the fallback path. Cover boundary values, padding, empty
regions and repeated use of the same buffers. Exercise every kernel on
Tier B. Verify that a late result cannot overwrite a newer selection and
that changing a display filter leaves measurements unchanged. Check View
and Annotations through the release viewer, update the capability matrix
and record browser coverage for the supported paths.
