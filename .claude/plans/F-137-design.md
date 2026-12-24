# F-137, Multi-window session state sync

**Status**: approved
**Story**: E33.2, S68, TS, 7w, depends on F-136.

## Normative source, transcribed

[HLD §33](../../docs/hld/26-differentiating-capabilities.md#33-multi-monitor)
says each window has its own render surface, shares a session, and
synchronizes state through the delta mechanism in §37.
[HLD §37](../../docs/hld/26-differentiating-capabilities.md#37-live-multi-user-sessions)
places deltas and their application in the state layer and transport,
authentication and lifecycle outside the core. It calls for a CRDT over
presentation state and annotations, with ephemeral presence.

## What the specification does not cover

It leaves the local join transport, tie-breaking, controls and frame
identity to this layer. F-154 owns the general presentation CRDT, F-155
shared annotations, F-156 presence and F-157 remote session transport.

## Problem and reproducer

Open a second viewer through Compare and scroll the same local grayscale
stack in either window. F-136 opens the initial frame and each draw
thereafter has a separate viewport and no update transport.

## Scope, API and compatibility

Add an opt-in Compare link when opening a viewer window. Synchronize the
selected grayscale stack frame, effective scalar window and polarity
between joined viewports of the same opened folder. Each view keeps its
own camera, physical surface and native page token. An existing selection,
ordinary unlinked popup, local colour image, video, MPR, waveform and remote
route keep their normal behavior. A linked member can leave locally.
A new member opened through Compare takes the live state of a surviving
member's session. No layout, image bytes, file paths or UIDs are sent on
the transport or stored in browser persistence.

## Consumer and provider map

Compare opt-in and F-136's one-time release of the actual child WindowProxy
join a room. The Images adapter captures successful local stack
presentation and restores it through the existing stack draw path. A TS
session module owns an unlisted, random BroadcastChannel room and versioned
presentation deltas. Frame identity is the file ordinal in the identical
handoff array plus its zero-based frame index.

## State transitions and invariants

Join only after admitted placement and a successfully opened source.
Each publisher has an in-memory actor identity and monotonically increasing
clock. Order a delta by clock then actor for simultaneous events. Reject
malformed or older entries, and apply the same version at most once.
The receiving publication must not echo. A source change, unsupported cell
owner, or page exit retires the local binding. A sibling can continue or
reopen a detached reader after the original window exits.

## Ownership, commit and recovery

The handoff carries the room and last committed state privately. The source
lifetime controls publish and apply. A joining viewer has the seed state
and can catch up with newer peer deltas over the channel. Capture an
accepted stack draw and use its actual state. Stage incoming selection
and window as one normal stack paint, suppress rebroadcast of that paint,
and preserve user control after a failed apply. Unrelated same-origin
windows never learn the room.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong behavior rejected | Stage |
|----|-------------------------------|-------------|-------------------------|-------|
| AC1 | Link a real popup on a second display and navigate both ways | Chrome popup screen identity and distinct synthetic canvas pixels in both windows | One-way copy or stale canvas | Headless and visible Chrome |
| AC2 | Change the local effective window or polarity | Observed receiver follows the settled local paint | Frame advances while presentation is left behind | Browser |
| AC3 | Deliver equal, old and malformed deltas or concurrent updates | Protocol test observes exact accepted version and no echo | Out-of-order rollback or feedback | TS test |
| AC4 | Close, reopen or replace one reader's source | Linked selection restores from surviving reader and unrelated source is untouched | Persistent or incorrectly scoped channel | Browser |
| AC5 | Use an ordinary unlinked popup | The second window navigates independently | Silent linking of all windows | Browser |

## Approach

Keep the transport outside the Rust draw path, and use one ordered
presentation delta for the supported stack properties. Use the established
file handoff, synchronous source invalidation and normal preview rendering.

## Dependencies, write ownership and resources

F-136 is complete. Serial wave one, canonical worktree. Own the Images
adapter, display handoff, session module, browser evidence and docs.
F-138 is a separate serial wave because both edit the Images and help pages,
workflow catalogue and delivery ledgers.

## Verification and evidence reuse

Use the existing synthetic study in installed Chrome and pinned Chromium.
Use headless virtual topology for standing coverage and an isolated,
GPU-disabled visible run against the two physical Chrome displays
observed on this host. Test versions independently of elapsed time.

## Boundary and tier

This is a browser control and CPU preview workflow independent of renderer
tiers A, B and C. It adds no Wasm export, shared memory, render-loop pixel
transfer or unsafe code.

## Tests

Protocol tests cover ordering, invalid inputs and retirement. Use Chrome's
actual display and popup APIs and the normal synthetic viewer path to
exercise both-way synchronization, reopen and unlinked behavior.

## Parity surface covered

Appendix B specifies no paired multi-monitor comparator. Declare the
actual viewer workflow and its unverified reference status.

## Deviations

None.

## LLD impact

Describe the shared presentation state and ownership in docs/lld/viewport.md.

## User-facing documentation impact

Update README, Use and More with the Compare workflow and its coverage.

## Open questions

None. General cooperation and shared marks have separate allocated stories.
