# Linux agent handoff for F-311

Implement F-311, the Linux native hardware H.264 and HEVC decoder for the
Ocelli folder viewer, on the same equipped Linux workstation used for S53.1
F-322/F-325. The S54 coordinator owns the canonical sprint branch and
consolidated verification. Windows F-312 is carried to Windows-only S54.1.

1. Start from the S54 planning tree imported through the
   [S54 Linux handoff](s54-linux-handoff.md). Use the feature workflow to
   create a separate worktree when assigned to a parallel wave. Preserve
   existing work on the Linux machine.
2. Read `AGENTS.md`, `CLAUDE.md`, `.claude/WORKFLOW.md`,
   `docs/sprints/CURRENT_SPRINT.md`, and
   `.claude/plans/F-311-design.md`. Load the DICOM and workflow skills. Check
   the pinned Rust and WASM target, Node, pinned uv and Playwright Chromium,
   Python, wasm-pack, cargo-deny, compiler, libva development/runtime
   libraries, GPU driver, DRM node access and approved stable Chrome. Install
   missing tooling using the documented Linux setup and verify
   `python3 scripts/corpus_check.py` before running corpus checks. The prior
   Linux Chrome receipt used 159.0.8154.107. Report any version discrepancy.
3. Probe the actual DRM render node and VA-API driver before implementing.
   Record the GPU, driver, node access and H.264 plus HEVC Main VLD profiles,
   then show actual hardware decode of both codecs. Include reordered output
   and a backward seek so the probe tests frame identity and decoder lifetime.
   A profile advertised by the driver or a working WebGPU session is
   insufficient. Use approved anonymised corpus inputs for study evidence.
   Keep patient data and local corpus paths out of the handoff and logs.
4. Use the approved direct VA-API design. Keep the existing private decoder
   ABI if qualified. The operator allows an internal submit/receive change
   only when the hardware probe demonstrates the need for delayed or
   reordered output. Preserve exact presentation identity, charged surface
   lifetimes, named refusals and the last committed frame. If the shared
   native path changes, flag VideoToolbox regression verification for the
   coordinator. Do not add a shipped software H.264 or HEVC decoder.
5. Implement the story through the normal feature workflow. Collect semantic
   RED/GREEN and mutation evidence, licence and focused checks, then obtain
   the four equipped Linux native Scrubber receipts for H.264 MP4/TS and
   HEVC Main MP4/TS. Verify registration, capability output and executable
   digest. Record exact commands, outcomes and unresolved acceptance rows.
   Keep the existing portable route and test driver-absent behavior. If
   hardware or driver qualification fails, return the failing codec/profile
   and the exact external constraint with the next discriminating test.
6. Send back the reviewed F-311 feature commit or bundle, the commit/tree
   identity, acceptance notes and available receipts. Coordinate shared
   viewer/build/licence changes with the S54 coordinator, who is handling
   F-329. Leave the S54 branch push, sprint-wide gate and closure to the
   coordinator. This assignment does not start Windows work or publish npm.
