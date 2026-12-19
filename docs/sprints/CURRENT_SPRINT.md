# Current sprint, S55

**Milestones**: M14, out-of-core volume streaming. M21, showcase usability.
**Branch**: `sprint/s55`
**Opened**: 2026-12-19
**Goal**: Expose chunk cost and a chunked time axis, organise cine timing in Playback, and evaluate separate 4D frame controls.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-123 | E30.5 | Chunk-cost indicator surface | Rust | 3w | pending |
| F-124 | E30.6 | 4D and time-series as a first-class chunked axis | Rust | 12w | pending |
| F-332 | E38.91 | Put File timing and Custom FPS in the folder viewer Playback ribbon | TS | 1w | pending |
| F-333 | E38.92 | Evaluate separate Slice and Time controls on the folder viewer frame rail for 4D studies | TS | 1w | pending |

## What this sprint is

F-123 exposes the chunk cost of a proposed resolution. F-124 adds time
as an axis of the chunked volume. F-332 puts file timing and custom speed
in the Playback ribbon. F-333 uses the 4D model to evaluate separate Slice
and Time controls below the image.

## What is carried in

S54.2 delivered the ribbon and the persistent frame rail. The Windows
native video sprint remains deferred. F-312 stays allocated to S54.1,
and the remaining F-311 Linux HEVC qualification stays outside S55.

## Dependency order

F-123 and F-124 depend on the completed F-122 residency work. F-332
depends on the completed F-331 ribbon and can proceed independently of
the volume stories. F-333 can be designed with F-124, then evaluated
against its working time axis.

## The defect class this sprint is exposed to

A chunk lookup or prefetch request can reuse the same spatial brick from
the wrong timepoint. Test distinguishable data at the same chunk coordinates
across timepoints, and verify that a slice change preserves the timepoint
and a time change preserves the slice. Changing the timing source or
switching ribbon tabs must preserve the current position.

## What done means

- F-123 shows the estimated chunk cost before the user commits to a resolution
  and exercises the actual folder viewer control.
- F-124 uses time in chunk identity, addressing and residency, with evidence
  that spatial coordinates at different timepoints remain distinct.
- F-332 places **File timing** and **Custom FPS** beside FPS and preserves
  the existing timing fallback. The scrubber and counter stay available
  below the image in Image and Compare.
- F-333 checks separate Slice and Time controls with a 4D study, including
  independent axis changes, readable counters, keyboard access and playback.
  Record the recommendation and confirm ordinary stacks have one scrubber.
