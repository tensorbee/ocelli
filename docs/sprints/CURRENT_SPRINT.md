# Current sprint, S64

**Milestone**: M16, Prompted segmentation and standards-native annotations.
**Branch**: `sprint/s64`
**Opened**: 2026-12-23
**Goal**: Prompt surface: point, box, and 3D propagation, Bulk annotations tier for very large object counts.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-134 | E32.3 | Prompt surface: point, box, and 3D propagation | Rust+TS | 8w | pending |
| F-141 | E34.3 | Bulk annotations tier for very large object counts | Rust | 8w | pending |

## What this sprint is

F-134 connects point, box and through-volume propagation prompts to the browser
model path. Place prompt controls in Segmentation and keep the selected
annotation and its editing controls in Annotations. F-141 adds a bulk binary
representation for large annotation collections alongside the SR content tree.

## What is carried in

S63 closed at tag `s63` with F-133 and F-140 complete.

## Dependency order

F-134 depends on F-133, which is complete. F-141 depends on F-140, which is
complete. Both stories can start design independently.

## The defect class this sprint is exposed to

A prompt can look correct on screen while targeting the wrong voxel axis,
plane or volume revision. A bulk round trip can retain the object count
while swapping tracking identities, coordinate frames or the codes and
units attached to measurements.

## What done means

Exercise point and box input through Segmentation, including a 3D propagation
case with an independently known spatial result. Refuse stale prompt work after
the source changes. Exercise the bulk representation with a synthetic collection
large enough to use that tier and verify that identity, geometry and coded
meaning survive round trips. Cover any user-facing capability through the
showcase viewer and update its capability matrix and browser acceptance.
