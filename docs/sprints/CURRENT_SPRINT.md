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
