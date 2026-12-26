# Current sprint, S76

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s76`
**Opened**: 2026-12-26
**Goal**: Runtime pyramid discovery from VL Whole Slide Microscopy metadata.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-143 | E35.1 | Runtime pyramid discovery from VL Whole Slide Microscopy metadata | Rust | 10w | pending |

## What this sprint is

Discover a whole-slide pyramid at runtime from local DICOM VL Whole Slide
Microscopy instance metadata. The pyramid describes which resolutions
and tiles are present so later work can retrieve them by frame. If slide
levels are surfaced in the viewer, their navigation belongs in Navigate.

## What is carried in

S75 closed at tag `s75` with F-157 complete. F-152 and F-153 remain
deferred pending production render targets and the cross-target harness.

## Dependency order

F-143 depends on F-119, the multiscale pyramid groundwork, which is done.
F-144 uses the discovery output in S77 for tile retrieval and caching.

## The defect class this sprint is exposed to

An assumed fixed scale factor or regular tile grid can put a tile at
the wrong slide position or treat a gap as a valid frame. Distinguish
level identity, tile positions and missing coverage using the supplied
metadata. Mixed encodings describe how frames are stored and do not
determine their positions.

## What done means

Discover levels and frame locations from identified synthetic metadata
with irregular downsampling and tile sizes, missing frames, and mixed
compression. Exercise malformed or conflicting metadata and verify that
it cannot produce an incorrect frame lookup. Keep discovery separate
from S77's tile retrieval and cache.
