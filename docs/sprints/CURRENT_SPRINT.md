# Current sprint, S80

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s80`
**Opened**: 2026-12-26
**Goal**: Unified viewport model for whole slides and volumes in one scene graph.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-147 | E35.5 | Unified viewport model: WSI and volume in one scene graph | Rust | 14w | pending |

## What this sprint is

Put whole-slide and volume viewports in the same viewer scene. Use
Compare for mixed layouts and make Navigate reflect the controls of
the active viewport.

## What is carried in

S79 closed at tag `s79` with F-146 complete. The Folder viewer can
blend aligned fluorescence optical paths and apply supported archive
palettes with their ICC profiles. F-152 and F-153 remain deferred.

## Dependency order

F-147 depends on F-144, the completed frame-level DICOMweb tile
retrieval and caching story. F-148 follows in S81.

## The defect class this sprint is exposed to

A mixed layout can display the wrong camera, apply a Navigate command
to an inactive viewport, or let a late tile reply paint into a cell
that now holds a volume. The resulting image can look plausible even
when its source or coordinates are wrong.

## What done means

Exercise a mixed whole-slide and volume layout in Compare. Change the
active viewport and use its Navigate controls, checking that each
viewport keeps its own source, camera and displayed result. Verify
that late work from a replaced source cannot repaint the reused cell.
