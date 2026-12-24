# Current sprint, S68

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s68`
**Opened**: 2026-12-24
**Goal**: Synchronize viewer state across displays and report per-display capabilities.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-137 | E33.2 | Multi-window session state sync across displays | TS | 7w | pending |
| F-138 | E33.3 | Per-display calibration probe and DICOM Part 14 reporting | TS | 8w | pending |

## What this sprint is

Extend the viewer windows opened from Compare so they can share session
state across displays. Put the per-display capabilities and DICOM Part 14
report in Inspect.

## What is carried in

S67 closed at tag `s67` with F-136 and F-151 complete.
No stories carried forward.

## Dependency order

Both stories depend on F-136, which is complete. Neither depends on the other.

## The defect class this sprint is exposed to

A delayed update from a detached window can overwrite a newer session state
or feed the same change back to its source. A display change can leave Inspect
showing measurements for the previous monitor.

## What done means

Verify that a change reaches the intended viewer windows, that stale
updates cannot replace current state, and that closing and reopening a
window restores its place in the session. On extended displays, verify
that Inspect tracks the display hosting each window, identifies the
capabilities the browser can observe, and reports the limits of its
DICOM Part 14 assessment.
