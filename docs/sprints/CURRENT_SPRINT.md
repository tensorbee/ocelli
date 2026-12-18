# Current sprint, S54

**Milestones**: M14, out-of-core volume streaming. M21, native video.
M23, stack cine and migration follow-up.
**Branch**: `sprint/s54`
**Opened**: 2026-12-17
**Goal**: Improve large-volume rendering, add native video on Linux,
and replace Ocelli's dcmjs document paths.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-121 | E30.3 | Adaptive per-LOD sample count with opacity correction | Rust | 8w | in-progress |
| F-122 | E30.4 | Residency budget, prefetch and eviction policy | Rust | 8w | in-progress |
| F-311 | E4.16 | Linux native video backend for the folder viewer: H.264 and HEVC decoded through a hardware decode API behind the same native video ABI the VideoToolbox backend implements, under a licence the licence gate accepts, with its own equipped receipts on a Linux host | Rust | 3w | in-progress |
| F-329 | E19.19 | Audit and remediate known dependency vulnerabilities across Rust, npm and Python | Build | 2w | pending |
| F-330 | E19.20 | Replace Ocelli's direct dcmjs usage with Rust and WebAssembly DICOM document support | All | 6w | in-progress |

## What this sprint is

F-121 adjusts volume ray sampling with level of detail while preserving
opacity. F-122 sets the residency budget and governs prefetch and eviction.
F-311 adds H.264 and HEVC hardware decoding to the private folder viewer
on the Linux workstation used for S53.1. F-330 ports Ocelli's DICOM document
readers and writers to Rust/Wasm.

## What is carried in

F-121 takes the F-120 handoff to pin the opacity reference step to
level 0's minimum spacing before drawing coarser levels. The verified
0.1.1 npm release includes the S53.1 cine and cache improvements.

## Dependency order

F-120, F-310 and F-327 are done. Run F-121 before F-122.
Review the shared native video ABI and the shared GPU and ledger resources during sprint design.

## The defect class this sprint is exposed to

A coarser sampling step can change opacity, or eviction can remove a
brick still needed by an active view. Native video setup and refusal
must report the actual backend.

## What done means

Keep volume opacity within the defined bounds across adjacent levels
of detail and keep residency within budget during sustained navigation.
Record equipped H.264 and HEVC receipts on Linux. Verify legacy reports,
Key Objects and exact capture pixels through the packed consumer and viewer.

## Carried forward from S54

- **F-311** needs a Linux decoder that accepts both original 64 by 64 HEVC clips.
  Keep the Linux preview and its strict native assertions. Repeat MP4
  and TS playback on suitable Linux hardware before recording acceptance.
  This follow-up has no assigned sprint. S54.1 stays Windows-only.

- **F-329** is deferred by operator direction. The current work is limited
  to application functionality, compatibility and performance. No new sprint
  has been assigned.

- **F-312** moves to the Windows-only S54.1 by operator decision. It requires
  an equipped Windows host and will start from the shared native ABI that
  lands in S54.

- **F-328** moves to S54.2 on the Mac after Windows-only S54.1 by operator
  decision. Use the approved local comparison inputs there.

## Execution host

Continue S54 on the equipped Linux workstation used for S53.1. Begin with
the tool and hardware checks in the handoff.

## Linux application review, 2026-12-18

The application checkout on sprint/s54 includes the F-121 and F-330
integration commits and staged F-122, F-311, F-330 follow-up and CPU raster changes.
The application tree after the depth and report corrections was
`bec00cb3f32e791ff5470189816c6361203a2a27`. Full sprint acceptance is open.
The operator limited the remaining checks to application functionality,
compatibility and performance. The required combined profile
includes excluded checks. F-311 and F-329 are carried. F-121, F-122 and
F-330 await formal completion. No combined workflow receipt was issued.

Chrome 159.0.8154.112 on the Quadro P400 drew the 100-brick WebGPU
and 32-brick WebGL2 cases. Peak charged bytes during the larger navigation
case were 210,240,000 out of 268,435,456. After a pan, reversal released four speculative
cells on WebGPU and one on WebGL2. In 2,000 navigation steps across
four budgets, live slots stayed distinct and pinned peers stayed stable.
The camera now projects depth in the volume coordinate system using
double precision. Both rotated and axial tests passed at five slider
positions. Focused runs passed 141 tests in nine renderer suites
including physical GPU coverage, 28 residency tests, 29 CPU raster
tests, 297 worker tests and TypeScript checking.

The isolated installed consumer had neither dcmjs nor adm-zip. F-330
restored nested option validation for identity and individual sources.
The packed readers preserved French, Greek and Japanese text from
both old and new Ocelli reports. The writer declares UTF-8 when needed
and uses ST for both coding scheme text attributes. All 161 document
and loader tests and 13 Rust document tests passed. Legacy reader and
writer combinations preserved the capture pixels. After normalising
generated UIDs, three basic TID 1500 datasets differ from the legacy
writer only by the required root ValueType of CONTAINER. The strict
comparison retains those differences and exits with status 1.
The real viewer reopened marks and Key Objects and matched local and
remote captures, including MPR and ray views.

F-311 needs an equipped Linux device capable of the original 64 by 64
HEVC clips. This driver painted both original AVC streams and refused
both HEVC streams. The strict open-GOP hash assertion remains in place.
All four supplemental 192 by 192 streams played through the native
backend. They do not satisfy the original HEVC acceptance requirement.

### Additional stack performance work

The release raster uses the existing direct compact sample key for
magnified runs. A proposed stream buffer change was excluded after
a paired trial showed no process memory benefit. The external trial
used revision 966ff9d808a030806c803f9397e9619b0977bb18. The staged
builder now resolves the three local 0.1.1 packages without temporary
edits. Three fixture tests passed. Before the later camera and
document fixes, all 21 rebuilt application files matched the measured
candidate byte for byte. The playback table describes that trial. A canvas context hint
raised scale 2 CT playback CPU from 19.31 to 20.70 ms per image and
was excluded. The event experiment did not justify caching extra state. The old Ocelli cold
batches failed the fetch census and are excluded from the comparison.

The following are medians of three paired synthetic playback trials.
CPU is milliseconds per presented image. RSS is aggregate browser
resident memory after playback in MiB. The packaged cine rate was 30 FPS.

| Display scale | Panels | Ocelli CPU | Cornerstone CPU | Ocelli RSS | Cornerstone RSS |
|---|---|---:|---:|---:|---:|
| 1 | CT/CT | 18.02 | 14.49 | 1533.55 | 1462.69 |
| 1 | CT/PT | 17.24 | 14.85 | 1378.88 | 1327.02 |
| 2 | CT/CT | 19.31 | 14.39 | 1564.80 | 1462.71 |
| 2 | CT/PT | 18.67 | 14.87 | 1413.82 | 1327.74 |

At scale 1, median next-slice time was 18.1 ms for CT and 12.8 ms for PT
versus 29.9 and 34.3 ms in Cornerstone. CPU and RSS remain higher in
all four playback comparisons. This review treats the performance
target as follow-up work under the instruction to proceed to closure. Keep the four measurements as the baseline for
future CPU and memory work. See the local target/s54-linux directory
for per-run measurements and focused application results.
