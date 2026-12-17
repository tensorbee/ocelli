# Current sprint, S54

**Milestones**: M14, out-of-core volume streaming. M21, native video.
M23, stack cine and migration follow-up.
**Branch**: `sprint/s54`
**Opened**: 2026-12-17
**Goal**: Improve large-volume rendering, add native video on Linux, upstream PET
stack smoothing, replace Ocelli's dcmjs document paths and remediate dependency advisories.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-121 | E30.3 | Adaptive per-LOD sample count with opacity correction | Rust | 8w | pending |
| F-122 | E30.4 | Residency budget, prefetch and eviction policy | Rust | 8w | pending |
| F-311 | E4.16 | Linux native video backend for the folder viewer: H.264 and HEVC decoded through a hardware decode API behind the same native video ABI the VideoToolbox backend implements, under a licence the licence gate accepts, with its own equipped receipts on a Linux host | Rust | 3w | pending |
| F-328 | E17.21 | Upstream the target app's opt-in PET stack smoothing patch into Ocelli and verify playback and mask alignment | All | 1w | pending |
| F-329 | E19.19 | Audit and remediate known dependency vulnerabilities across Rust, npm and Python | Build | 2w | pending |
| F-330 | E19.20 | Replace Ocelli's direct dcmjs usage with Rust and WebAssembly DICOM document support | All | 6w | pending |

## What this sprint is

F-121 adjusts volume ray sampling with level of detail while preserving
opacity. F-122 sets the residency budget and governs prefetch and eviction.
F-311 adds H.264 and HEVC hardware decoding to the private folder viewer
on the Linux workstation used for S53.1. F-328 moves the target app's opt-in PET
smoothing into the Ocelli package. F-330 ports Ocelli's DICOM document
readers and writers to Rust/Wasm. F-329 audits and remediates the Rust, npm
and Python dependency graphs and verifies the final F-330 consumer graph.

## What is carried in

F-121 takes the F-120 handoff to pin the opacity reference step to
level 0's minimum spacing before drawing coarser levels. The verified
0.1.1 npm release includes the S53.1 cine and cache improvements.
F-328 takes the target app's separately tested PET smoothing patch.
F-329 prioritises the critical and high findings from the initial scans,
including Vite, cross-spawn, adm-zip and the RustSec serde_json reports.

## Dependency order

F-120, F-310, F-307, F-325 and F-327 are done. Review the shared native
video ABI and the shared GPU and ledger resources during sprint design.
Triage the dependency findings at the start so critical fixes enter the
first safe implementation wave.

## The defect class this sprint is exposed to

A coarser sampling step can change opacity, or eviction can remove a
brick still needed by an active view. Native video setup and refusal
must report the actual backend. PET prefetch and resident draws must
retain the same sampling choice and image-to-canvas mapping as a cold
draw. A dependency upgrade must reach the installed consumer graph
before its advisory can be closed.

## What done means

Keep volume opacity within the defined bounds across adjacent levels
of detail and keep residency within budget during sustained navigation.
Record equipped H.264 and HEVC receipts on the respective Linux and
Windows hosts. Compare PET playback and mask alignment with the patched
target using approved anonymised inputs and confirm CT, MR and RGB
follow their existing display paths. Rerun the dependency audits on the
updated locked graphs and report any remaining issue with its disposition.

## Carried forward from S54

- **F-312** moves to the Windows-only S54.1 by operator decision. It requires
  an equipped Windows host and will start from the shared native ABI that
  lands in S54.

## Execution host

Continue S54 on the equipped Linux workstation used for S53.1. Begin with
the tool and hardware checks in the handoff.
