# Current sprint, S56

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s56`
**Opened**: 2026-12-20
**Goal**: Add compute dispatch and buffer pools that share the renderer's GPU device.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-125 | E31.1 | ocelli-compute: dispatch, buffer pools, device sharing with the renderer | Rust | 10w | pending |

## What this sprint is

F-125 builds on the existing `ocelli-compute` crate and its shared-device
contract. It establishes how work is dispatched and how buffers are
acquired, reused and released.

## What is carried in

S55 closed at tag `s55` and completed M14, Out-of-core volume streaming.
Its four stories are done.

## Dependency order

F-125 depends on F-008, the compute crate skeleton and device-sharing
contract. F-008 is complete.

## The defect class this sprint is exposed to

A pooled buffer can be reused before its previous GPU work completes, or
kept after the shared device is replaced. Verify ownership across dispatch,
reuse and device recovery so stale work cannot publish into a later job.

## What done means

F-125 exercises compute dispatch and buffer reuse with the renderer's
device. Verify the declared behavior on each tier and cover pending work
and pooled resources through device recovery.
