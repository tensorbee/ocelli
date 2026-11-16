# Current sprint, S48

**Milestone**: M21, one showcase viewer and usable feature completion, and M20, local folder viewer.
**Branch**: `sprint/s48`
**Opened**: 2026-11-13
**Goal**: Complete stack workflows in the showcase on top of browser worker decode and render, with the work carried from S47. The full goal line is the S48 entry in `SPRINT_PLAN.md`.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-202 | E38.12 | Worker decode and owned frame render in the single showcase viewer | All | 6w | pending |
| F-241 | E4.11 | DICOM video in the folder viewer and @ocelli/core | All | 12w | in-progress |
| F-242 | E4.12 | MPEG-2 video decoded in Rust | All | 8w | pending |
| F-245 | E38.40 | One showcase viewer for local, DICOMweb and future user-facing workflows | All | 4w | in-progress |
| F-246 | E38.41 | Nearest and linear display interpolation controls in the showcase | All | 3w | pending |
| F-247 | E38.42 | DICOM overlay planes and display shutters drawn in the showcase | All | 4w | pending |
| F-248 | E38.43 | Image and region histograms in the showcase | All | 3w | pending |
| F-249 | E38.44 | Searchable recursive metadata browser in the showcase | All | 4w | pending |
| F-250 | E38.45 | Metadata comparison and copy in the showcase | All | 2w | pending |
| F-263 | E38.58 | Additional ROI tools and measurement document save/load in the showcase | All | 6w | pending |
| F-265 | E38.60 | Bounded ECG waveform reading and display in the single showcase viewer | All | 6w | pending |
| F-270 | E4.15 | JPEG 2000 irreversible decode within a measured bound of OpenJPEG | Rust | 3w | in-progress |
| F-271 | E38.63 | ICC PCS to sRGB inverse measured both ways | Rust | 2w | done |
| F-273 | E38.64 | Reference scalar normalization for the equipped comparison | All | 3w | carried |
| F-274 | E38.65 | Window link sends the numeric window | TS | 2w | pending |
| F-275 | E38.66 | Pooled series window after a file changes | All | 1w | pending |
| F-277 | E38.67 | Per-image auto window memory bounded | Rust | 1w | in-progress |
| F-278 | E38.68 | Comparison page states what it is | TS | 1w | carried |
| F-279 | E38.69 | S46 review hygiene | All | 1w | pending |
| F-280 | E38.70 | Viewer window has one owner | All | 1w | pending |
| F-281 | E19.9 | Shipped wasm carries no build-machine path | Build | 1w | done |
| F-282 | E19.10 | Dirt on one layer of a shared render target reaches every layer | Rust | 1w | done |

`grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` prints the story count. The Status column is hand-typed from run state at sync, and `python3 scripts/sprint_workflow.py status` is authoritative.

## What this sprint is

S48 builds the showcase's remaining stack workflows, display interpolation, overlays and shutters, histograms, the recursive metadata browser with compare and copy, the phase 1 ROI tools and measurement documents, and ECG waveforms, on F-202's browser worker decode and owned frame render, which most of them depend on. Beside them sit MPEG-2 decoded in Rust after F-241's video, two codec measurements, the equipped comparison's reference scalar route and its comparison page, and the S46 and S47 review follow-ups.

## What is carried in

From the S47 close on 2026-11-13, with the reasons recorded under `## Carried forward from S47` in the S47 file at tag `s47`:

- **F-202**: design approved with deviations D-34 and D-35 marked planned. Implementation starts here, after F-241 per the lead's order.
- **F-241**: phases 1 and 2 are on `work/f-241-glm` at `18ea821c`. Fix round 4 of phase 2 is not yet reviewed, so review pass 5 is the first F-241 task. Approach items 6 to 9 and the browser and equipped-host rows remain.
- **F-245**: integrated at `ac962c64`. AC8 is owed on an idle host, and the in-source vitest blocks in `packages/core/dist` are removed from the built package.
- **F-273** and **F-278**: on the bounded-packet path under the real-study hold, F-278 after F-273.
- Whole-sprint review pass 3's four wording nitpicks, recorded in the S47 verification commit `d677d341`.

## The defect class this sprint is exposed to

A remote frame drawn with the wrong patient's labels or the wrong per-frame window. F-202 brings remote pixels into the same cell as the local image, and every workflow built on it reads attributes, windows and geometry. The quietly wrong cases are a local label or readout left over a remote frame, an enhanced multiframe drawn with its top-level rescale instead of its frame's own, and a second copy of the attribute resolution that drifts from the local route. F-202's plan pins all three, and every story that reads frame attributes after it uses the one shared resolver.

## What "done" means

A story is done when its last review has no defect or smell, its feature profile passed on the integrated tree, and every numbered acceptance row has its declared evidence. A measurement row that needs the F-216 host or an idle machine is not done by a run on a busy one, which is recorded as an observation, as F-245's AC8 was in S47. F-241 is done only with its viewer part, corpus rows and bench subject, not with the library alone.

## Design decisions, 2026-11-14

The operator accepted the consolidated recommendations in the resumed
run-sprint session. F-263 retains phase 1 in S48. F-283 and F-284 hold
phases 2 and 3 in S49,5w and3w respectively, and F-264 now depends on F-284. S49 is39w.
The selected codec, memory and budget choices are recorded in the affected
plans. Design approval still requires clean independent review.

## Implementation, 2026-11-16

F-271 is complete with the retained ICC inverse decision. F-282 is complete
with ordered shared-target recomposition. F-281 is complete with validated
wasm-only path remapping and publication scans. Each has clean independent
implementation review and final-tree feature verification. F-286 records
the separate overlay alpha-compositing gap. F-287 records the pre-existing
pin-probe toolchain contract gap. Both follow-ups are unscheduled.
F-270's decoder, final three-column replay, publication corrections and LLD
are reviewed. Its formatting repair, quiet benchmark and completion remain
open. F-241's held-recovery consumer correction is reviewed, while local
Part10 input and the rest of the feature remain open. F-277's instrument is
reviewed, with the optimization preserved and parked until its required
baseline is acquired. No unperformed host observation is claimed.
The resumed implementation queue is assigned to GLM through OpenCode with
at most three workers. The coordinator reviews changes before integration.
Browser, GPU and timing work remain serialized.

## Carried forward from S48

- **F-273** The operator's existing real-study hold is preserved from the
  Claude handoff. The equipped comparison remains unavailable and no
  implementation or acceptance is claimed in S48.
- **F-278** Depends on held F-273's bounded-packet comparison route and record.
  Its approved design remains preserved, but this sprint cannot implement
  or accept it before the operator-held dependency resumes.
