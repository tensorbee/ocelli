# Current sprint, S51

**Milestone**: M14, out-of-core volume streaming.
**Branch**: `sprint/s51`
**Opened**: 2026-12-07
**Goal**: Select volume bricks from the view frustum and projected voxel size.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-120 | E30.2 | Frustum and LOD chunk selection | Rust | 8w | done |
| F-296 | E38.79 | Volume ray shading gradient across brick seams | All | 2w | pending |
| F-297 | E38.80 | Clip-face shading gradient parity with the reference | All | 2w | pending |

`grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` counts the sprint stories.
`python3 scripts/sprint_workflow.py status` reports the current workflow state.

## What this sprint is

S51 starts view-dependent selection for the multiscale volume pyramid. Use
the camera frustum to identify visible bricks and compare projected voxel
size with screen pixel size to choose a level of detail. S52 owns adaptive
sampling and opacity correction, and the residency budget, prefetch and
eviction policy.

## What is carried in

- **F-241 AC11** remains open for browser-library HEVC Main 10 evidence. Use
  the exact approved MP4 and MPEG transport-stream fixtures in the shipped
  library worker and witness readable 10-bit pixels for both. Firefox Developer
  Edition 162.0 refused both during S50. The macOS folder viewer playback and
  the other F-241 acceptance rows were completed in S49.

## S50 CI follow-up

The hosted CPU viewer job on S50 failed before browser capture. The
measurement-save receipt tests imported `@ocelli/core/dist/index.js` before a
fresh GitHub runner had built it. Reproduce from a fresh workspace, correct
the build order and confirm that the hosted CPU gate reaches and passes its
browser cases. The equipped Mac sprint gate passed on the S50 merge tree.

## Dependency order

F-120 follows F-119 (brick decomposition and multiscale pyramid generation)
and F-276 (pyramid means across differing rescales and padding). Both are done
in the backlog.

F-296 follows F-120. It changes which voxels a ray reads, and F-120's brick
region must widen by one cell in the same change. The operator added F-296
to S51 on 2026-12-07.

F-297 follows F-296, which owns the same shader function. The operator added
F-297 to S51 on 2026-12-08.

## The defect class this sprint is exposed to

A frustum test in the wrong coordinate system can discard visible bricks,
especially near a plane or for an oblique volume. Choosing a level from voxel
indices alone can also select the wrong resolution when voxel spacing or
screen scale changes. Verify the geometry and the level transition with
independently derived expected brick keys.

## What "done" means

The supported volume path selects the expected bricks for the current view
and changes its selection as the frustum or projected voxel size changes.
Verify visible boundary bricks, fully excluded bricks and level transitions
against the acceptance plan on the integrated tree.
