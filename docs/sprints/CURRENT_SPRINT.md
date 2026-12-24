# Current sprint, S69

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s69`
**Opened**: 2026-12-24
**Goal**: Audit sources of variance in the rendering pipeline and pin the inputs that can be controlled.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-150 | E36.1 | Deterministic pipeline audit: pin every source of variance | Rust | 10w | pending |

## What this sprint is

Audit shader compilation, LUT rounding, texture filtering, driver behaviour
and the point at which render output is hashed. Record how each can affect
an attestation under HLD section 36.

## What is carried in

S68 closed locally at tag `s68` with F-137 and F-138 complete.
No stories carried forward.

## Dependency order

F-150 depends on F-037, which is complete.

## The defect class this sprint is exposed to

An implicit rounding or filtering rule can produce different pixels for the
same presentation. Hashing the composited canvas can also make the result
depend on the display's colour profile.

## What done means

Identify the rendering inputs that determine pipeline identity and verify
the controls for sources of variance that can be pinned. Record driver
behaviour as measured evidence within the scope of the audit. The
cross-target harness and divergence reporting follow in S70 and S71.
