# Current sprint, S49

**Milestone**: M21, one showcase viewer and usable feature completion, and M20, local folder viewer.
**Branch**: `sprint/s49`
**Opened**: 2026-11-23
**Goal**: MPR, segmentation display and editing, fusion, slab and fractional sampling, and the remaining viewer controls in the one showcase viewer, with the S48 carries finished. The full goal line is the S49 entry in `SPRINT_PLAN.md`.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-203 | E38.13 | Orthographic and oblique MPR in the single showcase viewer | All | 6w | in-progress |
| F-251 | E38.46 | Labelmap, contour and surface segmentation displays in the showcase | All | 5w | pending |
| F-252 | E38.47 | Patient-space linked cursor in the showcase | All | 4w | done |
| F-253 | E38.48 | MIP, MinIP and average slab controls in the showcase | All | 6w | done |
| F-254 | E38.49 | Patient-space multi-volume fusion in the showcase | All | 5w | pending |
| F-261 | E38.56 | Fractional between-slice stack sampling in the showcase | All | 3w | pending |
| F-264 | E38.59 | Segmentation editing and DICOM interchange in the showcase | All | 5w | pending |
| F-283 | E38.71 | Rotation, advanced magnify, slice intersection and overlay grid controls in the showcase | All | 5w | done |
| F-284 | E38.72 | Annotation eraser, sculptor and visible undo and redo in the showcase | All | 3w | done |
| F-288 | E38.74 | Measured cornerstone comparison of ECG waveform viewing in the showcase | All | 1w | done |
| F-202 | E38.12 | Worker decode and owned frame render in the single showcase viewer | All | 6w | done |
| F-241 | E4.11 | DICOM video in the folder viewer and @ocelli/core | All | 12w | in-progress |
| F-242 | E4.12 | MPEG-2 video decoded in Rust | All | 8w | in-progress |
| F-245 | E38.40 | One showcase viewer for local, DICOMweb and future user-facing workflows | All | 4w | done |
| F-246 | E38.41 | Nearest and linear display interpolation controls in the showcase | All | 3w | done |
| F-247 | E38.42 | DICOM overlay planes and display shutters drawn in the showcase | All | 4w | done |
| F-270 | E4.15 | JPEG 2000 irreversible decode within a measured bound of OpenJPEG | Rust | 3w | done |
| F-273 | E38.64 | Reference scalar normalization for the equipped comparison | All | 3w | pending |
| F-277 | E38.67 | Per-image auto window memory bounded | Rust | 1w | done |
| F-278 | E38.68 | Comparison page states what it is | TS | 1w | pending |

`grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` prints the story count. The Status column is hand-typed from BACKLOG status at sync, and `python3 scripts/sprint_workflow.py status` is authoritative.

## What this sprint is

S49 builds the showcase's volume workflows on the S48 base: orthographic and oblique MPR, the patient-space linked cursor, MIP, MinIP and average slab controls, patient-space multi-volume fusion, fractional between-slice stack sampling, labelmap, contour and surface segmentation displays, segmentation editing with DICOM interchange, the rotation, advanced magnify, slice intersection and overlay grid controls, the annotation eraser, sculptor and visible undo and redo, and the measured cornerstone comparison of ECG waveform viewing. Beside them sit the ten stories carried from S48: the open rows of F-202, F-241, F-242, F-245 and F-247's remote half, F-246's measurement baseline, F-270's and F-277's branch work, the operator-held F-273 with F-278 behind it.

## What is carried in

From the S48 close on 2026-11-23, with the reasons recorded under `## Carried forward from S48` in the S48 file at tag `s48`:

