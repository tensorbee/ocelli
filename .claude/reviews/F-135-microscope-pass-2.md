# F-135 microscope review, pass 2

**Reviewed**: staged tree 492b8c01634c9a16b358285460e37612dfb568bb, based on design commit 839d654841981361c2102f246a5df2bb5f49e3ba.
**Author / reviewer**: Codex root implementation / independent Codex reviewer f135_review.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

D1 (AC1 and AC2) replayed the three independent source and mask
compositions from pass 1 through staged source metadata and export
functions, linked to a freshly built production ocelli-dicom writer. The
probe compared common source references, per-frame spatial references,
compressed-source metadata and packed mask values with independently
selected synthetic source UIDs and alpha occupancy.

D2 (AC4 and AC5) compared the actual default and explicit-registration
construct requests with S65, then replayed the current native admission
test. It requires both previously held and new volumes to stay admitted
at a budget where optional prompt evidence must yield. Existing capture
evidence for the held volume must survive.

S1 verified that the browser fixture reads the workspace version from
Cargo.toml and that the production Wasm crate inherits that version.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| cargo build -p ocelli-dicom, rustc and scratch composition probe | Staged source metadata and export functions with a fixed synthetic readback and production DICOM writer | Executed now | 0, generated three Part 10 objects |
| pydicom loss and reference checks | Synthetic sources 2.25.7561 and 2.25.7562, with 01 and ISO_10918_1 only on the second source | Executed now | 0, all three objects retain both input UIDs, 01, ratio 2.0 and method. Per-frame spatial UIDs and binary pixels are limited to emitted masks |
| node construct-probe.mjs | Actual S65 and staged local volumeConstructCell bodies | Executed now | 0, identical requests both with and without explicit registration source records |
| bin/ocelli.sh test ocelli-wasm --no-default-features --features volume-worker --lib ordinary_volume_admission_reclaims_prompt_export_before_held_capture_metadata | Restored staged code and existing synthetic resident volumes | Executed now | 0, one selected test passed |
| Targeted residency and reference mutations | Author's isolated mutation logs for the equivalent focused cases | Prior implementation receipt | Both fail with the intended residency or reference assertion |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

D1 is closed. Both common source instance references survive even when
only the lossless seed has a mask. Geometry and Part 10 pixel packing
continue to address only the emitted frames. The propagated case with
foreground on both slices remains a positive control. Staged native
unprompted export keeps constituent-specific common references.

D2 is closed. Plain MPR no longer forces required segmentation source
records. Prompted export uses a separately accounted optional collection,
with capture provision before allocation and reclaim before resident
volume eviction. The native pressure replay retained held capture
metadata and both volumes under the same limit.

S1 is closed. The browser assertion reads the source of the inherited
Wasm crate version rather than a release literal.

## Limitations and handoff

The scratch exporter probe substitutes a fixed buffer for GPU readback
and a fixed held-residency callback. The native memory check establishes
the constructor and reclaim decision, not browser canvas acceptance.
The sprint owner is running physical-adapter browser acceptance and
exact-tree gates. No GPU or browser was launched by this reviewer.
