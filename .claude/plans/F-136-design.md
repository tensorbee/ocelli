# F-136, Window Management API enumeration, placement and persistence

**Status**: approved
**Story**: E33.1, S67, TS, 8w, depends on F-102.
**Normative source**: [HLD section 33](../../docs/hld/26-differentiating-capabilities.md#33-multi-monitor).

## Normative source, transcribed

> The **Window Management API** enumerates displays and places viewport windows across them. The layout persists per user.
>
> Each window is its own render surface sharing one session. State synchronises through the same delta mechanism §37 uses.

Section 33 assigns display calibration to its separate trait and points out
that browsers cannot perform DICOM Part 14 greyscale calibration. F-137 owns
state deltas and F-138 owns the per-display probe.

## What the specification does not cover

The HLD leaves the layout controls, browser permission timing, popup
activation, display matching and persisted schema to the implementation.

## Problem and reproducer

Open Images, select Compare and look for a way to show the selected image
on another screen. The grid only arranges cells inside the current window.

## Scope, API and compatibility

Add Displays to Compare. Enumerate the screens after a deliberate click on
Detect displays. Choose a detected screen and open one additional Images
window there. Each window runs the existing viewer and starts with the
opener's displayed local stack frame. An empty viewer can open an empty
window. A remote owner, volume, tiled view, waveform or video has no
detachable stack frame in this slice and is refused with a status message.
The source remains open. Each secondary viewer has its own renderer and
native page lifetime. It can navigate the same local folder immediately
after loading. Later edits in either window are local to that window.

Save the currently managed screen placements in one versioned browser
profile entry. Restore each saved placement by a deliberate click on the
chosen screen, which spends only one browser popup activation. Re-check
the current topology when saving or restoring. Prior placements are usable
after a reload on the same origin and browser profile. Show an unavailable
status when Window Management is absent, permission is denied or the
browser blocks or overrides placement. No permissions prompt on startup.

## Consumer and provider map

Images Compare owns selection and status. A dedicated TypeScript module
owns ScreenDetails, popup handles, placement and profile storage. The page
adapter supplies the current local source and receives the one-time handoff.
The child opens the existing File references via its own readFolder and
native held-file route. Scope mounts through the real folder viewer.

## State transitions and invariants

Use ScreenDetailed work-area coordinates, including negative origins.
Listen to screenschange and the per-screen change event. For persistence
match the complete topology, including screen labels, primary, work areas
and device pixel ratios. Reject malformed, ambiguous or stale placements
and refuse when the live API is unavailable. Cap stored placement data.
Use status text for in-progress, denied, blocked, topology mismatch and
storage failures. Only a ready, checked popup on the target screen counts
toward a saved layout.

## Ownership, commit and recovery

An opener owns the saved layout controls and the initial handoff. Associate
a pending handoff with the actual same-origin child WindowProxy, consume it
once, and check the opener's generation before source reads. Use the
browser File objects and the selected file and frame in memory. Write
placement geometry and screen descriptors only to storage. No source
content, path, UIDs or session payload enter storage or the popup URL.
The child's reload runs its normal startup. Refreshing an opener allows
explicitly restoring saved placements. Permission or popup failure leaves
the opener's frame and previous saved layout intact.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong implementation rejected | Stage |
|----|-------------------------------|-------------|-------------------------------|-------|
| AC1 | Detect requires a click, reports denied or unsupported, retries on grant, enumerates both screens | Browser permissions and Compare controls | Prompt at startup or list that ignores permission | Standing browser |
| AC2 | Open on a non-primary screen gives a separate viewer with the selected local frame | Synthetic study and independent popup window bounds and canvas readback | Same-window routing, blank secondary, or first frame substitution | Standing browser and physical Chrome |
| AC3 | Save placements, reload, choose a saved target and restore | Actual popup, persisted schema and selected screen after reload | Memory-only persistence or geometry from the opener | Standing browser and physical Chrome |
| AC4 | Remove a display or change its work area, and refuse obsolete saved placement | Browser-managed virtual topology change | Restoring onto an ordinal that now points elsewhere | Standing browser |
| AC5 | Block popup or corrupt storage, then recover | Controlled browser refusal and visible status | Silent success or stale layout | Standing browser |
| AC6 | Closing the opener or child leaves the surviving viewer's owned files usable | Current-frame read followed by a navigation | Shared native cleanup releasing the other window's lease | Standing browser |

## Approach

Open the same-origin Images page with a fragment marker and a bounded
initial work-area rectangle. Use its opener synchronously for the initial
handoff. The selected local image is identified by File identity and frame
index, including instances with no series UID. Use browser-reported screen
bounds as the placement evidence and report the allowed failure modes.
Chrome's CDP permission and ScreenInfos interfaces provide independent
browser observations. Use headless virtual displays for standing coverage,
and a bounded isolated visible Chrome run for the connected displays.

## Dependencies, write ownership and resources

F-102 is done. Own the folder viewer's Compare code, web build and native
static route, browser workflow inventory, user help and delivery records.
Run serial with F-151 because both share verification and sprint ledgers.

## Verification and evidence reuse

Chrome 159.0.8154.113 saw two physical displays in extended mode. Repeat
through the actual candidate in an isolated, GPU-disabled Chrome profile.
The headless standing test measures virtual screens without claiming
physical monitor acceptance. Use the existing synthetic study. No new
corpus entries, unrelated workflow observations or tolerances.

## Boundary and tier

The window orchestration is independent of tiers A, B and C. Each window
runs existing viewer tier selection normally. The placement checks can
use CPU without claiming GPU coverage. No new Wasm export, pixel transfer,
render-loop allocation or unsafe.

## Tests

| Kind | Coverage |
|------|----------|
| Standing production browser | AC1 through AC6 against the native showcase viewer |
| Physical Chrome | AC2 and AC3 against two current displays, with permission granted in the disposable context |
| Regression | Existing viewer-browser and corpus profile |

## Parity surface covered

Appendix B does not define a display placement comparator. The workflow
catalogue records Ocelli evidence and an unverified reference for this route.

## Deviations

None. The per-display probe and continuous synchronization are F-138 and
F-137 respectively.

## LLD impact

Document ownership and browser restrictions in docs/lld/viewport.md.

## User-facing documentation impact

Update README, Images workflow catalogue in /more, and /use for the
new Compare surface and its coverage.

## Open questions

None. The connected Chrome host has been confirmed. The visible run with
product code still has to execute.
