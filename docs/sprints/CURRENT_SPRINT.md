# Current sprint, S72

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s72`
**Opened**: 2026-12-25
**Goal**: CRDT over viewport presentation state.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-154 | E37.1 | CRDT over viewport presentation state | Rust+TS | 12w | pending |

## What this sprint is

Synchronise viewport presentation state through the presentation deltas
exposed by the Rust viewport crate. Exercise the changed state through the
showcase viewer's existing Navigate, Image and Compare controls.

## What is carried in

S71 closed locally at tag `s71` with F-153 carried until F-152 delivers the
cross-target reproducibility harness. F-152 remains carried from S70, pending
the production server and desktop render routes.

## Dependency order

F-154 depends on F-050 presentation-state serialisation, which is done.

## The defect class this sprint is exposed to

Concurrent edits, duplicate delivery and different delivery orders can leave
participants with different presentation state for the same viewport. Applying
a received delta can also cause the viewer to send the same change back.

## What done means

Demonstrate that participants given the same presentation deltas converge and
that the showcase controls display the resulting viewport state. Keep session
transport and authentication outside the Rust viewport crate.
