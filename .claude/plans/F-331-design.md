# F-331, Showcase ribbon and contextual sidebar

**Status**: approved
**Epic ref**: E38.90
**Sprint**: S54.2
**Estimate**: 1w

## Normative source, transcribed

[HLD §24](../../docs/hld/21-worker-protocol.md)

> Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas.

[HLD §26](../../docs/hld/23-performance-rules.md)

> No allocation in the render loop.

## What the specification does not cover

The HLD defines worker ownership. Toolbar presentation, tab names,
icons, and grouping are interaction design. The operator approved this
Ocelli-only layout during the S54.2 run after reviewing the target app's
labelled sidebar on `feature/grayscale-default-fill`.

## Problem and scope

The folder viewer compresses unrelated buttons into one wrapping toolbar.
Rearrange the existing commands on the main thread. Preserve the command
owners, selectors, current tool state, and keyboard shortcuts.

| Ribbon tab | Icon | Controls |
|------------|------|----------|
| Navigate | Hand | Scroll, Pan, Zoom, Fit, 1:1, Reset, Full screen |
| Playback | Play | Play/Pause and FPS, with the frame scrubber and counter always visible below the image |
| Image | Sliders | Window/level, Region window, Invert, Rotate, Flip, Magnifier, Lens, and a shortcut to View for presets and the histogram |
| Compare | Split panes | Layout, Four Images, MPR preset, Link viewports, Reference Lines, Slice Intersection, Overlay Grid, Linked Cursor |
| Inspect | Document | One Headers entry, Pointer Cross and pixel probes, Key Image |

Keep series navigation at the left. Use Ocelli icons and spacing, legible
tab labels, and labels or accessible names for controls. Keep the ribbon
height stable across ordinary tab changes.

| Sidebar tab | Icon | Contents |
|-------------|------|----------|
| View | Eye | Window presets, histogram, orientation and overlay visibility, mouse and shortcut reference. Keep mode-specific controls where their viewport owns them |
| Annotations | Pen | Measurements, ROIs, contours, arrows, text, eraser, sculptor, mark properties, undo/redo and document actions |
| Segmentation | Overlapping circles | Existing segmentation overlays, editing, segment properties and export, with existing capability-dependent controls |

## Consumers, state, and recovery

The ribbon and sidebar reuse the current button and form nodes. Tab
selection changes which group is exposed and never changes the active
renderer tool. Opening a tab from a shortcut or keyboard interaction
leaves the appropriate group available without dispatching a second tool
command. The displayed image, camera and active cell remain stable
across tab changes. Keep remote and local command refusals, waveform
ownership, segmentation eligibility, and the link/layout popovers on
their current paths. Context that becomes unavailable exposes the
existing refusal and returns focus to a reachable control.

## Acceptance inventory

| ID | Trigger and expected result | Rejects |
|----|-----------------------------|---------|
| AC1 | Navigate, Playback, Image, Compare and Inspect reveal their named groups, with each original action present once and still enabled under its original conditions | Duplicate or orphaned tools and mislabeled icons |
| AC2 | Keyboard can traverse and select tabs, operate task controls and invoke existing shortcuts from another tab. Focus remains visible as panels open or hide | Hidden focus, unusable shortcut and automatic tool changes |
| AC3 | Change tabs during local stack viewing, cine, a linked layout, and a remote view. The presented frame, scale, camera and tool remain owned by the same viewport. The frame rail remains visible | A re-created canvas, accidental pan, paused playback, or stale active cell |
| AC4 | View opens the existing histogram and presets. Annotations draws and edits marks and loads documents. Segmentation uses original activation and refusal rules in the same local and remote modes | Parallel edit states, loss of controls or weakened eligibility |
| AC5 | Equipped workflow receipts exercise the actual routed controls. Run the complete sprint gate and reference comparison on the final tree | Forced visibility, direct command shortcuts used as substitutes for browser control access, or missing receipt coverage |

## Approach, boundary and verification

Implement in the folder viewer page and shared browser support. Use one
keyboard-accessible tab arrangement for the ribbon and one for the
sidebar. Update the standing browser commands to reveal the appropriate
tab through its visible control before using a moved button. Verify
focus, default tabs, mode refusals and image stability. Run the existing
browser suites serially. This layout has no Wasm, renderer arithmetic,
tier-specific output change or render-loop allocation. Tiers A, B and C
retain their existing viewer capabilities. Update the showcase user
guide and workflow inventory. The target application is a design reference.

## LLD impact

Update [feature availability](../../docs/lld/feature-availability.md) to
describe how the standing cases reach the ribbon and sidebar controls
under the existing capability rules.

## User-facing documentation impact

Update the root README and the folder viewer Use and More pages for
the new locations and keyboard navigation.
