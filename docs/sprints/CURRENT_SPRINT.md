# Current sprint, S50

**Milestone**: M21, one showcase viewer and usable feature completion, with M20 local viewer carries and the M14 pyramid-mean follow-up.
**Branch**: `sprint/s50`
**Opened**: 2026-12-05
**Goal**: Extend the showcase's volume and study workflows, finish the approved S49 carry work and verify viewer parity against the current stable Cornerstone3D reference.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-203 | E38.13 | Orthographic and oblique MPR in the single showcase viewer | All | 6w | done |
| F-242 | E4.12 | MPEG-2 video decoded in Rust | All | 8w | done |
| F-251 | E38.46 | Labelmap, contour and surface segmentation displays in the showcase | All | 5w | done |
| F-254 | E38.49 | Patient-space multi-volume fusion in the showcase | All | 5w | done |
| F-255 | E38.50 | Actual 3D volume viewport in the showcase | All | 6w | done |
| F-256 | E38.51 | Volume transfer functions, shading and clipping in the showcase | All | 3w | done |
| F-257 | E38.52 | Prior-study search and side-by-side reading in the showcase | All | 4w | done |
| F-258 | E38.53 | Rendered exports, document workflows and planned GSPS read/apply in the showcase | All | 5w | done |
| F-259 | E38.54 | Safe JPEG XL JPEG Recompression decoding and showcase workflow | All | 5w | done |
| F-260 | E38.55 | Browser-owned DICOM conformance checks in the showcase | All | 4w | done |
| F-261 | E38.56 | Fractional between-slice stack sampling in the showcase | All | 3w | done |
| F-262 | E38.57 | One-viewer feature inventory, parity matrix and standing workflow gate | All | 3w | done |
| F-264 | E38.59 | Segmentation editing and DICOM interchange in the showcase | All | 5w | done |
| F-273 | E38.64 | Reference scalar normalization for the equipped comparison | All | 3w | done |
| F-276 | E30.8 | Pyramid means across differing rescales and padding | Rust | 2w | done |
| F-278 | E38.68 | Comparison page states what it is | TS | 1w | done |
| F-294 | E19.15 | Product-only README and runnable JavaScript usage in the npm package | Build | 1w | done |
| F-295 | E38.78 | Comparative viewer memory investigation and cleanup of retired merged worktrees | All | 2w | done |

`grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` counts the sprint stories.
`python3 scripts/sprint_workflow.py status` reports the current workflow state.

## What this sprint is

S50 extends local volume viewing and its controls, prior-study reading, document
export and presentation-state handling, JPEG XL recompression and browser
conformance. The carried work covers remote MPR, segmentation and fusion,
fractional stack sampling and the remaining MPEG-2 benchmark. S50 also
updates the product and npm README files, investigates comparative memory use,
and resumes the equipped comparison after the December 7 operator decision.

## What is carried in

These are the close dispositions recorded in the S49 `CURRENT_SPRINT.md` at tag `s49`.

- **F-203** the operator carried the remote MPR phase to S50 on 2026-12-04. Local orthographic and oblique MPR are integrated. AC15 and AC26 stay open for bounded DICOMweb series retrieval, remote volume staging, the browser coverage and the delivery documentation.
- **F-273** S49 recorded the operator's equipped-study hold on 2026-11-23 and left the equipped comparison unavailable for S49.
- **F-278** S49 carried this story with its F-273 dependency under the same ruling.
- **F-251** carried by operator ruling during the S49 run, which started F-252 and F-253 in its place. No F-251 code is in the S49 tree and its approved plan stands.
- **F-254** carried by the same operator ruling. Fusion depends on F-203's volume worker, now in the tree, and no F-254 code is in the S49 tree.
- **F-261** carried by the same operator ruling. No F-261 code is in the S49 tree.
- **F-264** carried by the same operator ruling. It depends on F-251, carried with it, and no F-264 code is in the S49 tree.
- **F-242** the operator carried AC16 to AC18 on 2026-12-02. S49 integrated the decoder, both playback routes and the lazy MPEG-2 module. S50 added the benchmark and its two 300-picture clips. Composed release run 3 recorded 250 ordered SD changes in ten seconds and 196 ordered HD changes on the same artifacts.

### F-241 browser Main 10 evidence

The operator carried only the browser-library HEVC Main 10 portion of
F-241 AC11 to S50. The macOS folder viewer's Main 10 playback and every
other F-241 acceptance row stay in S49. The S50 proof requires readable
10-bit output in the library worker for both approved containers. Firefox
Developer Edition 162.0 was retried during S50 and refused both synthetic
containers through the built library worker with VideoError Unsupported.
The readable 10-bit observation remains open. Keep this library-worker
acceptance row visible when S51 opens, with the exact approved MP4 and
transport-stream inputs and a physical 10-bit pixel witness.

## Cornerstone3D reference

The standing reference remains Cornerstone3D 5.8.2 under D-11. The
isolated 5.28.0 development profile rendered the same approved corpus
with its own lock and policy. The candidate comparison passed all
74 judged reference views in both profiles. The development profile
added seven unmeasured JPEG XL views and failed the coverage gate.
The separate alternating synthetic CT comparison recorded first
and next frame latency for both profiles and Ocelli.

## Dependency order

F-203, F-242, F-259, F-260, F-276, F-294 and F-295 have completed
tracked prerequisites. F-273 has completed its tracked prerequisite. F-278
follows F-273.

- **F-251** depends on F-203 and F-255 for MPR overlays and 3D surface display.
- **F-254** depends on F-203.
- **F-255** depends on F-203.
- **F-256** depends on F-255.
- **F-257** depends on F-203 for current/prior ownership of remote MPR.
- **F-258** depends on F-203 and F-255 for remote and volume capture.
- **F-261** depends on F-203.
- **F-262** depends on F-203, F-251, F-254, F-255, F-256, F-257, F-258, F-259, F-260, F-261, F-264, F-242.
- **F-264** depends on F-251.
- **F-278** depends on F-273.

## The defect class this sprint is exposed to

A remote or derived volume can place correct samples at the wrong patient
coordinates. Verify row and column spacing, the orientation vectors and the
projected slice positions before resampling or attaching a segmentation.
For coarse volume means, qualify each sample's rescale and padding before
contributing it to a level. Decoder and reference changes need independently
derived witnesses for colour and frame identity.

## What "done" means

An acceptance row needs its declared test or controlled measurement on the
integrated tree. Remote MPR must prove bounded series retrieval, staging and
physical presentation. The MPEG-2 work must produce the planned benchmark
fixtures and receipts. The comparative viewer report records the exact version,
host, fixture and observed axes. F-262 can close after its viewer prerequisites
pass and the documented rows report the available tiers and named refusals.
F-294 verifies the JavaScript example from the packed npm artifact. F-295
records the matched memory sessions, attributes the largest measured costs
and records which merged checkout directories were safe to remove.

## Equipped comparison resumed in S50

On 2026-12-07 the operator lifted the equipped-study hold and directed
F-273 and F-278 to remain in S50. F-273 verified the reference route on
controlled fixtures and completed the equipped protocol with the approved
local studies and the manifest-bound public DX image. The independent
audit verified the full timing inventory and the private midpoint
precheck. F-278 used that schema and approved study set to generate
the operator-study comparison pair in a separate local checkout. The
independent review verified both outputs. External publication remains
operator-owned.
