# F-335, Prepare the cross-machine reference determinism comparison

**Status**: approved
**Epic ref**: E2.11
**Sprint**: S82.1
**Estimate**: 1w

## Normative source, transcribed

From HLD `11-decision-log.md`:

> | D14 | Attestation claims measured divergence | Claim bit-exact reproducibility | Honest, publishable, and actually achievable |

From HLD section 25.1 in `22-testing-and-tolerance.md`:

> Write it down once and hold it. Tuning tolerance per failure is how a suite stops meaning anything.

## Problem and reproducer

The complete reference run writes environment diagnostics and an in-process
comparison of two passes. On the S82 merge, copying a run to another directory
does not create a second experiment, yet there is no instrument that checks
this or measures a pair of genuinely comparable runs.

## Scope, API and compatibility

Reuse the recorded Playwright package version and record the observed
browser build for each page. Allow an explicit alternate Chromium
executable only for a new output under an existing parent. Preserve the pinned reference
packages and run fault checks with the same executable. Use the host OS, release,
architecture and Node version, package pins, both page environments with
user agents, renderer, software rasterizer, backend, DPR and capabilities to
derive a versioned SHA-256 fingerprint in the comparator. Exclude hostname,
local paths and timing from the fingerprint. Keep legacy run loading and all existing gate rules. The new command
requires a reference capture format marker. The runner hashes the same
bytes it parses and serves a private reference page build for each run. Do not propagate that marker
into rewritten candidate or subset records.

Add `bin/ocelli.sh compare reference-determinism --reference RUN_A
--candidate RUN_B`. These options locate two reference runs. Their order
does not affect the report. Both runs must have recorded full coverage,
two or more matching passes, nonempty equal input digests, matching package
pins, declaration sets and frame layouts. Require distinct nonempty recorded
hostnames and a different observed Chromium build. This screens repeats,
and the operator must supply the independent physical-host provenance.
Require a SwiftShader WebGL2 environment for both pages. Use normal verified
frame readback and existing paired statistics. Report source fingerprints
and aggregate byte-equal / differing view counts and absolute channel
statistics, under a descriptive schema. No tolerance verdict, raw pixels,
row identifiers, hostnames or output paths in the report. No publication of
an observed physical-host bound in this sprint. F-X011 owns that and any
remaining per-class and geometry measurement.

## Consumer and provider map

The reference runner owns browser and package observations from the same
Playwright session as the render. Existing comparison commands keep their
input and output contracts. The new command owns symmetric compatibility
checks and comparison of two complete run bundles. The existing Rust
loader and frame statistics own digest validation and code difference
measurement.

## State transitions and invariants

A successful measurement has an equal declared input and view inventory and
each raw file verified. Refuse partial or injected runs, identical host or
browser build, unmeasured determinism, incomplete evidence, or any
incompatible layout before outputting a report. Reads are side-effect free.
Changing hostname alone changes neither fingerprint nor pixel statistics.

## Acceptance and tests

| AC | Observation | Evidence |
|----|-------------|----------|
| AC1 | A complete pinned Chromium oracle run captures the observed version and renderer for stack and volume | Mac actual browser |
| AC2 | A copy of that run is refused as the same host and no report is printed | Mac CLI |
| AC3 | Synthetic valid complete bundles show byte-equal and changed RGBA frames and symmetric aggregate results | Rust CLI fixtures with controlled mutations |
| AC4 | Reject partial, unmatched passes, equal build, mismatching digests or declaration sets, and invalid frames | Rust tests |
| AC5 | Changing only hostname leaves the fingerprint stable, while changing a causal environment field changes it | Rust tests |

## Boundary, tiers, parity and deviations

Host tooling only. The reference uses WebGL2 through SwiftShader.
Ocelli's native CPU, WebGL and WebGPU tier resolution is unchanged. No Wasm
change, render-loop allocations, new unsafe, parity claim or deviation.

## LLD impact and write set

The reference runner, comparator binary and colocated module, candidate
bundle writers, their tests,
`docs/lld/oracle.md`, `docs/lld/comparator.md`, the refusal catalogue and its
generated runbook and budget, and shared sprint records.

## User-facing documentation impact

No change. The command and capture flags belong to the developer oracle
and comparator guides. They have no viewer or package consumer.

## Open questions

None for the instrument. The operator currently has one physical machine
available. F-X011 owns obtaining the external run and publishing only its
observed scope.
