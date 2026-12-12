# Current sprint, S52

**Milestone**: M22, first npm release, replacing cornerstone in the migration target.
**Branch**: `sprint/s52`
**Opened**: 2026-12-08
**Goal**: Build the public surface dicom-tools-demo needs to replace cornerstone-core 2.6.1 with Ocelli, and the npm-only release policy.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-298 | E19.16 | First release on npm only | Build | 1w | done |
| F-299 | E17.6 | Part 10 by URL | TS | 1w | done |
| F-300 | E17.7 | Shipped workers and image facts | All | 2w | done |
| F-301 | E17.8 | StackViewport drawing into the caller's element, and its React binding | All | 3w | done |
| F-302 | E17.9 | Single-frame eviction exported, and cache purge documented | TS | 1w | done |
| F-303 | E17.10 | PET percentile window computed in the worker | Rust | 1w | done |
| F-304 | E17.11 | Browser consumer proof outside the workspace | Build | 1w | done |
| F-305 | E17.12 | Overlay surface for apps, option A | All | 1w | done |
| F-306 | E17.13 | Migration guide from cornerstone-core 2.6.1 | TS | 1w | done |
| F-309 | E2.9 | Platform-aware corpus decode digests | Test | 1w | done |
| F-310 | E38.81 | Capability-based equipped verification | Build | 2w | done |
| F-313 | E38.82 | A slice changed during a segmentation edit repaints at the edit's revision | Build | 1w | done |
| F-314 | E17.15 | No Modality LUT Sequence for XA and XRF images | Rust | 1w | done |
| F-315 | E38.83 | Tier A rounds 8-bit unorm ties half up in every shader | Rust | 1w | done |
| F-316 | E38.84 | Ray brick slot count capped at the residency bound | Rust | 1w | done |
| F-317 | E38.85 | Histogram reply in flight on MPR entry is dropped | Build | 1w | done |
| F-318 | E38.86 | A header-refused request closes cleanly | Build | 1w | done |

`grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` counts the sprint stories.
`python3 scripts/sprint_workflow.py status` reports the current workflow state.
`BACKLOG.md` carries each story's full title.

## What this sprint is

The operator set the priority on 2026-12-02: a viewer that can replace
cornerstone in a real project first, then an npm release, then Phase 1.5.
S50 and S51 did not carry it out, and the S51 close replanned S52 and S53
around it on 2026-12-08. Every Phase 1.5 sprint from S52 moved two sprints
later, so F-121 and F-122 are now S54.

S52 builds what dicom-tools-demo's frontend needs from `@ocelli/core`. That
app uses cornerstone-core 2.6.1 with cornerstone-wado-image-loader 4.1.5 as a
2D stack viewer at six viewer sites on four screens, with its own React tools
and SVG overlays. Ocelli draws into the caller's element as cornerstone does,
the operator's Option A, and pixels stay in the worker (D3). S53 trial-ports
the app onto Ocelli and publishes `@ocelli/wasm`, `@ocelli/core` and
`@ocelli/react` 0.1 to npm through `/release`.

The usage inventory and the mapping to `@ocelli/core` are in
`.claude/scratch/migration-target-inventory.md` and
`migration-target-mapping.md`. The target repository is read and never
edited in S52.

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

## Open rows owned by the operator

- **F-310's Mac rows are open, owned by the operator.** S52 closes on Linux
  under the operator's answer 2 of 2026-12-09, option (a). Three acceptance
  rows need the equipped Mac and were not observed. AC2 is the release
  viewer's `--native-video-capability` printing `videotoolbox`, `true` and
  `true` there. AC5's probe needs the real darwin platform mapping on a Mac.
  AC10 is the Mac's `gate viewer-browser` registering 60 commands with the
  native Scrubber's four `scrubber-painted` rows, printing no `UNAVAILABLE`
  line, and writing no `unavailable=` trailer field. The Linux equipped run,
  AC9, is evidence for the `equipped` profile on Linux only and says nothing
  about the Mac. The operator's next equipped Mac run closes all three.
- **F-299 AC16**, the migration target's routes served as Part 10 without
  Float or Double Float Pixel Data. Observed only by the operator running
  `scripts/target_part10_check.py` against the target on their own data.
- **F-301 AC24 and AC25**, the cine rate and the cache bound with worker
  memory, from the equipped Mac batch. AC24's figure also fills a placeholder
  in F-306's migration guide.
- **F-304 AC16**, the equipped Mac verification run, whose note fills the
  guide's second placeholder. Until both placeholders are filled `/release`
  refuses. **F-304 AC17** stays open until a licensed real RGB row joins the
  corpus, because the frame used is the synthetic `sc_rgb_interleaved.dcm`.
- **F-305 AC6**, the overlay's drag offset at ratio 2, from the equipped Mac
  batch through `stack.mjs --overlay-skew`.
- **F-314 AC12**, an oracle comparison on an XA row, unavailable until the
  corpus holds an XA or RF row.

## Dependency order

F-309 comes first of all. The operator moved it from S53 on 2026-12-08, because development verification runs on Linux and no story can complete there until the lossy decode digests are platform-aware. F-300 comes first among the viewer stories, because F-301 and F-303 depend on
its shipped workers and facts record. F-301 then unblocks F-304, F-305 and
F-306. F-298, F-299 and F-302 depend on nothing in the sprint and can run
beside F-300. F-301 and F-305 share the viewport's element and pointer
handling, so they run serially. Every design measures what `@ocelli/core`
already exposes before sizing, because the estimates come from the
2026-12-02 draft and the library has changed since.

## The defect class this sprint is exposed to

A public API that passes its own tests and fails the app that calls it. The
risk is a call shaped from Ocelli's internals rather than from the target's
actual usage, which the trial port in S53 then cannot use. Each API story
derives its acceptance from the inventory's recorded call sites. F-301 is
also exposed to an image to canvas transform that is right at one device
pixel ratio and wrong at another, and to a display state shared by two
viewports that one of them silently overrides. F-303 is pixel arithmetic and
needs a hand-computed fixture.

## What "done" means

Each API story is proven through the built package from outside the
workspace, not only through workspace tests. F-304 is the proof that an
installed tarball draws a real CT and a real RGB frame under a same-origin
Content Security Policy. Nothing is published in S52. Publication is F-308
in S53, behind the operator's separate go.
