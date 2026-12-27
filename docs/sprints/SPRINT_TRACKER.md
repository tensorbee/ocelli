# Sprint Tracker

Velocity log. One row per completed F-ID, written by `/complete-feature`
step 3. `scripts/backlog_check.py` refuses a `done` backlog row with no row
here, because a story marked done with no completion record is a status and
not a delivery.

## What the estimate column means, and what it does not

The `Est` column is the spreadsheet's engineer-week figure, unmodified. It was
made for a team and it is what the HLD's 397 and 352 totals are built from, so
changing it would break the only cross-check the plan has.

`Days actual` is the real measurement and it is the one that should drive
re-planning. Record it honestly, including when it is much smaller than the
estimate. Under agent-assisted delivery the ratio is the interesting number and
a plausible-looking figure written to make a row tidy destroys it.

**Never write an estimated value into `Days actual`.** Where a duration was not
measured, write `not measured`. A plausible-looking `<1d` written to fill a
cell is invented evidence, and it is worse than a gap, because a gap is
visibly a gap and an invented figure is not.

## Capacity calibration, and why there is no port ratio yet

The plan recalculates after S03 and S06 from the `Days actual` column. Both
points are now recorded in `SPRINT_PLAN.md`. S03 produced no measurement, and
S06's only story is also `not measured` for the reason in its row. The three
measured rows are all foundations and oracle work from S01 and S02, so their
ratio is descriptive evidence and not a forecast for the M2 port. The table
below remains the authority, and this command prints the unmeasured set:

```bash
grep -E '^\| F-' docs/sprints/SPRINT_TRACKER.md | grep -c 'not measured'
```

The S06 close leaves the measurement rule unchanged. Run a port story alone
when its duration is wanted and attribute review and verification separately.
Otherwise record `not measured` rather than inventing a capacity input.

