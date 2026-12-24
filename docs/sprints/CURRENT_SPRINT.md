# Current sprint, S70

**Milestone**: M17, Multi-monitor, attestation and live sessions.
**Branch**: `sprint/s70`
**Opened**: 2026-12-24
**Goal**: Build a reproducibility harness for browser, desktop and server rendering.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-152 | E36.3 | Cross-target reproducibility harness: browser, desktop, server | Rust | 10w | carried |

## What this sprint is

Use the same source frame and presentation to exercise the production
render targets. Record the applied state, engine and pipeline identities,
and pre-display output for each target.

## What is carried in

S69 closed locally at tag `s69` with F-150 complete.
No stories carried forward.

## Dependency order

F-152 needs the F-169 headless wgpu server render target and the native
desktop render route scheduled with F-186. Both are pending. F-153,
originally allocated to S71, follows F-152.

## Carried forward from S70

- **F-152** The operator approved deferral until production server and desktop render routes are available. Schedule F-153 after F-152 is delivered.

## The defect class this sprint is exposed to

A harness can compare a stale frame or a browser canvas after display
compositing. It can also misattribute a native fallback to the server
target when there is no server render result.

## What done means

Exercise the declared production targets on the same inputs. Verify that
each result identifies its actual target and applied presentation, and
capture the pre-display output for the comparison. A missing target stays
visible as an unmet acquisition requirement.
