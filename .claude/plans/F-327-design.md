# F-327, Publish the stack playback patch

**Status**: approved
**Epic ref**: E19.18
**Sprint**: S53.1
**Estimate**: 1w

## Normative source, transcribed

[HLD §1](../../docs/hld/01-purpose-and-scope.md)

> published packages use the @ocelli npm scope.

[HLD §27.2 R6](../../docs/hld/24-agent-code-standards.md)

> Provenance trailer on every commit

[HLD decision D14](../../docs/hld/11-decision-log.md)

> Attestation claims measured divergence

## What the specification does not cover

The patch sequence, immutable version identity, and publication checks
are set by [Release policy](../../docs/RELEASE.md). The operator requested
the patch publication before closing S53.1 on 2026-12-17. The release
workflow requires the separate final approval on the verified candidate.

## Problem and scope

The workspace and npm currently identify 0.1.0. The final S53.1
implementation at `2678d310` has the Linux cine improvements and resident
mask and VOI LUT fixes. Advance the Rust workspace and the three published
npm packages to 0.1.1. Align the package dependencies, lockfiles and
runtime version. Update the consumer installation examples and write
the release notes from the recorded Linux trials and comparator scope.
The first equipped run found interference in the existing clone-counter
test. Isolate its process-wide count from concurrent tests while retaining
its before-and-after assertions and the normal parallel workspace suite.
Use the live workspace version in the package guard's synthetic tarballs.
Wait for the expected canvas presentation in the slab test with the
existing fingerprint polling helpers and exact pixel comparison.

## Consumers and boundaries

| Consumer | Provider | Observable contract |
|----------|----------|---------------------|
| Browser applications | npm wasm, core, React | The three manifests, dependent package versions and runtime version agree |
| Folder viewer readers and library integrators | README, Use book and changelog | Version examples agree and benchmark claims name their workload and platform |
| Release operator | Equipped gates, comparison, verify ledger and cold WASM pack | The source SHA, release notes and verified tarballs identify one candidate |

This change affects package version metadata, with the same measured
capabilities and limitations across tier A WebGPU, tier B WebGL2 and
tier C CPU. No additional parity row, boundary command, allocation or
pixel arithmetic is introduced.

## State, identity and recovery

The workspace and packages identify the staged candidate before
approval. The release workflow publishes the exact reviewed SHA and its
verified tarballs after the final go, then verifies the registry and
GitHub results. A version or tag collision refuses preflight. After a
partial publish, use the release recovery procedure and retain the tag.
After all three publishes are confirmed, record completion and run
sprint closure checks.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Control | Evidence owner |
|----|-------------------------------|---------|----------------|
| AC1 | Install and build from both lockfiles. The module and shell report 0.1.1 and the package dependency graph resolves the same version | Rust locked metadata, npm ci, test and package gate | Implementer and reviewer |
| AC2 | Read the rendered release notes and install examples | Compare the Linux measurements, comparator scope and current limitations to the tracked evidence and validate the changelog | Independent reviewer |
| AC3 | Prepare the clean candidate using the release workflow | All equipped gates, judged comparison, strict guide census and redistribution checks, cold WASM identity, package contents and absent version and tag | Release operator |
| AC4 | Publish after separate final approval, then verify registry and GitHub | Three registry integrity results and release SHA and body checks. Release evidence and completion precede sprint closure | Release operator |

## Dependencies and verification

F-308 established npm publication. F-323, F-324 and F-325 supply the
completed fixes and measurements. Reuse the existing release checks
against the final staged candidate. Prior Linux evidence establishes the
recorded performance on its measured source and host. Release verification
must name the new source tree and the host used.

## Tests

| Category | What it proves | Command |
|----------|----------------|---------|
| Version and artifact identity | Runtime and package versions agree, and the lockfiles still resolve | `cargo metadata --locked`, `npm ci`, package and WASM gates |
| Clone counter | Concurrent tests cannot affect the count, and a clone during the measured draw still fails | Run the parallel WASM library suite and inject a deliberate clone in an isolated regression check |
| Release oracle | The candidate preserves the judged display results | Equipped `gate --all`, then `compare produce` and `compare gate` |
| Distribution | Verified release notes and package contents identify the candidate | Release-notes check, strict guide census, cold `release_wasm.py HEAD` and npm manifest checks |

## Deviations and documentation

D-04 and D-38 apply to equipped verification, D-37 to npm publication,
and D-40 and D-41 to the CPU raster behavior described in the notes.
No new deviation is required. Update the changelog, README and Use
book. Record the published package digests and GitHub release in AS_BUILT
after publication.
