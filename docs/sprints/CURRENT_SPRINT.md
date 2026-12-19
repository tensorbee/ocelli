# Current sprint, S54.2

**Milestones**: M23, stack cine performance follow-up. M21, showcase usability.
**Branch**: `sprint/s54.2`
**Opened**: 2026-12-19
**Goal**: Move the target app's opt-in PET smoothing into Ocelli verify playback and mask alignment, and organise the showcase tools.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-328 | E17.21 | Upstream the target app's opt-in PET stack smoothing patch into Ocelli and verify playback and mask alignment | All | 1w | in-progress |
| F-331 | E38.90 | Organise the Ocelli folder viewer tools into a ribbon and contextual sidebar tabs | TS | 1w | pending |

## What this sprint is

F-328 brings the target app's opt-in PET interpolation into the Core and
React stack APIs. F-331 gives the Ocelli folder viewer a ribbon and
contextual sidebar. Run both stories serially on the equipped Mac.

## What is carried in

The S54 close supplies the current stack renderer and package build.
S54.1 is deferred until an equipped Windows machine is ready. F-312
remains allocated to S54.1. F-311's remaining Linux HEVC qualification
stays outside S54.2.

## Dependency order

F-307, F-325 and F-262 are complete. Verify the existing target patch and the
baseline playback before changing the packaged stack path.

## The defect class this sprint is exposed to

A prefetched frame can change the sampler or raster scale of the visible
frame if modality is associated with a stack instead of a frame. Changing
raster resolution can also shift the CSS-pixel map used by masking and the
two panes in Assurance. In the showcase, tabbing must keep unavailable
tools unavailable and retain the selected tool, layout and keyboard shortcuts.

## What done means

Install the packed candidate in an isolated target app checkout and test
approved anonymised PET, CT and MR in the masking and two-pane Assurance
viewers. Verify cine presentation, fit, pan, zoom and mask alignment.
Exercise the showcase ribbon and sidebar with a pointer and keyboard.
Run the equipped sprint profile and reference comparison after feature
acceptance is complete.
