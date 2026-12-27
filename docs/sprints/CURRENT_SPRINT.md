# Current sprint, S82.1

**Milestone**: M24, Local render validation follow-up.
**Branch**: `sprint/s82.1`
**Opened**: 2026-12-27
**Goal**: Make local stack discrepancies diagnosable and prepare a repeatable reference comparison across machines.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-334 | E2.10 | Diagnose CPU and GPU stack differences by image region | Test | 1w | pending |
| F-335 | E2.11 | Prepare the cross-machine reference determinism comparison | Test | 1w | pending |

## What this sprint is

Run the existing CPU and physical GPU stack paths on this Mac, account for
which views they can compare, and locate differences within the image or
letterbox. Build the instrument for pairing complete reference runs and prove
its refusal and measurement paths locally.

## What is carried in

S82 closed at tag `s82` with F-149 complete. F-X003 retains its remaining
tier agreement and representative GPU-less timing work. F-X011 retains the
second physical host experiment and publication. F-223 needs the approved
migration corpus and operator publication. F-152 and F-153 remain deferred.
F-311 needs real Linux hardware-video playback. Docker Desktop on this Mac
does not expose the required Linux render device.

## Dependency order

Both stories use existing oracle infrastructure and run serially because
they share the comparison tools and the local verification resources.

## What done means

Produce and compare both bounded stack runs on this Mac. Capture a complete
two-pass Chromium reference with its environment and verify that the
reference comparator refuses a repeat of this machine and measures
comparable synthetic runs. Pass the equipped sprint gates.
