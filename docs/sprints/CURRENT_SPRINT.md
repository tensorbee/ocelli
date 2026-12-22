# Current sprint, S62

**Milestone**: M16, Prompted segmentation and standards-native annotations.
**Branch**: `sprint/s62`
**Opened**: 2026-12-22
**Goal**: ONNX Runtime Web on WebGPU with GPU-resident tensors, GSPS write.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-132 | E32.1 | ONNX Runtime Web on WebGPU with GPU-resident tensors | Rust+TS | 10w | pending |
| F-139 | E34.1 | GSPS write | Rust | 6w | pending |

## What this sprint is

F-132 establishes the ONNX Runtime Web WebGPU path for prompted segmentation
with a GPU-resident model input. F-139 adds Grayscale Softcopy Presentation
State writing. Place any viewer GSPS export in Annotations alongside the
related document actions.

## What is carried in

S61 closed at tag `s61` with F-130 complete.

## Dependency order

F-132 depends on F-125, which is complete. F-139 depends on F-094, which is
complete. Both stories can start design independently.

## The defect class this sprint is exposed to

A tensor can have the expected byte size while swapping axes or referring to
an obsolete GPU buffer. A GSPS export can parse successfully while referencing
the wrong source instance or applying display transforms in the wrong order.

## What done means

Exercise the WebGPU execution provider with a GPU-resident input and
independently known values that distinguish tensor axes. Verify the declared
behavior on the other tiers. Read back a written GSPS document with an
independent reader and verify source references and the represented presentation
state. If a viewer export is delivered, exercise it through Annotations and
update the capability matrix and browser workflow coverage.