| F-ID | Title | Sprint | Est | Days actual | Completed |
|------|-------|--------|-----|-------------|-----------|
| F-001 | Cargo workspace, crate skeleton, lint/CI baseline | S01 | 2w | 0.37d measured, 2h58m wall clock from the design commit to the F-ID commit, across four review passes | 2026-09-04 |
| F-009 | Golden corpus ingest and de-identified fixture store | S01 | 3w | 0.76d measured, 6h03m wall clock from the design commit to the F-ID commit, across seven review passes | 2026-09-04 |
| F-002 | wasm-pack build pipeline with a hard size budget gate | S02 | 2w | not measured, wall clock from the S02 design commit to this F-ID commit spans concurrent work on F-010 and is not attributable to this story | 2026-09-04 |
| F-007 | Cross-target build proof: native desktop + server binary | S02 | 2w | not measured, same reason as F-002, this lane ran beside the F-010 worker | 2026-09-05 |
| F-008 | ocelli-compute crate skeleton and GPU device-sharing contract | S02 | 2w | not measured, three review passes, and it also corrected F-007's feature guard | 2026-09-05 |
| F-003 | TS package scaffold, bundling, npm publish pipeline | S02 | 2w | not measured, two review passes | 2026-09-05 |
| F-010 | Headless cornerstone3D reference renderer | S02 | 4w | 0.31d measured, 7h29m wall clock from the design commit to the worker commit, across thirteen review passes and a strategy change, then integrated and reviewed once more | 2026-09-05 |
| F-004 | Runtime capability detection and tiering | S03 | 2w | not measured, three of the sprint's stories ran concurrently in worker worktrees and their implementing agents terminated on a session rate limit, so wall clock covers an interruption and is not attributable | 2026-09-05 |
| F-005 | Error model, panic-to-JS mapping, structured logging | S03 | 2w | not measured, three of the sprint's stories ran concurrently in worker worktrees and their implementing agents terminated on a session rate limit, so wall clock covers an interruption and is not attributable | 2026-09-05 |
| F-X006 | Answer Appendix A gates A1 and A2 against our own decoders | S03 | 3w | not measured, three of the sprint's stories ran concurrently in worker worktrees and their implementing agents terminated on a session rate limit, so wall clock covers an interruption and is not attributable | 2026-09-05 |
| F-006 | Benchmark harness: decode, first frame, interaction latency | S03 | 2w | not measured, it ran concurrently with F-X007 in a worker worktree and the wall clock covers the other story's oracle runs | 2026-09-05 |
| F-X007 | Oracle volume and MPR reference renders | S03 | 3w | not measured, it ran concurrently with F-006 and its wall clock includes several full oracle runs plus one remediation round after the integrator's review | 2026-09-05 |
| F-011 | Pixel-diff comparator with per-modality tolerance policy | S03 | 3w | not measured, it ran serial in the canonical worktree and its wall clock includes several full oracle runs | 2026-09-05 |
| F-X009 | A standing test for every repository guard | S03 | 3w | not measured, it ran concurrently with the sprint review's remediation and its wall clock includes waiting on that | 2026-09-05 |
| F-X017 | Close the measured escapes from the wasm linear memory view ban | S04 | 2w | not measured, work overlapped F-013 verification and included repeated full floor runs | 2026-09-06 |
| F-X018 | Bind sprint review and verification evidence to the current tree | S04 | 1w | not measured, work ran serially during a whole-sprint execution with repeated floor probe and gate runs | 2026-09-06 |
| F-X019 | Require CI gates to run or make their step fail | S04 | 1w | not measured, work ran serially during a whole-sprint execution and included exhaustive bash cross-checks plus full floor runs | 2026-09-06 |
| F-013 | Metadata diff harness for LUT, geometry and spacing | S04 | 2w | not measured, worker implementation was replayed and followed by repeated oracle and full-gate runs | 2026-09-06 |
| F-015 | Stable render-hash emission from the comparator | S04 | 2w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X001 | Tier C and feature-availability contract | S04 | 4w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X008 | One parity target and published wasm licences | S04 | 1w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X010 | Structural CI floor equivalence | S04 | 2w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X012 | Measured SIGMOID reference divergence | S04 | 2w | not measured, worker ran concurrently and used the serial oracle resource | 2026-09-06 |
| F-X013 | Price the HTJ2K decoder route | S04 | 3w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X014 | Close declared guard holes | S04 | 2w | not measured, worker ran concurrently and included repeated mutation profiles | 2026-09-06 |
| F-X015 | Execute marked skill examples | S04 | 1w | not measured, worker ran concurrently and included repeated mutation profiles | 2026-09-06 |
| F-X016 | Adapter fallback after device-open failure | S04 | 1w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-X020 | Protect the hand-curated sprint plan | S04 | 1w | not measured, worker ran concurrently with other S04 stories | 2026-09-06 |
| F-012 | Candidate comparison gate contract and verification plumbing | S05 | 3w | not measured, the wall clock includes sprint replanning, controlled corpus-scale comparisons and repeated full floor runs | 2026-09-06 |
| F-014 | Quirk-capture workflow: every field bug becomes a fixture | S05 | 3w | not measured, the wall clock includes three review passes, repeated full floor and oracle runs, and a verification-discovered oracle repair | 2026-09-06 |
| F-016 | ocelli-dicom: parse and transfer-syntax dispatch over dicom-rs | S06 | 3w | not measured, the wall clock includes a design decision, five implementation review passes and repeated full feature verification runs | 2026-09-07 |
| F-021 | DICOMweb client: WADO-RS, WADO-URI, QIDO-RS | S07 | 3w | not measured, serial implementation followed earlier concurrent sprint work and included three F-021 review passes, an additional F-017 seam review and repeated verification, so no isolated duration was captured | 2026-09-09 |
| F-022 | NIfTI volume ingest | S07 | 2w | not measured, serial implementation included source preflight, two review passes, controlled mutations and repeated staged verification, so no isolated duration was captured | 2026-09-09 |
| F-017 | Metadata model and provider registry | S07 | 4w | not measured, parallel implementation was followed by two initial review passes, integration, a later F-017 sequence seam required by F-021 and two dedicated seam review passes, so no isolated duration was captured | 2026-09-09 |
| F-023 | Codec dispatch layer and capability registry | S07 | 2w | not measured, parallel implementation and three review passes overlapped the first S07 wave and integration verification, so no isolated duration was captured | 2026-09-09 |
| F-025 | RLE, deflate, raw little- and big-endian | S08 | 2w | not measured, serial implementation included specification preflight, six review passes, controlled mutations and repeated staged verification, so no isolated duration was captured | 2026-09-10 |
| F-026 | JPEG 2000 via ritk-codecs, validated against the corpus | S08 | 4w | not measured, serial implementation included dependency source preflight, six review passes, controlled benchmark calibration and repeated full verification, so no isolated duration was captured | 2026-09-10 |
| F-018 | Image plane, pixel, modality-LUT and VOI-LUT modules | S08 | 3w | not measured, parallel implementation included four review passes, controlled arithmetic mutations and repeated staged verification, so no isolated duration was captured | 2026-09-10 |
| F-019 | Multiframe and enhanced SOP class handling | S08 | 4w | not measured, parallel implementation included two review passes, controlled frame-index mutations and integration verification, so no isolated duration was captured | 2026-09-10 |
| F-024 | JPEG baseline / extended / lossless via jpeg-decoder | S08 | 3w | not measured, parallel implementation included six review passes, dependency adaptation, controlled codec mutations and repeated benchmark and staged verification, so no isolated duration was captured | 2026-09-10 |
| F-029 | LUT chain: modality, VOI (linear / exact / sigmoid), presentation, invert | S09 | 3w | not measured, serial implementation included specification preflight, two review passes, five controlled mutations and staged feature verification, so no isolated duration was captured | 2026-09-13 |
| F-020 | Per-frame functional groups, gantry tilt, spacing calibration | S09 | 3w | not measured, serial implementation included specification preflight, two review passes, eight controlled mutations and staged feature verification, so no isolated duration was captured | 2026-09-13 |
| F-028 | JPEG-LS: decide CharLS bridge vs pure Rust, then integrate | S09 | 5w | not measured, serial implementation included dependency source preflight, fixture generation, two review passes, eleven controlled mutations and staged feature verification, so no isolated duration was captured | 2026-09-13 |
| F-027 | HTJ2K: spike, then integrate or bridge to openjph wasm | S09 | 5w | not measured, serial implementation included independent provenance re-verification, vendoring, an unsafe audit, two review passes, nine controlled mutations, four new guard probes and staged feature verification, so no isolated duration was captured | 2026-09-13 |
| F-030 | Palette colour, planar configuration, photometric interpretation, YBR | S10 | 2w | not measured, serial implementation included specification preflight from PS3.3 rather than the HLD, three review passes, eleven controlled mutations, three new corpus rows through a new single-case generator path and staged feature verification, so no isolated duration was captured | 2026-09-14 |
| F-037 | ocelli-render: device init, capability tiering, device-lost recovery | S11 | 4w | not measured, serial implementation in the canonical worktree included transcribing the pinned wgpu 30.0.1 device-lost API from the vendored crate rather than from memory, six independent review passes converging 10/3, 4/1, 2/1, 1/0, 1/0, 0/0, nine controlled mutations of which one is a compile error and two are declared residues that stay green, a new GPU gate committed separately as a workflow change, and staged feature verification, so no isolated duration was captured | 2026-09-14 |
| F-041 | WGSL LUT-chain shader | S11 | 4w | not measured, serial implementation in the canonical worktree included computing every fixture value in exact rational arithmetic before writing the shader, eight independent review passes converging 5/4, 3/2, 1/1, 1/0, 1/0, 0/2, 1/0, 0/0, nineteen controlled mutations, and staged feature verification, so no isolated duration was captured. The four arithmetic and coverage findings all arrived in the first four passes and the last four turned up none | 2026-09-15 |
| F-031 | ocelli-cache: budgeted LRU across encoded, decoded and GPU tiers | S11 | 4w | not measured, implemented in a parallel worker worktree with ten independent review passes converging 2/3, 4/1, 1/1, 3/1, 2/1, 5/2, 1/0, 0/1, 1/0, 0/0, the six mandated mutations plus roughly 140 more, and the findings that left the suite green are listed in the F-031 close, and staged feature verification, so no isolated duration was captured | 2026-09-15 |
| F-032 | Image cache with eviction events surfaced to JS | S12 | 2w | not measured, serial implementation in the canonical worktree included three independent review passes converging 3/1, 0/1, 0/0, controlled mutations for kind numbers, payload order and bytes, and staged feature verification, so no isolated duration was captured | 2026-10-17 |
| F-038 | Render graph and frame scheduler with dirty tracking | S12 | 4w | not measured, serial implementation in the canonical worktree included four independent review passes converging 4/6, 1/2, 0/1, 0/0, GPU gate runs on a real adapter throughout, and staged feature verification, so no isolated duration was captured | 2026-10-17 |
| F-033 | Volume cache and progressive volume assembly | S12 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes converging 4/6, 0/1, 0/0, an oblique projected-spacing fixture, and staged feature verification, so no isolated duration was captured | 2026-10-17 |
| F-034 | Memory-pressure telemetry and JS-visible budget controls | S12 | 2w | not measured, serial implementation in the canonical worktree included four independent review passes converging 1/0, 1/0, 1/0, 0/0, controlled mutations of the zero-budget drain, the band fractions and the counters, and staged feature verification, so no isolated duration was captured | 2026-10-17 |
| F-036 | Chunked residency model and brick addressing in the cache | S12 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes converging 2/1, 0/1, 0/0, controlled mutations of the address products, the residency walk and the empty-grid check, and staged feature verification, so no isolated duration was captured | 2026-10-17 |
| F-039 | OffscreenCanvas in a render worker, resize and DPR handling | S13 | 3w | not measured, serial implementation in the canonical worktree included four independent review passes converging 2/1, 7/0, 2/0, 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-042 | WebGL2 fallback and tier-B shader variants | S13 | 5w | not measured, serial implementation in the canonical worktree included three independent review passes converging 4/0, 1/0, 0/0, a WebGL2 draw on Chromium, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-044 | Colour LUT / transfer function upload and preset library | S13 | 2w | not measured, serial implementation in the canonical worktree included two independent review passes converging 3/0, 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-035 | Zero-copy handoff strategy from decode worker to renderer | S13 | 2w | not measured, parallel worker implementation included one independent review pass at 0 defects and 0 smells with one nitpick, and feature verification on the worker tree with corpus absent, so no isolated duration was captured | 2026-10-18 |
| F-040 | Texture upload path, decode straight to write_texture | S13 | 4w | not measured, parallel worker implementation included one independent review pass at 0 defects and 0 smells, and feature verification on the worker tree with corpus absent, so no isolated duration was captured | 2026-10-18 |
| F-043 | Chunked brick residency as the default upload path | S14 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes converging 4/0, 1/0, 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-X002 | Three-layer GPU-less render testing: lavapipe in CI and Chrome with SwiftShader nightly | S14 | 3w | not measured, serial implementation in the canonical worktree included three independent review passes converging 1/0, 0/0, 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-100 | API design: viewport, scene and tool surface, documented | S15 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes converging 2/3, 0/0, 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-045 | Stack viewport: display, fit, pan, zoom, rotate, flip | S15 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects, 0 smells and 1 nitpick, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-046 | Window/level, VOI presets, invert, colormap | S15 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0, 0/0, one nitpick on each pass, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-047 | Stack scroll, prefetch strategy, image sequencing | S15 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects, 0 smells and 0 nitpicks, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-049 | Calibration, spacing and gantry-tilt correction | S15 | 2w | not measured, serial implementation in the canonical worktree included two independent review passes converging 0/0, 0/0, one nitpick on the first pass, and staged feature verification, so no isolated duration was captured | 2026-10-18 |
| F-048 | Coordinate transforms: canvas / world and index | S16 | 3w | not measured, serial implementation in the canonical worktree included seven independent review passes converging 1/0, 1/0, 0/0, 4/3, 2/1, 1/0, 0/0, a real-adapter DPR observation through the gpu gate and staged feature verification, so no isolated duration was captured | 2026-10-26 |
| F-X022 | Preserve selected VOI sequences across manual window changes | S16 | 1w | not measured, the repair was reviewed in one independent pass at 0 defects and 0 smells with isolated mutation evidence, and the sprint profile ran on the final staged union, so no isolated duration was captured | 2026-10-26 |
| F-X023 | Reconcile closure inventory and harden shared sprint preparation | S16 | 2w | not measured, serial implementation in the canonical worktree included four independent review passes converging 0/0, 1/1, 2/1, 0/0, with the remediation re-gated on the final staged union, so no isolated duration was captured | 2026-10-26 |
| F-101 | wasm boundary: command channel, event ring buffer, state readback | S16 | 5w | not measured, serial implementation in the canonical worktree included seven independent review passes converging 3/0, 4/0, 0/0, 1/2, 1/0, 1/0, 0/0, the explicit dev wasm boundary suite and the release browser worker instrument suite on the final staged union, so no isolated duration was captured | 2026-10-26 |
| F-104 | TypeScript type generation from Rust definitions | S17 | 4w | not measured, serial implementation in the canonical worktree included five review passes converging 2/1, 1/1, 0/0, 0/3, 0/0, a controlled stride mutation of the wasm drain wrapper, a swapped presented-extent expectation, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-050 | Camera, display-area and presentation-state serialisation | S17 | 3w | not measured, serial implementation in the canonical worktree included one review pass at 0 defects and 0 smells in the session the operator directed to review, a controlled mutation of the unfitted fit scale, the release measurement of 2,151,196 bytes, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-103 | Event model, the cornerstone events re-shaped and documented | S17 | 4w | not measured, serial implementation in the canonical worktree included two review passes in the session the operator directed to review, a controlled shift of the cache-key series offset, a floor probe that drops one catalogue row, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-102 | Framework bindings (React first) | S17 | 3w | not measured, serial implementation in the canonical worktree included one review pass in the session the operator directed to review, a controlled change of the batch threshold, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-051 | Volume construction from a stack: geometry, orientation, spacing | S18 | 4w | not measured, serial implementation in the canonical worktree included two review passes converging 1/0 and 0/0 and the sprint profile on the final staged union, so no isolated duration was captured | 2026-10-27 |
| F-058 | Multiscale pyramid hooks in the volume model | S19 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-057 | Progressive volume rendering while the series still loads | S19 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 3/0 and 0/0, one nitpick on each pass, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-052 | Orthographic viewport: axial, sagittal, coronal | S19 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects, 0 smells and 1 nitpick, and staged feature verification, so no isolated duration was captured | 2026-10-27 |
| F-059 | VOLUME_3D viewport with ray-cast direct volume rendering | S19 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes converging 1/0, 1/0 and 0/0, and staged feature verification, so no isolated duration was captured | 2026-10-30 |
| F-053 | Oblique / arbitrary-plane reslicing | S20 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes at 0 defects and 0 smells, a forced row index of 0, and a per-axis spacing-divisor mutation, so no isolated duration was captured | 2026-10-31 |
| F-054 | Thick slab with composite, MIP, MinIP and average blend modes | S20 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/1 and 0/0, a diagonal-of-spacing mutation, and a per-sample window of the average arm, so no isolated duration was captured | 2026-10-31 |
| F-055 | Slice-position sync and frame-of-reference handling | S20 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an offset-sign mutation, and a slice-normal mutation, so no isolated duration was captured | 2026-10-31 |
| F-056 | Multi-volume fusion with per-volume opacity and colormap (PET-CT) | S20 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes converging 3/1 and 0/0, a 45-degree orientation mutation, a skipped CT pack, a display-over-255 grey path, and a forced R32Float format, so no isolated duration was captured | 2026-10-31 |
| F-X021 | Activate the full-corpus candidate-render gate against Ocelli output | S20 | 3w | not measured, serial implementation in the canonical worktree included six independent produce review passes converging 2/0, 1/0, 0/0, 0/0, 5/0 and 0/0, with pass 4 covering an older tree and pass 6 covering the remediated tree, so no isolated duration was captured | 2026-11-01 |
| F-060 | Transfer-function editing surface and preset library | S21 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a flat-constant mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-061 | Lighting, shading and gradient opacity | S21 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a light-sign mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-062 | Cropping planes and volume clipping | S21 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a half-space comparison mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-X005 | The CPU volume-rendering decision, and honest unavailability | S21 | 2w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an admission-tier mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-X004 | CPU MPR and oblique reslicing, with SIMD inner loops | S21 | 5w | not measured, serial implementation in the canonical worktree included two independent review passes, a copy-value mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-063 | Labelmap representation: colour LUT, fill and outline rendering | S22 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes at 0 defects and 0 smells, an outline-alpha mutation, an eight-neighbour mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-064 | Contour representation | S23 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a full-half rounding mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-065 | Surface representation | S23 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 2/0 and 0/0, an edge-exclusion mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-066 | Segmentation state model and per-viewport representation registry | S23 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 0/1 and 0/0, a contour-check mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-067 | Segmentation intersection and labelmap edge-projection blend | S24 | 2w | not measured, serial implementation in the canonical worktree included two independent review passes converging 2/0 and 0/0, a constant-midpoint mutation, a caller-fill mutation, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-068 | Tool lifecycle, tool groups, bindings and modes | S25 | 3w | not measured, serial implementation in the canonical worktree included five independent review passes converging 0/3, 0/3, 0/1, 0/1 and 0/0, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-070 | ocelli-geom: hit-testing, projection and measurement mathematics | S25 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a dropped plane division, an epsilon segment test, a swapped angle, and staged feature verification, so no isolated duration was captured | 2026-11-01 |
| F-069 | Pointer, touch and wheel event normalisation and dispatch | S26 | 3w | not measured, serial implementation in the canonical worktree included three independent review passes converging 5/1, 2/0 and 0/0, a segment-delta mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-072 | Cursor management and tool state machine | S26 | 3w | not measured, serial implementation in the canonical worktree included eight independent review passes converging 0/10, 0/2, 0/4, 0/2, 0/2, 0/2, 0/2 and 0/0, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-071 | SVG annotation drawing layer | S27 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a number-pair mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-073 | Length, Height, Angle, CobbAngle, Bidirectional | S28 | 5w | not measured, serial implementation in the canonical worktree included three independent review passes converging 1/0, 1/0 and 0/0, a dropped height absolute value, a dropped Cobb absolute dot, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-074 | Probe, DragProbe, RectangleROI, EllipticalROI, CircleROI | S28 | 5w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a signed rectangle width, a signed ellipse product, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-076 | PlanarFreehandROI, SplineROI and spline mathematics | S28 | 5w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a dropped area half, a dropped spline half, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-075 | ROI statistics engine: mean, SD, min, max, area, SUV, histogram | S29 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an SUV scale mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-077 | LivewireContour and LivewireContourSegmentation | S29 | 5w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an equal-cost parent mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-078 | ArrowAnnotate, Label, KeyImage, ETDRSGrid | S29 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes at 0 defects and 0 smells, an arrow-head fraction mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-079 | UltrasoundDirectional, VideoRedaction | S29 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes, the first with 0 defects, 0 smells and 1 nitpick, the second with 0 defects and 0 smells, a dropped z length, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-080 | Brush with sphere and circle brush geometry | S30 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes at 0 defects and 0 smells, a radius-boundary mutation, a negative-zero mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-084 | SegmentSelect, SegmentLabel, SegmentBidirectional | S30 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes at 0 defects and 0 smells, a tie-direction mutation, a background-refusal mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-081 | Rectangle, Circle and Sphere scissors | S31 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a radius-boundary mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-082 | PaintFill and flood fill | S31 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a right-step mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-083 | RectangleROI and CircleROI start-end threshold tools | S31 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a dropped low-bound equality, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-085 | LabelmapEditWithContour | S31 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an even-fill mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-086 | Between-slice labelmap interpolation | S32 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a halfway low-side mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-087 | Pan, Zoom, WindowLevel, WindowLevelRegion, StackScroll | S33 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a width-sign mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-088 | Crosshairs, WorldCrosshair, ReferenceLines, ReferenceCursors | S33 | 5w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a horizontal-end mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-090 | TrackballRotate, VolumeRotate, PlanarRotate, OrientationController | S33 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a drag-sign mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-091 | Magnify, AdvancedMagnify, ScaleOverlay, OrientationMarker | S33 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a quadrant-step mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-089 | SliceIntersection, SegmentationIntersection, OverlayGrid | S34 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an unclipped-end mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-092 | VolumeCropping and VolumeCroppingControl | S34 | 3w | not measured, serial implementation in the canonical worktree included three independent review passes, the last at 0 defects and 0 smells, a flipped-sign mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-093 | Sculptor, AnnotationEraser, MIPJumpToClick | S34 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a later-maximum mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-094 | DICOM SR as the native in-memory annotation model | S35 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes, the last at 0 defects and 0 smells, a point-width mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-095 | Annotation state manager, frame-of-reference indexing, undo/redo | S35 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a blank-id mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-098 | DICOM SEG round-trip | S35 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an integer-limit mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-099 | RTSTRUCT import to contour representation | S35 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a half-spacing mutation, and staged feature verification, so no isolated duration was captured | 2026-11-02 |
| F-096 | Measurement persistence and serialisation format | S36 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes converging 1/0 and 0/0, a bulk-limit mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-097 | DICOM SR TID 1500 round-trip | S36 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a unit-code mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-105 | Integration seam: DOM-element contract identical to cornerstone | S37 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a bubbles mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-108 | Migration guide and codemods for the existing product | S37 | 4w | not measured, serial implementation in the canonical worktree included three independent review passes, the last at 0 defects and 0 smells, a listener-scan mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-106 | Side-by-side runtime: both libraries alive in one application | S38 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a release mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-107 | Per-viewport strangler migration behind feature flags | S39 | 4w | not measured, serial implementation in the canonical worktree included two independent review passes, the last at 0 defects and 0 smells, a mount-rollback mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-109 | Shadow mode: render both in production, alert on divergence | S39 | 5w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a limit-comparison mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-110 | Binary size budget: Naga trimming, wasm-opt, split builds | S40 | 4w | not measured, serial implementation in the canonical worktree included independent review passes, decode-worker and oracle-backend mutations, and the decode-graph catalogue entry, so no isolated duration was captured | 2026-11-03 |
| F-112 | Worker pool tuning and the threading escalation decision | S40 | 4w | not measured, serial implementation in the canonical worktree included a count-bound mutation, so no isolated duration was captured | 2026-11-03 |
| F-113 | Memory profiling under 4D and large-volume load | S40 | 3w | not measured, serial implementation in the canonical worktree included an admission-boundary mutation, so no isolated duration was captured | 2026-11-03 |
| F-114 | Browser matrix validation and WebGL2 tier certification | S40 | 4w | not measured, serial implementation in the canonical worktree, no isolated duration was captured | 2026-11-03 |
| F-111 | Cold-start and first-frame optimisation | S41 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a render-path mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-115 | Accessibility and keyboard interaction parity | S41 | 3w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an arrow-name mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-116 | Documentation, examples and the migration playbook | S41 | 4w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, an order mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-117 | Release engineering: semver, changelog, deprecation policy | S41 | 2w | not measured, serial implementation in the canonical worktree included one independent review pass at 0 defects and 0 smells, a minor-window mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-118 | Provenance recording for agent-generated code | S41 | 3w | not measured, serial implementation in the canonical worktree included two independent review passes, the last at 0 defects and 0 smells, a predecessor mutation, and staged feature verification, so no isolated duration was captured | 2026-11-03 |
| F-191 | Frame open from a Part 10 object | S42 | 5w | not measured, serial implementation in the canonical worktree included four review passes, the last at 0 defects and 0 smells, inversion and range mutations, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-192 | Series assembly and cine timing | S42 | 5w | not measured, serial implementation in the canonical worktree included four review passes, the last at 0 defects and 0 smells, projection and spacing mutations, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-193 | Overlay planes and display shutters | S42 | 3w | not measured, serial implementation in the canonical worktree included three review passes, the last at 0 defects and 0 smells, OW endian, folded-edge, polygon orientation and frame-stride mutations, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-194 | Stack display interpolation | S42 | 3w | not measured, serial implementation in the canonical worktree included five review passes, the last at 0 defects and 0 smells, a weight swap, a nearest index mutation, an in-draw allocation, a negative-zero fraction check and a wasm colour-reserve count, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-195 | Calibration provenance and body-size SUV | S43 | 4w | not measured, serial implementation in the canonical worktree included three review passes, the last at 0 defects and 0 smells, an ERMF multiply, a BSA scale change and a ratio absolute-value mutation, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-196 | Key Object Selection and Secondary Capture | S43 | 4w | not measured, serial implementation in the canonical worktree included two review passes, the last at 0 defects and 0 smells, a template rewrite, a 65536 column count, a disabled pad strip and a non-zero pad, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-197 | Volume from a gantry-tilted stack | S43 | 3w | not measured, serial implementation in the canonical worktree included two review passes, the last at 0 defects and 0 smells, a lateral bound, a spacing factor and a duplicate bound, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-198 | Example viewer through the wasm core | S43 | 4w | not measured, serial implementation in the canonical worktree included review passes, the last at 0 defects and 0 smells, a cfg narrowing so decode-worker host tests do not compile tier_label, a flag, a truncated post, a frame commit, an accept check, an adapter branch and a reused canvas, and staged feature verification, so no isolated duration was captured | 2026-11-04 |
| F-199 | Example layout grid and stack drag | S44 | 4w | not measured, serial implementation in the canonical worktree included review passes, a constant grid count, a no-op full screen handler, and a fullscreen test that no longer assigns this, so no isolated duration was captured | 2026-11-04 |
| F-200 | Example presets and window drag | S44 | 4w | not measured, serial implementation in the canonical worktree included a vertical flip flag mutation, so no isolated duration was captured | 2026-11-04 |
| F-201 | Example measurement document and shortcut | S44 | 4w | not measured, serial implementation in the canonical worktree included a shortcut key that was ignored and a TID line copied from the loaded document, both restored after the tests went red, so no isolated duration was captured | 2026-11-04 |
| F-206 | Folder viewer synthetic study, spacing, edge letters and preset window | S45 | 5w | not measured, serial implementation in the canonical worktree included three review passes, the last at 0 defects and 0 smells, an intercept mutation, and staged feature verification, so no isolated duration was captured | 2026-11-05 |
| F-207 | Folder viewer layout, gestures, marks and image controls | S45 | 8w | not measured, serial implementation in the canonical worktree included three review passes, the last at 0 defects and 0 smells, and staged feature verification, so no isolated duration was captured | 2026-11-05 |
| F-119 | Brick decomposition and multiscale pyramid generation | S46 | 10w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with five review passes and three verification runs, so no isolated duration was captured | 2026-11-05 |
| F-217 | Licence hygiene | S46 | 2w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with five review passes, so no isolated duration was captured | 2026-11-05 |
| F-219 | Sprint plan checker refusals that no guard probe triggers | S46 | 1w | not measured, implemented by an external coding agent in a parallel worktree, with one review pass, so no isolated duration was captured | 2026-11-05 |
| F-222 | Pyramid means skip non-finite F32 samples | S46 | 1w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with two review passes, so no isolated duration was captured | 2026-11-05 |
| F-218 | Dependency advisories in shipped packages | S46 | 1w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with five review passes, so no isolated duration was captured | 2026-11-05 |
| F-221 | Published package contents | S46 | 1w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with three review passes, so no isolated duration was captured | 2026-11-05 |
| F-230 | Public options refuse unknown keys, one coded shell error, and loadCore keeps its cause | S46 | 2w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with seven review passes, so no isolated duration was captured | 2026-11-05 |
| F-220 | Shipped binary notices | S46 | 2w | not measured, implemented by an external coding agent in a parallel worktree beside other stories, with nine review passes, so no isolated duration was captured | 2026-11-05 |
| F-216 | Folder viewer performance | S46 | 4w | not measured, implemented by an external coding agent and then Claude implementer agents in a parallel worktree beside other stories, with fourteen review passes, so no isolated duration was captured | 2026-11-06 |
| F-210 | Folder viewer value at the pointer | S46 | 3w | not measured, implemented by Claude implementer agents in a parallel worktree beside other stories, with five review passes, so no isolated duration was captured | 2026-11-06 |
| F-211 | Folder viewer measurements | S46 | 6w | not measured, implemented by Claude implementer agents in a parallel worktree beside other stories, with five review passes, so no isolated duration was captured | 2026-11-06 |
| F-208 | Folder viewer viewports | S46 | 6w | not measured, implemented by Claude implementer agents in a parallel worktree beside other stories, with nine review passes, so no isolated duration was captured | 2026-11-07 |
| F-209 | Folder viewer linked viewports | S46 | 4w | not measured, implemented by a Claude implementer agent in a parallel worktree beside other stories, with two review passes, so no isolated duration was captured | 2026-11-07 |
| F-226 | Release by series and study | S46 | 3w | not measured, implemented by GLM for the library half and by Claude implementer agents for the library test fix and the folder viewer half, in a parallel worktree beside other stories, with ten review passes, so no isolated duration was captured | 2026-11-07 |
| F-229 | JPEG XL decoding | S46 | 3w | not measured, implemented by GLM across many fix rounds with Claude rounds for some fixes, and the viewer and documentation half by GLM, in a parallel worktree beside other stories, with fourteen review passes, so no isolated duration was captured | 2026-11-07 |
| F-232 | Unsafe guard soundness | S46 | 2w | not measured, implemented by GLM in two rounds and by a Claude implementer after the pass 3 ruling moved doctest enforcement to the compiler, in a parallel worktree beside other stories, with nine review passes, so no isolated duration was captured | 2026-11-07 |
| F-233 | SIMD wasm builds compile SIMD code | S46 | 1w | not measured, implemented by GLM and by a Claude implementer for the pass 1 repair and the structural pin, in a parallel worktree beside other stories, with three review passes, so no isolated duration was captured | 2026-11-07 |
| F-212 | Folder viewer four corners at parity | S46 | 4w | 40 minutes measured for the first round, 09:19 to 09:59 GMT on 2026-11-07, by a Claude implementer in a head-to-head pair beside a GLM implementer, plus one fix round after the blind review whose duration was not measured | 2026-11-07 |
| F-224 | Frame identity | S46 | 3w | not measured, the library and package half implemented by GLM across a first round and one fix round with a Claude implementer for one documentation row, and the folder viewer half by a Claude implementer across three rounds, in a parallel worktree beside other stories, with seven review passes, so no isolated duration was captured | 2026-11-07 |
| F-231 | Session frame cache | S46 | 4w | not measured, implemented by GLM in a first round and two fix rounds and by Claude implementers for the documentation rounds after review passes 3 and 4, in a parallel worktree stacked on F-224 and F-226, with six review passes, so no isolated duration was captured | 2026-11-07 |
| F-213 | Folder viewer window presets by modality on number keys | S46 | 3w | not measured, implemented by a Claude implementer across a first round, a ruling round and five fix rounds after review passes 1 to 5, in a parallel worktree beside other stories, with seven review passes, so no isolated duration was captured | 2026-11-07 |
| F-236 | acceptTransferredFrame stack position | S46 | 1w | not measured, implemented by GLM in a first round and three fix rounds after review passes 1 to 3, pulled forward from S47 into a parallel worktree beside other stories, with four review passes, so no isolated duration was captured | 2026-11-08 |
| F-243 | JPEG-LS run mode decoded per T.87 | S46 | 3w | not measured, implemented and reviewed in a parallel worktree, so no isolated duration was captured | 2026-11-09 |
| F-225 | DICOM conformance report and Checks section | S46 | 4w | not measured | 2026-11-09 |
| F-244 | Encapsulated Pixel Data with an empty Basic Offset Table | S46 | 2w | not measured | 2026-11-09 |
| F-234 | Bounded sequence depth in parse_part10 | S46 | 1w | not measured | 2026-11-09 |
| F-228 | The Content Security Policy Ocelli needs | S46 | 2w | not measured | 2026-11-09 |
| F-237 | @ocelli/wasm npm packaging with release preflight tooling | S46 | 1w | not measured | 2026-11-09 |
| F-239 | Folder viewer colour frames through the library's colour stage | S46 | 12w | not measured | 2026-11-09 |
| F-240 | Matrix and tone-curve ICC profiles in stage 4 | S46 | 5w | not measured | 2026-11-09 |
| F-238 | Native build without wgpu's Metal backend: the shipped native build compiles no objc2 crate, proven by the resolved dependency graph for every Apple target, while development builds keep Metal for the tier A gate | S46 | 2w | not measured | 2026-11-09 |
| F-214 | Folder viewer mouse profiles and preferences | S46 | 2w | not measured | 2026-11-10 |
| F-215 | Folder viewer marks saved as TID 1500 and key images as a Key Object Selection | S46 | 4w | not measured | 2026-11-10 |
| F-227 | Automatic window per series when the file has none | S46 | 3w | not measured | 2026-11-11 |
| F-268 | Rustdoc links resolve | S47 | 1w | not measured | 2026-11-11 |
| F-269 | Vendored ritk-codecs JPEG-LS comments audited against ITU-T T.87 | S47 | 1w | not measured | 2026-11-11 |
| F-266 | Built example viewer loads its core from its own output | S47 | 1w | not measured | 2026-11-11 |
| F-272 | Oracle tests write nothing into the checkout | S47 | 1w | not measured | 2026-11-11 |
| F-267 | Folder viewer corners on enhanced multiframe CT and MR | S47 | 2w | not measured | 2026-11-12 |
| F-235 | VOI shader stage 1 matches LutChain on every tier | S47 | 2w | not measured | 2026-11-12 |
| F-205 | Validated shared preferences in the single showcase viewer | S47 | 3w | not measured | 2026-11-13 |
| F-204 | One stored pixel per device pixel in the single showcase viewer | S47 | 2w | not measured | 2026-11-13 |
| F-271 | ICC PCS to sRGB inverse measured both ways | S48 | 2w | not measured | 2026-11-15 |
| F-282 | Dirty layers recompose on a shared render target | S48 | 1w | not measured | 2026-11-15 |
| F-281 | Shipped wasm carries no build-machine path | S48 | 1w | not measured | 2026-11-16 |
| F-248 | Image and region histograms in the showcase | S48 | 3w | not measured | 2026-11-23 |
| F-249 | Searchable recursive metadata browser in the showcase | S48 | 4w | not measured | 2026-11-23 |
| F-250 | Metadata comparison and copy in the showcase | S48 | 2w | not measured | 2026-11-23 |
| F-263 | Additional ROI tools and measurement document save/load in the showcase | S48 | 6w | not measured | 2026-11-23 |
| F-265 | Bounded ECG waveform reading and display in the single showcase viewer | S48 | 6w | not measured | 2026-11-23 |
| F-274 | Window link sends the numeric window | S48 | 2w | not measured | 2026-11-23 |
| F-275 | Pooled series window after a file changes | S48 | 1w | not measured | 2026-11-23 |
| F-279 | S46 review hygiene | S48 | 1w | not measured | 2026-11-23 |
| F-280 | Viewer window has one owner | S48 | 1w | not measured | 2026-11-23 |
| F-288 | Measured cornerstone comparison of ECG waveform viewing in the showcase | S49 | 1w | not measured | 2026-11-24 |
| F-202 | Worker decode and owned frame render in the single showcase viewer | S49 | 6w | not measured | 2026-11-28 |
| F-284 | Annotation eraser, sculptor and visible undo and redo in the showcase | S49 | 3w | not measured | 2026-11-29 |
| F-247 | DICOM overlay planes and display shutters in the showcase | S49 | 4w | not measured | 2026-12-04 |
| F-270 | JPEG 2000 irreversible decode within a measured bound of OpenJPEG | S49 | 3w | not measured | 2026-12-04 |
| F-277 | Per-image auto window memory bounded | S49 | 1w | not measured | 2026-12-04 |
| F-246 | Nearest and linear display interpolation controls in the showcase | S49 | 3w | not measured | 2026-12-04 |
| F-252 | Patient-space linked cursor in the showcase | S49 | 4w | not measured | 2026-12-04 |
| F-245 | One showcase viewer for local, DICOMweb and future user-facing workflows | S49 | 4w | not measured | 2026-12-04 |
| F-283 | Rotation, advanced magnify, slice intersection and overlay grid controls in the showcase | S49 | 5w | not measured | 2026-12-04 |
| F-253 | MIP, MinIP and average slab controls in the showcase | S49 | 6w | not measured | 2026-12-04 |
| F-241 | DICOM video in the folder viewer and @ocelli/core | S49 | 12w | not measured | 2026-12-05 |
| F-295 | Comparative viewer memory investigation and cleanup of retired merged worktrees | S50 | 2w | not measured | 2026-12-05 |
| F-203 | Orthographic and oblique MPR in the single showcase viewer | S50 | 6w | not measured | 2026-12-05 |
| F-276 | Pyramid means across differing rescales and padding | S50 | 2w | not measured | 2026-12-05 |
| F-294 | Product-only README and runnable JavaScript usage in the npm package | S50 | 1w | not measured | 2026-12-05 |
| F-260 | Browser-owned DICOM conformance checks in the showcase | S50 | 4w | not measured | 2026-12-05 |
| F-255 | Actual 3D volume viewport in the showcase | S50 | 6w | not measured | 2026-12-05 |
| F-254 | Patient-space multi-volume fusion in the showcase | S50 | 5w | not measured | 2026-12-06 |
| F-264 | Segmentation editing and DICOM interchange in the showcase | S50 | 5w | not measured | 2026-12-06 |

