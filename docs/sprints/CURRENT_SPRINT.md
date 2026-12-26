# Current sprint, S75

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s75`
**Opened**: 2026-12-26
**Goal**: Transport, auth and session lifecycle.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-157 | E37.4 | Transport, auth and session lifecycle | Rust+TS | 11w | pending |

## What this sprint is

Add transport, authentication and session controls for optional remote
collaboration. Keep those controls near Participants and outside the
imaging core. Standalone viewing and embedding must work without a
collaboration account or session service. The server or service choice
belongs to the F-157 design.

## What is carried in

S74 closed at tag `s74` with F-156 complete. The linked local viewer
already has shared presentation, new-mark editing and ephemeral
presence. F-152 and F-153 remain deferred pending production render
targets and the cross-target harness.

## Dependency order

F-157 depends on F-154, the shared presentation replica, which is done.
F-155 shared annotations and F-156 presence are also complete.

## The defect class this sprint is exposed to

A connection from an expired or departed session can deliver a late edit
to the current room. A reconnect can also reuse an obsolete participant
or restore an old cursor. Session membership and message delivery must
use the same current room and connection identity.

## What done means

Exercise remote join, authorized updates, leave and reconnect from the
showcase viewer. Verify that updates from an expired session are refused,
and show that standalone viewing and embedding still work without
collaboration sign-in. Update the capability matrix and browser acceptance
for the remote workflow.
