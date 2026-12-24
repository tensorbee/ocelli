# F-138, Per-display capability and DICOM Part 14 reporting

**Status**: approved
**Story**: E33.3, S68, TS, 8w, depends on F-136.

## Normative source, transcribed

[HLD §33](../../docs/hld/26-differentiating-capabilities.md#33-multi-monitor)
permits browser reporting of pixel ratio, colour depth and extension state.
It assigns physical greyscale calibration to the desktop target.
[DICOM PS3.14 §D.1.1](https://dicom.nema.org/medical/dicom/current/output/html/part14.html)
describes measuring the display system's luminance response.

## What the specification does not cover

It leaves the Inspect controls, permission timing, per-window attribution
and missing-field UI to the browser layer.

## Problem and reproducer

Move an Images window from one physical display to another. S67 can use
screen geometry to place the viewer, but Inspect has no per-window display
record or Part 14 assessment status.

## Scope, API and compatibility

Add Inspect Display capabilities. Use a deliberate click to request the
Window Management permission. Report the hosting display's browser label,
CSS-pixel width and height, device pixel ratio, browser-reported colour
depth and extended-display state. Report Part 14 as unassessed and explain
that luminance measurements require an external instrument. Omit inferred
compliance, luminance, calibration curves, monitor profiles and persistence.
No permission request at startup. Unsupported or denied APIs get named
status and no stale values.

## Consumer and provider map

Inspect opens a per-page probe. ScreenDetails supplies currentScreen and
the screen events. The F-136 monitor service provides the shared browser
types. The reporting module writes the current DOM values only.

## State transitions and invariants

Read the window's own currentScreen on discovery, currentscreenchange
and topology change. Rebind the concrete screen change listener whenever
the current screen changes. A revoked permission or page exit retires
the report and invalidates any pending asynchronous discovery.

## Ownership, commit and recovery

Each window owns its own in-memory report. A denied or stale promise
cannot populate a report after close or revocation. Retry is a fresh
permission request on click. Report browser-supplied units and values,
displaying unavailable for fields outside the admitted numeric domain.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong behavior rejected | Stage |
|----|-------------------------------|-------------|-------------------------|-------|
| AC1 | Probe a reader on each connected display | Inspect fields independently compared to Chrome's screens | Primary or opener reused as every answer | Headless and visible Chrome |
| AC2 | Move a viewer and change display properties | Same Inspect report follows current display and property updates | Cached first screen or stale event listener | Browser |
| AC3 | Deny, retry, revoke or remove API support | Named UI state and values cleared when unavailable | Old values masquerade as current measurements | Browser |
| AC4 | Inspect displays with differing properties | Part 14 stays unassessed with stated luminance limit | Inferred compliance from ratio or colour depth | Browser |

## Approach

Use ScreenDetails' current screen and listeners rather than inferring
display identity from CSS bounds. Compare tests against CDP screen facts.
Use the known physical Mac with two extended displays for the focused
visible Chrome check and virtual topology for deterministic standing tests.

## Dependencies, write ownership and resources

F-136 is complete. Serial wave two in the canonical worktree. Own Inspect,
the report module, viewer/browser evidence, help and delivery records.
No product dependency on F-137.

## Verification and evidence reuse

Use actual installed Chrome with a disposable profile, two physical
displays and GPU disabled for the visible check. Use pinned Chromium and
virtual displays in the standing gate. No luminance measurement is an
acceptance requirement for the browser probe.

## Boundary and tier

The browser reports display metadata independently of tiers A, B and C.
It adds no image or Wasm boundary, diagnostic calibration or render work.

## Tests

Browser cases cover the physical and virtual layouts, current display
movement, property changes, unsupported and denied permission, retry and
revocation.

## Parity surface covered

Appendix B defines no paired calibration comparator. Declare the viewer
workflow and unverified reference status.

## Deviations

None.

## LLD impact

Document the per-window capabilities report in docs/lld/viewport.md.

## User-facing documentation impact

Explain opening Inspect, the browser properties and Part 14 status in
README, Use and More.

## Open questions

None. Both physical displays were confirmed in visible Chrome.
