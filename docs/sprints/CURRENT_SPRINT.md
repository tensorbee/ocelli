# Current sprint, S66

**Milestone**: M16, Prompted segmentation and standards-native annotations.
**Branch**: `sprint/s66`
**Opened**: 2026-12-23
**Goal**: Result to DICOM SEG with model and prompt provenance.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-135 | E32.4 | Result to DICOM SEG with model and prompt provenance | Rust+TS | 6w | pending |

## What this sprint is

Export the applied prompted segmentation from the Folder viewer's
Segmentation workflow as DICOM SEG. Include the model identity and version,
the prompt that produced the result, and the operator. Keep the inference
and export workflow local to the browser.

## What is carried in

S65 closed at tag `s65` with F-142 complete. No stories carried forward.

## Dependency order

F-135 depends on F-142, which is complete.

## The defect class this sprint is exposed to

A valid SEG can contain the wrong mask or attach a previous prompt's
provenance after the selected series, segmentation or prompt changes.
Frame references must identify the source slices used by the exported mask.

## What done means

From Segmentation, apply a prompted result and export a DICOM SEG with
correct source references, mask and provenance. Exercise the viewer
workflow with synthetic inputs, including a changed selection or prompt.
Update the capability matrix with the observed browser behavior.
