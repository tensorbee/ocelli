# Current sprint, S63

**Milestone**: M16, Prompted segmentation and standards-native annotations.
**Branch**: `sprint/s63`
**Opened**: 2026-12-23
**Goal**: Zero-copy bridge from volume textures to model input, SNOMED CT and UCUM coded concept library.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-133 | E32.2 | Zero-copy bridge from volume textures to model input | Rust+TS | 8w | pending |
| F-140 | E34.2 | SNOMED CT and UCUM coded concept library | Rust | 6w | pending |

## What this sprint is

F-133 connects renderer volume textures to the WebGPU model input introduced
in S62. F-140 adds a shared library for SNOMED CT concepts and UCUM units used
by standards-native annotations.

## What is carried in

S62 closed at tag `s62` with F-132 and F-139 complete.

## Dependency order

F-133 depends on F-132, which is complete. F-140 depends on F-095, which is
complete. Both stories can start design independently.

## The defect class this sprint is exposed to

A tensor can have the expected shape and byte count while its axes are
transposed, its scalar values are transformed incorrectly, or its buffer
belongs to a previous renderer device. A coded measurement can serialize
successfully while carrying the wrong concept identifier, coding scheme, or
case-sensitive UCUM unit.

## What done means

Exercise the texture-to-tensor path on the renderer's WebGPU device. Check
independently known values from a volume that distinguishes its axes and
verify that preparation does not route voxels through CPU memory. For the
coded concept library, check the concept identifiers, scheme designators,
and UCUM spellings against the standards and verify that a measurement
consumer preserves them when it serializes a coded entry. Cover any
user-facing capability through the showcase viewer and update its
capability matrix and browser acceptance.
