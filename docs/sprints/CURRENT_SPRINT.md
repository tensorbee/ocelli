# Current sprint, S53.1

**Milestone**: M23, stack cine performance follow-up.
**Branch**: `sprint/s53.1`
**Opened**: 2026-12-13
**Goal**: Reach 30 fps in dual-view stack cine at DPR 2 and qualify the packaged and trial renderer measurements on an idle equipped Linux workstation.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-322 | E17.16 | Reach 30 fps in dual-view stack cine at DPR 2 and qualify the packaged and trial renderer measurements on an idle equipped Linux workstation | All | 3w | done |
| F-323 | E17.17 | A mask or VOI LUT accept attaches only to the cache entry that answers for the displayed content and extent, so a prefetched replacement under the displayed stack key is never relabelled and drawn as the displayed frame, predates S53.1 | Rust | 1w | done |
| F-324 | E17.18 | A same-content, same-extent re-cache of a resident stack frame keeps the mask and VOI LUT table already accepted for it, so a later resident show never draws that frame unmasked or through the wrong window, predates S53.1 | Rust | 1w | done |
| F-325 | E17.19 | Cut renderer CPU per image in dual-stack cine on the CPU raster with output bytes identical, by promoting the reviewed F-322 CPU experiments, and record the matched batch against the incumbent | All | 2w | done |
| F-327 | E19.18 | Prepare and publish the 0.1.1 npm patch with stack playback improvements and resident mask and VOI LUT fixes | Build | 1w | in-progress |

`python3 scripts/sprint_workflow.py status` reports the current workflow state.
`BACKLOG.md` carries the full story and its dependencies.

## Reproducing the workstation setup

On the Linux workstation, complete this preflight before repeating the
measurements.

1. Follow the Linux prerequisites in [Developer setup](../DEVELOPER_SETUP.md).
   Check Git and the repository hooks, the pinned Rust toolchain and WASM
   target, Clippy, rustfmt, wasm-pack, cargo-deny, Node and npm, Python and
   uv, and the native tools including FFmpeg and FFprobe. Install anything
   missing with the documented platform or toolchain installer. Run
   `uv sync --locked` and `npm ci` at the root, then install the locked
   dependencies for `tools/oracle` and `tools/bench`.
2. In a graphical Linux session with a physical GPU, check the approved
   Chrome stable build and Playwright Chromium. Install missing browser
   components and system libraries using Developer setup. Use headed Chrome
   for the stack measurements. Set `OCELLI_F262_EQUIPPED=1` and
   `OCELLI_F262_CHROME_VERSION` to the approved four-part Chrome version.
3. Verify the approved local corpus with `bin/ocelli.sh corpus`. If it is
   missing, populate it as described in Developer setup. Run
   `bin/ocelli.sh bench --list` and check that the migration app checkout
   and the approved anonymised comparison inputs are available. Record the
   OS, CPU, physical GPU and browser version with the setup evidence.
   Resolve missing prerequisites before collecting the baseline.

## What this sprint is

F-322 measures the packaged Ocelli stack viewer and the migration app on an
idle equipped Linux workstation with approved Chrome. It compares the two renderers in the
migration app under the same conditions and profiles rasterization and pixel
copy before changing the implementation. The paired measurements cover CT/CT
and CT/PT with two 512 by 512 CSS pixel viewports at DPR 2.

## What is carried in

S53 closed all five stories and accepted the observed 15 fps per view under
background load as a limitation of the 0.1.0 release. F-322 takes the
equipped cine and cache observations from F-301 AC24 and AC25 and the
migration comparison from F-307 AC7. The earlier open acceptance observations
remain recorded in this file at tag `s53`.

## Dependency order

F-301 and F-307 are done. F-322 reached 29.9 to 30 fps per packaged view
and 30 to 30.1 fps in the original migration app with the candidate assets.
The [measurements](../lld/benchmarks.md) separate the matched 512 by 512
comparison from native DPR 2. Cornerstone still uses less CPU and memory
during playback and opens a fresh study faster.

## The defect class this sprint is exposed to

A cine clock can count requested slices while the viewport presents fewer
frames, or make a cold-cache run look faster by reusing decoded frames. Count
frames actually presented by each viewport and keep resident and cold-cache
measurements distinct. A faster render must preserve the displayed pixels and
the cache and worker memory bounds.

## What done means

Record matched before-and-after median and p95 timings and presented frame
counts from three runs per case. With the resident and cold-cache workloads
and their declared prefetch settings, each Ocelli view reaches at least
29.5 frames per second and at most 33.4 ms p95 show-to-presented latency.
Preserve pixel parity, verify the existing memory bounds, and retain the
raw paired observations for the incumbent renderer and Ocelli.
