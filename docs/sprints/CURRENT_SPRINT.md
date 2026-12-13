# Current sprint, S53

**Milestone**: M22, first npm release, replacing cornerstone in the migration target.
**Branch**: `sprint/s53`
**Opened**: 2026-12-13
**Goal**: Prove feature parity in the dicom-tools-demo trial port, then publish Ocelli 0.1.0 through the approved npm release workflow.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-307 | E17.14 | Trial port of dicom-tools-demo onto Ocelli | All | 4w | done |
| F-308 | E19.17 | Publish the first npm release | Build | 1w | done |
| F-319 | E38.87 | Run the decode-worker integration suite in the test gate | Build | 1w | done |
| F-320 | E38.88 | Share the registered video source option keys with loadVideo | TS | 1w | done |
| F-321 | E38.89 | Require native video evidence when a sprint changes native video code | Build | 1w | done |

`python3 scripts/sprint_workflow.py status` reports the current workflow state.
`BACKLOG.md` carries each story's full title.

## What this sprint is

S53 exercises the public API delivered in S52 at all active stack viewer
sites on `feature/operator-workspace`. This branch has nine render sites,
including release viewing and report bounds. F-307 branches from that ref.
Pushing or merging the target branch requires the operator's approval.
F-308 publishes the three npm packages after the trial passes and the
operator gives separate approval before the release workflow's first external action.

## What is carried in

- **F-241 AC11** remains open for browser-library HEVC Main 10 evidence, as
  carried from S50.
- **F-120's handoff to F-121.** The composite's opacity reference step must be
  pinned to level 0's minimum spacing before a coarser level is drawn. F-121
  is now in S54.
- **S51 review nitpicks, not filed as stories.** A ray rebind allocates its
  `VolumeBrick` list and slice flags in `stage_ready_bricks`. An appearance
  change refused with `ray-capacity` carries no level readout.
- **An intermittent S50 receipt failure.** The F-262 MPEG-2 Scrubber receipt
  can observe a `/preview` for frame 59 that reaches the server before the
  decoded frame is held. The server answers 409 `video-frame-required`, the
  page retries, and the receipt fails at
  `mpeg2-scrubber-case-receipts.mjs:259`. It failed the `viewer-browser`
  gate in two of four S51 sprint runs and passed on rerun of the same tree.
  It is not yet a story.
- **Tier B volume ray browser case.** `volume-ray.mjs` on tier B fails in
  `appearancePeerRollback`, as it did on the S51 base.

### Open S52 acceptance observations

- **F-299 AC16**, the migration target's routes served as Part 10 without
  Float or Double Float Pixel Data. Observed only by the operator running
  `scripts/target_part10_check.py` against the target on their own data.
- **F-301 AC24 and AC25**, the cine rate and the cache bound with worker
  memory, are assigned to F-322 in S53.1 for the equipped Mac batch.
- **F-304 AC17** stays open until a licensed real RGB row joins the
  corpus. The consumer uses the synthetic `sc_rgb_interleaved.dcm`.

- **F-305 AC6**, the overlay's drag offset at ratio 2, from the equipped Mac
  batch through `stack.mjs --overlay-skew`.
- **F-314 AC12**, an oracle comparison on an XA row, unavailable until the
  corpus holds an XA or RF row.

## Dependency order

Complete F-307 before F-308. F-319, F-320 and F-321 have completed
prerequisites from earlier sprints and can proceed alongside F-307.

## The defect class this sprint is exposed to

A trial port can draw the right frame while leaving the overlay bound to a
previous frame, the wrong viewport or the wrong CSS coordinates. Verify
overlay alignment and pointer hit-testing through navigation, pan and zoom.
Exercise rectangles, polygons, curve bands, mask extension and key-slice
interpolation through the target's mask editor.

## Trial status

The local target branch `trial/ocelli-s53` has the trial at `966ff9d8`.
The browser checks use approved synthetic inputs with both engines.
The packaged DPR 2 workload presented 15 fps per view on the Mac with
background activity. The operator accepted this as the S53 trial and 0.1.0
release limitation. S53.1 assigns F-322 the idle-host comparison of both
engines, cache and worker memory qualification, and performance repairs
to reach at least 29.5 fps and at most 33.4 ms p95 per Ocelli view.
F-308 published all three npm packages and verified the
[GitHub release](https://github.com/tensorbee/ocelli/releases/tag/v0.1.0)
at the reviewed commit `ae85c832`.

## What done means

F-307 demonstrates parity at all active target stack viewer sites. F-308 runs the
release preflight, including the migration guide census, and verifies
publication of `@ocelli/wasm`, `@ocelli/core` and `@ocelli/react` 0.1.0.
The release notes include oracle evidence and the cornerstone comparison.
The migration guide reports the observed cine limitation and its test conditions.
