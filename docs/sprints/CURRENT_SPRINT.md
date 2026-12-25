# Current sprint, S71

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s71`
**Opened**: 2026-12-25
**Goal**: Divergence measurement and reporting for attested rendering.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-153 | E36.4 | Divergence measurement and reporting | Rust | 6w | carried |

## What this sprint is

F-153 will measure and report divergence using matched browser, desktop and
server results from the F-152 reproducibility harness. The operator approved
holding F-153 until that harness is delivered.

## What is carried in

S70 closed locally at tag `s70` with F-152 carried until the production
server target F-169 and the native desktop render route scheduled with F-186
are available. F-152 keeps its original S70 allocation.

## Dependency order

F-153 depends on F-152, which remains pending in the backlog.

## Carried forward from S71

- **F-153** The operator approved deferral from S71 until F-152 delivers the production cross-target reproducibility harness.

## The defect class this sprint is exposed to

A report can understate divergence if it silently drops a missing target or
combines outputs from different inputs or presentations.

## What done means

Measure divergence across the three production targets on matched workloads
and publish the observed bound with its coverage.
