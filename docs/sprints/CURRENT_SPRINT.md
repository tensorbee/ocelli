# Current sprint, S79

**Milestone**: M18, Whole-slide imaging and the unified scene graph.
**Branch**: `sprint/s79`
**Opened**: 2026-12-26
**Goal**: Additive multi-channel blending for immunofluorescence.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-146 | E35.4 | Additive multi-channel blending for immunofluorescence | Rust | 10w | pending |

## What this sprint is

Use slide optical paths as channels in an additive immunofluorescence
display. Open the channel display from Image and place active-channel
selection and blend settings in View.

## What is carried in

S78 closed at tag `s78` with F-145 complete. Whole-slide display
converts compatible optical-path ICC profiles to sRGB before caching
tiles. The native and Wasm stack paths share the ICC transform.
F-152 and F-153 remain deferred.

## Dependency order

F-146 depends on F-145, which is done. F-147 follows in S80.

## The defect class this sprint is exposed to

Channels can be associated with the wrong optical path or combined at
different slide locations. The composite may still resemble the tissue
while showing the wrong signal. Adding display-encoded bytes or
quantizing channels before composition can distort overlap colours.

## What done means

In the Folder viewer, open a compatible multi-channel slide and verify
the displayed contribution from each selected optical path. Use a
synthetic slide with known overlap to verify the combined colours.
Exercise channel selection across zoom and pan, and verify that a
missing channel tile does not borrow pixels from another channel.