## S46 acceptance status correction, 2026-11-09

F-208, F-209, F-212 and F-213 have delivered and reviewed implementation, but their original completion notes explicitly leave numbered final-tree browser observations open. Their current backlog state is corrected to `in-progress`, with reviewed implementation and acceptance pending. `/complete-feature` requires those observations or an explicitly approved scope change. The operator kept the checklist pending, which supplies no observation, waiver or carry decision.

- F-208, AC8 to AC12, final-tree viewport observations.
- F-209, AC16 to AC20 and AC22, final-tree linking observations. AC21 is an implementation mutation with existing recorded evidence.
- F-212, AC12, the three scale-bar browser measurements.
- F-213, AC13, the synthetic CT and MR preset click-through.

All earlier implementation entries, source, reviews, durations and delivery dates remain historical evidence. They do not establish these still-unperformed acceptance rows. No source capability is removed or rescheduled. The existing operator checklist remains the observation procedure.

## S46 operator acceptance closure, 2026-11-10

The operator's Chrome observations were recorded as passed on 2026-11-10: F-208 AC8 to AC12, F-209 AC16 to AC20 and AC22, F-212 AC12, F-213 AC13, F-214 AC12 and F-215 AC18. F-208, F-209, F-212 and F-213 return to `done`, and F-214 and F-215 are completed. Their earlier rows keep their original completion dates and durations, and no duration was measured for the observations. F-215 AC19 was optional and not chosen. F-227 is not part of this closure.
| F-256 | Volume transfer functions, shading and clipping in the showcase | S50 | 3w | not measured | 2026-12-06 |
| F-251 | Labelmap, contour and surface segmentation displays in the showcase | S50 | 5w | not measured | 2026-12-06 |
| F-259 | Safe JPEG XL JPEG Recompression decoding and showcase workflow | S50 | 5w | not measured | 2026-12-06 |
| F-261 | Fractional between-slice stack sampling in the showcase | S50 | 3w | not measured | 2026-12-06 |
| F-257 | Prior-study search and side-by-side reading in the showcase | S50 | 4w | not measured | 2026-12-06 |
| F-258 | Rendered exports, document workflows and planned GSPS read/apply in the showcase | S50 | 5w | not measured | 2026-12-06 |
| F-273 | Reference scalar normalization for the equipped comparison | S50 | 3w | not measured | 2026-12-07 |
| F-278 | Comparison page states what it is | S50 | 1w | not measured | 2026-12-07 |
| F-242 | MPEG-2 video decoded in Rust | S50 | 8w | not measured | 2026-12-07 |
| F-262 | One-viewer feature inventory, parity matrix and standing workflow gate | S50 | 3w | not measured | 2026-12-07 |
| F-120 | Frustum and LOD chunk selection | S51 | 8w | not measured | 2026-12-07 |
| F-296 | Volume ray shading gradient across brick seams | S51 | 2w | not measured | 2026-12-08 |
| F-297 | Clip-face shading gradient parity with the reference | S51 | 2w | not measured | 2026-12-08 |
| F-309 | Platform-aware corpus decode digests | S52 | 1w | not measured | 2026-12-08 |
| F-298 | First release on npm only | S52 | 1w | not measured | 2026-12-08 |
| F-300 | Shipped workers and image facts | S52 | 2w | not measured | 2026-12-10 |
| F-301 | StackViewport drawing into the caller's element, and its React binding | S52 | 3w | not measured | 2026-12-10 |
| F-302 | Single-frame eviction exported, and cache purge documented | S52 | 1w | not measured | 2026-12-10 |
| F-303 | PET percentile window computed in the worker | S52 | 1w | not measured | 2026-12-10 |
| F-304 | Browser consumer proof outside the workspace | S52 | 1w | not measured | 2026-12-10 |
| F-305 | Overlay surface for apps, option A | S52 | 1w | not measured | 2026-12-10 |
| F-306 | Migration guide from cornerstone-core 2.6.1 | S52 | 1w | not measured | 2026-12-10 |
| F-313 | A slice changed during a segmentation edit repaints at the edit's revision | S52 | 1w | not measured | 2026-12-10 |
| F-314 | No Modality LUT Sequence for XA and XRF images | S52 | 1w | not measured | 2026-12-10 |
| F-315 | Tier A rounds 8-bit unorm ties half up in every shader | S52 | 1w | not measured | 2026-12-10 |
| F-316 | Ray brick slot count capped at the residency bound | S52 | 1w | not measured | 2026-12-10 |
| F-317 | Histogram reply in flight on MPR entry is dropped | S52 | 1w | not measured | 2026-12-10 |
| F-318 | A header-refused request closes cleanly | S52 | 1w | not measured | 2026-12-10 |
| F-310 | Capability-based equipped verification | S52 | 2w | not measured | 2026-12-10 |
| F-299 | Part 10 by URL | S52 | 1w | not measured | 2026-12-10 |
| F-319 | Run the decode-worker integration suite in the test gate | S53 | 1w | not measured | 2026-12-13 |
| F-320 | Share the registered video source option keys with loadVideo | S53 | 1w | not measured | 2026-12-13 |
| F-321 | Require native video evidence when a sprint changes native video code | S53 | 1w | not measured | 2026-12-13 |
| F-307 | Trial port of dicom-tools-demo onto Ocelli | S53 | 4w | not measured | 2026-12-13 |
| F-308 | First npm release of WASM, Core and React | S53 | 1w | not measured | 2026-12-13 |
| F-322 | Reach 30 fps in dual-view stack cine at DPR 2 | S53.1 | 3w | not measured | 2026-12-13 |
| F-323 | Mask and VOI LUT accept never relabel a replaced frame | S53.1 | 1w | not measured | 2026-12-16 |
| F-324 | Re-cache keeps a resident frame's mask and table | S53.1 | 1w | not measured | 2026-12-16 |
| F-325 | Promote the F-322 CPU experiments | S53.1 | 2w | not measured | 2026-12-16 |
| F-327 | Publish the 0.1.1 npm patch | S53.1 | 1w | not measured | 2026-12-17 |
| F-121 | Adaptive per-LOD sample count with opacity correction | S54 | 8w | not measured | 2026-12-19 |
| F-122 | Residency budget, prefetch and eviction policy | S54 | 8w | not measured | 2026-12-19 |
| F-330 | Replace Ocelli's direct dcmjs usage with Rust and WebAssembly DICOM document support | S54 | 6w | not measured | 2026-12-19 |
| F-329 | Audit and remediate known dependency vulnerabilities across Rust, npm and Python | S54 | 2w | not measured | 2026-12-19 |
| F-328 | Upstream the target app's opt-in PET stack smoothing patch into Ocelli and verify playback and mask alignment | S54.2 | 1w | not measured | 2026-12-19 |
| F-331 | Organise the Ocelli folder viewer tools into a ribbon and contextual sidebar tabs | S54.2 | 1w | not measured | 2026-12-19 |
| F-332 | Put File timing and Custom FPS in the folder viewer Playback ribbon | S55 | 1w | not measured | 2026-12-20 |
| F-123 | Chunk-cost indicator surface | S55 | 3w | not measured | 2026-12-20 |
| F-124 | 4D and time-series as a first-class chunked axis | S55 | 12w | not measured | 2026-12-20 |
| F-333 | Evaluate separate Slice and Time controls on the folder viewer frame rail for 4D studies | S55 | 1w | not measured | 2026-12-20 |
| F-125 | Compute dispatch and buffer pools on the renderer device | S56 | 10w | not measured | 2026-12-20 |
| F-126 | Region growing and interactive segmentation kernels | S57 | 12w | not measured | 2026-12-20 |
| F-127 | End-to-end viewer filtering with denoise, smooth, sharpen and gradient | S58 | 10w | not measured | 2026-12-20 |
| F-128 | Per-frame histogram and ROI statistics on GPU | S59 | 8w | not measured | 2026-12-21 |
| F-131 | Tier-B fallback path for every kernel | S59 | 8w | not measured | 2026-12-21 |
| F-129 | Full-resolution MPR and oblique resampling on compute | S60 | 10w | not measured | 2026-12-21 |
| F-130 | Registration refinement kernels | S61 | 10w | not measured | 2026-12-22 |
| F-139 | GSPS write | S62 | 6w | not measured | 2026-12-22 |
| F-132 | ONNX Runtime Web on WebGPU with GPU-resident tensors | S62 | 10w | not measured | 2026-12-22 |
| F-140 | SNOMED CT and UCUM coded concept library | S63 | 6w | not measured | 2026-12-23 |
| F-133 | Zero-copy bridge from volume textures to model input | S63 | 8w | not measured | 2026-12-23 |
| F-141 | Bulk annotations tier for very large object counts | S64 | 8w | not measured | 2026-12-23 |
| F-134 | Prompt surface: point, box, and 3D propagation | S64 | 8w | not measured | 2026-12-23 |
| F-142 | Annotation provenance: tool, version, algorithm, operator | S65 | 5w | not measured | 2026-12-23 |
| F-135 | Result to DICOM SEG with model and prompt provenance | S66 | 6w | not measured | 2026-12-24 |
| F-136 | Window Management API: enumeration, placement, persistence | S67 | 8w | not measured | 2026-12-24 |
| F-151 | Render attestation: presentation state plus output hash | S67 | 8w | not measured | 2026-12-24 |
| F-137 | Multi-window session state sync across displays | S68 | 7w | not measured | 2026-12-24 |
| F-138 | Per-display calibration probe and DICOM Part 14 reporting | S68 | 8w | not measured | 2026-12-24 |
| F-150 | Deterministic pipeline audit: pin every source of variance | S69 | 10w | not measured | 2026-12-24 |
| F-154 | CRDT over viewport presentation state | S72 | 12w | not measured | 2026-12-25 |
| F-155 | Shared annotation editing with conflict resolution | S73 | 14w | not measured | 2026-12-25 |
| F-156 | Presence: cursors, viewport follow, participant list | S74 | 10w | not measured | 2026-12-25 |
| F-157 | Transport, auth and session lifecycle | S75 | 11w | not measured | 2026-12-26 |
| F-143 | Runtime pyramid discovery from VL Whole Slide Microscopy metadata | S76 | 10w | not measured | 2026-12-26 |
| F-144 | Frame-level DICOMweb tile retrieval and tile cache | S77 | 10w | not measured | 2026-12-26 |
| F-145 | ICC colour management pipeline | S78 | 10w | not measured | 2026-12-26 |
| F-146 | Additive multi-channel blending for immunofluorescence | S79 | 10w | not measured | 2026-12-26 |
| F-147 | Unified viewport model: WSI and volume in one scene graph | S80 | 14w | not measured | 2026-12-26 |
| F-148 | Cross-modality annotation correlation | S81 | 12w | not measured | 2026-12-26 |
| F-149 | Multi-server data sources within one study | S82 | 8w | not measured | 2026-12-26 |
| F-334 | Diagnose CPU and GPU stack differences by image region | S82.1 | 1w | not measured | 2026-12-27 |
| F-335 | Prepare the cross-machine reference determinism comparison | S82.1 | 1w | not measured | 2026-12-27 |
