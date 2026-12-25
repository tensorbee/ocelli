# Current sprint, S73

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s73`
**Opened**: 2026-12-25
**Goal**: Shared annotation editing with conflict resolution.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-155 | E37.2 | Shared annotation editing with conflict resolution | Rust+TS | 14w | pending |

## What this sprint is

Synchronise shared annotation edits and resolve concurrent changes. Exercise
editing and conflict resolution through Annotations in the showcase viewer.

## What is carried in

S72 closed locally at tag `s72` with F-154 complete. The earlier attestation
stories F-152 and F-153 remain deferred pending production render targets
and the cross-target harness.

## Dependency order

F-155 depends on F-154, the shared viewport presentation replica, which is done.

## The defect class this sprint is exposed to

A delayed update can resurrect an annotation after a peer removes it. Concurrent
edits can also resolve differently in separate windows if ordering depends on
which edit reaches each window first.

## What done means

Show that peers converge after concurrent edits and that the Annotations
controls and overlays reflect the resolved state. Verify the behavior through
the showcase workflow, including duplicate and out-of-order delivery.