- **F-202**: carried by the operator closing S48 with the ready set. Remote DICOMweb display through the browser decode and render workers is in the tree, and the open rows are AC8, AC13, AC16, AC19, AC21, AC22, AC23, AC25, AC26, AC28 and aspect obligation 8, with the remote route tests and AC25's test arming not yet written, and the decode module's size record has no accept path, gzip ceiling or history chain, which AC11 asks for. The sources name no first S49 task.
- **F-241**: DICOM video is integrated in the folder viewer and `@ocelli/core`, with AC18, AC22, AC24 and AC27 open beside partial rows, the Safari evidence and the deferred measurements. The sources name no first S49 task, and F-242 depends on it.
- **F-242**: the first S49 task is a further clean review pass over the last fix rounds, which only mutation and the browser suite have verified. The decoder, both playback routes, the lazy MPEG-2 module and MONOCHROME2 are in the tree, and at the S48 close a MONOCHROME2 MPEG-2 file did not paint because the page refused a one-channel video reply. S49's slice A fixed that and was integrated in `c1e182a1`, with the opening review recorded in `.claude/reviews/F-242-s49-lazy-mono-pass-1.md`.
- **F-245**: in the tree with AC8 open, which needs an idle host. The sources name no first S49 task.
- **F-246**: the first S49 task is its six-measurement baseline, taken first on an idle host, under the operator ruling of 2026-11-20 with its re-approved plan, digest 54755826, and no restriction lifted. The sources name no code location.
- **F-247**: only the remote half is carried. The local half is in the tree, and the remote rows AC12, AC14, AC15, AC19 and AC24 wait on F-202's remote route, until which every remote frame says its shutter or overlay is not applied.
- **F-270**: no F-270 code is in the S48 tree. Resume from branch `work/f-270-candidate`, and AC12 needs a quiet host.
- **F-273**: the operator's real-study hold is preserved and the equipped comparison remains unavailable, so no first S49 task is named and no code location is stated.
- **F-277**: no F-277 code is in the S48 tree. The product code restarts from the plan, the amended benchmark instrument is on branch `work/f-277-instrument`, and the operator has deferred its baseline measurement.
- **F-278**: waits behind held F-273 and cannot be implemented or accepted before it resumes. No code location is stated.
- **F-248 AC19**: the bench comparison of `viewer.scroll_rate` and `viewer.resident_memory` against `ci/bench-baseline.json` was deferred by the operator on 2026-11-23 under the S48 measurement-deferral ruling, to be re-run with the S49 measurement batch on the F-216 host class.
- **F-265 AC24**: owed to the first CI viewer-browser run after push. The push happened on 2026-11-23, so it is to be checked from that CI run.
- **F-265 AC26**: the measured cornerstone comparison is carried to F-288, in this sprint.
- **F-265 AC22, AC23, AC27 and AC28** rest on F-202's and F-245's remote route and are re-verified when those land, by operator ruling of 2026-11-23.
- **F-263**: phase 1 closes with P1-AC5, P1-AC8, D9 and the Windows and Linux spline delete chord carried to F-283.
- The known load-sensitive corners.mjs timeout: the S48 final sprint gate's first run failed viewer-browser at corners.mjs `enhanced frame3: exact held request admission timed out` and its second run passed viewer-browser alone on the same tree, with the note that the same timeout had been seen twice before under full-gate load (`.claude/scratch/S48-run.json`, key `S48-final-sprint-gate`).
- The open operator item: ESLint still walks `.claude/scratch/`, which is gitignored but absent from `eslint.config.js` `ignores`, and flat-config ESLint does not read `.gitignore` (`.claude/reviews/S48-guard-message-pass-1.md` N1). An `ignores` entry would close it.

## The defect class this sprint is exposed to

A slice or overlay drawn at the wrong place in the patient, or a video frame quietly drawn with another frame's pixels. F-203's MPR, F-253's slabs and F-254's fusion resample a source volume, and the quietly wrong case is sampling it in voxel index order while calling the result patient space, which shows a shifted or sheared copy of the anatomy. F-252's linked cursor and F-254's fused overlay build positions from projected IPP and direction cosines, and the quietly wrong cases are scaling the column direction with PixelSpacing[1] instead of PixelSpacing[0], which stretches positions along the column direction by the ratio of the two spacings on non-square pixels, and is invisible on square ones, and taking slice spacing from a SpacingBetweenSlices tag instead of from consecutive projected IPPs, which misplaces every slice when frames overlap or gap. F-251 and F-264 align a labelmap to the source geometry, and the quietly wrong case is drawing a labelmap built on a different grid straight onto the display volume, painting the structure a slice or a row off. F-242's plan states the rule in its own words: "A corrupt slice refuses the frame by name and keeps the last good frame. No error concealment is applied", and its AC10 row reads "Refusals by name, each keeping the last frame". Drawing frame n's pixels labelled as frame m, or painting a MONOCHROME2 video frame as noise instead of naming the refusal, is the defect this sprint is exposed to.

## What "done" means

A story is done when its last review has no defect or smell, its feature profile passed on the integrated tree, and every numbered acceptance row has its declared evidence. A measurement row that needs the F-216 host or an idle machine is not done by a run on a busy one, which is recorded as an observation, as F-245's AC8 was in S47. F-241 is done only with its viewer part, corpus rows and bench subject, not with the library alone.

## F-241 browser Main 10 evidence

The operator carried only the browser-library HEVC Main 10 portion of
F-241 AC11 to S50. The macOS folder viewer's Main 10 playback and every
other F-241 acceptance row stay in S49. The S50 proof requires readable
10-bit output in the library worker for both approved containers.

## Carried forward from S49

- **F-203** the operator carried the remote MPR phase to S50 on 2026-12-04. Local orthographic and oblique MPR are integrated. AC15 and AC26 stay open for bounded DICOMweb series retrieval, remote volume staging, the browser coverage and the delivery documentation.
- **F-273** the operator's real-study hold continues, by operator ruling in the S49 design round on 2026-11-23. The equipped comparison stays unavailable and no S49 work is spent on it.
- **F-278** waits behind held F-273, carried with it by the same ruling of 2026-11-23.
- **F-251** carried by operator ruling during the S49 run, which started F-252 and F-253 in its place. No F-251 code is in the S49 tree and its approved plan stands.
- **F-254** carried by the same operator ruling. Fusion depends on F-203's volume worker, now in the tree, and no F-254 code is in the S49 tree.
- **F-261** carried by the same operator ruling. No F-261 code is in the S49 tree.
- **F-264** carried by the same operator ruling. It depends on F-251, carried with it, and no F-264 code is in the S49 tree.
- **F-242** carried by operator ruling on 2026-12-02. Its decoder, both playback routes and the lazy MPEG-2 module are integrated in S49, and AC16 to AC18 stay open because the `codec.mpeg2_decode` bench subject and the 300-frame MPEG-2 clips they measure do not exist yet. The first S50 task is that subject and its clips.
