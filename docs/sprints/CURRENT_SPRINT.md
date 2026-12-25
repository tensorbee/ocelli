# Current sprint, S74

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s74`
**Opened**: 2026-12-25
**Goal**: Presence: cursors, viewport follow, participant list.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-156 | E37.3 | Presence: cursors, viewport follow, participant list | Rust+TS | 10w | pending |

## What this sprint is

Show who is in a linked viewer session, show their cursors, and let a
viewer choose whether to follow a participant's viewport. Keep participant
and follow controls together. Coordinate their placement with the S75
session controls.

## What is carried in

S73 closed at tag `s73` with F-155 complete. The earlier attestation
stories F-152 and F-153 remain deferred pending production render targets
and the cross-target harness.

## Dependency order

F-156 depends on F-154, the shared viewport presentation replica, which is
done.

## The defect class this sprint is exposed to

A delayed presence update can restore a cursor after its participant
leaves. A follow target that has left or changed source can send the
viewer to an unrelated frame.

## What done means

Exercise the participant list, shared cursors, and following through real
linked viewer windows. Verify that the controls and overlays reflect a
participant leaving or changing source. Update the showcase capability
matrix and browser acceptance for the delivered workflow.
