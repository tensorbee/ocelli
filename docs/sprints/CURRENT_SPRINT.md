# Current sprint, S67

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s67`
**Opened**: 2026-12-24
**Goal**: Display enumeration, placement and persistence, and render attestation.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-136 | E33.1 | Window Management API: enumeration, placement, persistence | TS | 8w | pending |
| F-151 | E36.2 | Render attestation: presentation state plus output hash | Rust | 8w | pending |

## What this sprint is

Use Compare to discover displays, place viewer windows and restore layouts.
Record the presentation state and output hash for render attestation.
If the viewer exposes attestation details, place them in Inspect.

## What is carried in

S66 closed at tag `s66` with F-135 complete, closing milestone M16.
No stories carried forward.

## Dependency order

F-136 depends on F-102 and F-151 depends on F-015. Both dependencies
are complete.

## The defect class this sprint is exposed to

A saved window position can point to the wrong display after the display
layout changes. An attestation can identify a previous frame if it reads
the displayed output and presentation state from different renders.

## What done means

Exercise display permission, enumeration, placement and layout restoration
through Compare. The operator reports a second display in extended mode.
Confirm that Chrome sees both displays before the visible cross-display
checks. Verify that render attestation records the presentation state
and output for the same rendered frame.
