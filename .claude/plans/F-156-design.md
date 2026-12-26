# F-156, Presence in linked viewer windows

**Status**: approved
**Epic ref**: E37.3
**Sprint**: S74
**Estimate**: 10w

## Normative source, transcribed

[HLD §37](../../docs/hld/26-differentiating-capabilities.md#37-live-multi-user-sessions):

> **Presence is ephemeral and deliberately not in the CRDT** […] cursors, viewport follow and participant lists should not survive a reconnect or accumulate history.

> **Transport, authentication and session lifecycle sit outside the core.** ocelli-viewport exposes state deltas and applies them, and nothing more. Anything else couples the engine to a deployment model.

[HLD §16](../../docs/hld/13-core-types.md#16-core-types-coordinate-spaces) distinguishes viewport CSS pixels, patient space and voxel indices. The implementation reuses the existing stack transforms and shares image-space cursor points scoped to their acquired frame. It adds no coordinate conversion formula.

## What the specification does not cover

The HLD leaves follow behavior, participant identity, cursor visibility and
liveness timing to this story. S72 kept camera controls independent in
ordinary links. The operator chose the same independent camera behavior for explicit Follow in S74.
Use transient per-window labels and identifiers. Provide local participation
and visibility controls with the participant list in Compare. F-157 owns
remote session transport, authentication and connection lifecycle. Keep the
control placement usable alongside its future session controls.

## Problem and reproducer

Open two linked local grayscale stack windows from Compare. Their frame,
scalar window and polarity already merge. Neither window identifies viewers
currently present, shows the other viewer's pointer, or lets the reader
select a participant to follow independently of the room's merged state.

## Scope, API and compatibility

Use an in-memory browser presence channel keyed by the admitted F-154 room,
separate from both replicas. Join, heartbeat, leave and snapshot messages
carry a fresh participant ID per connection and a session-local ordering
counter. Keep one current record per live peer. Reject malformed records and
ordinals outside the admitted local source before painting or navigation.
Button state, roster and cursors are discarded on leave, expiry, source
replacement or reconnect. Preserve ordinary linked presentation and F-155
annotation opt-in. Cursor positions are sent only for the admitted painted
frame and rendered only against the matching painted frame in the receiving
window. Batch pointer updates outside the draw loop.

A Follow control selects one live peer and uses that peer's successfully
painted presentation. Suppress applying ordinary room-driven presentation
updates to the visible viewport while actively following a peer, while still
merging the room replica. Do not broadcast a received follow paint as a local
navigation. End follow on an explicit local navigation or the selected
participant leaving. Follow copies the frame, scalar window and polarity. Pan, zoom, rotation and flips stay local.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Compare participant and Follow controls | Browser presence adapter in the display bundle | F-154 admits the local source before presence subscribes | Live peer list and one selected follow target |
| Stack cursor overlay | Existing client-to-image and image-to-client transforms | Sender and receiver resolve the same file ordinal and acquired frame | Pointer appears at the corresponding image point despite independent viewport extents |
| Followed local stack viewport | Existing linked preview and paint path in page.html | Bind a follow request to peer, source and viewport generation | The chosen peer's accepted view appears without sending an edit back |

## State transitions and invariants

| Starting state | Input or event | State and output | Refusal or recovery |
|----------------|----------------|------------------|---------------------|
| No presence binding | Join an admitted local room and enable presence | Local ID issued and roster assembled from current snapshots | Unsupported source keeps controls unavailable |
| Active roster | Receive a newer cursor snapshot on an admitted frame | Replace the peer record and project its cursor if the displayed frame matches | Stale, duplicate and out-of-source messages have no effect |
| Presence enabled | Choose a peer to follow | Apply the peer's latest painted presentation and update for its later paints | A refused preview preserves the last good view and a subsequent valid update can apply |
| Following or seeing a peer | Leave, expiry, source change or local navigation | Cancel owned pending work and clear the relevant ephemeral state | A late message or paint cannot restore the old state |

## Ownership, commit and recovery

The room adapter owns in-memory peer records, liveness timers and the
channel. Page code owns the admitted file mapping and rendered overlays.
The frame commit remains the successful preview and paint through the
existing stack route. A follow request is invalidated by target, source or
viewport changes. A fresh join uses a fresh identity and starts with no
restored follow selection or cursor history. Repeated snapshots with the
same sequence do not replace a record or cause another preview.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage |
|----|-------------------------------|--------------------|------------------------------|----------------|
| AC1 | Join a local linked room and enable presence in three windows | Compare roster through actual Chromium popups | Self duplicates and peers outside the room | Feature |
| AC2 | Move a pointer, change frame and resize or rotate the recipient | Observe a cursor at its image point and clear it on the wrong frame or pointer exit | Screen coordinate mirroring and stale cursors | Feature |
| AC3 | Follow a selected participant while another participant changes the room presentation | Observe the selected peer's successful view paint and chosen camera behavior | Following the room winner or accidentally publishing received paints | Feature |
| AC4 | Leave, replace the source or delay a departed peer's update | Hold browser messages and observe roster, follow and cursor teardown | Ghost participant, cursor reappearance and stale following | Feature |
| AC5 | Refuse an incompatible source or interrupted preview, then send a valid update | Observe the last usable paint and successful recovery | Corrupt state after failed navigation | Feature |
| AC6 | Rejoin a room after leaving | Compare roster and control state in the real viewer | Presence or follow surviving reconnect through history or storage | Feature |

## Approach

Extend the existing local linked-window bundle and Compare controls. Reuse
source admission, painted-frame publication, stack pointer projection and
preview lifecycle. Keep presence out of Rust replicas and project cursors
with the recipient's own transforms. Reuse the existing painted presentation payload for Follow.

## Dependencies, write ownership and resources

F-154 is complete. The existing F-155 annotation path stays a separate
consumer of the same admitted room. The single-story wave runs serially
in the canonical worktree. Shared files include the linked display adapter,
viewer page, browser proof and sprint ledgers. Run equipped browser and GPU
checks serially.

## Verification and evidence reuse

Test ordering, expiry and disconnect with controlled time and use the actual
`examples/folder-viewer/tests/browser/displays.mjs` Chromium route for
roster, cursor and follow paint checks on its existing synthetic local stack.
Exercise the equipped Mac browser suite and the standard sprint comparator.
Add a capability leaf and update its exact standing receipt registration,
normalizer and receipt-count regression. Compare the build's JS and Wasm
sizes before and after. Appendix B has no multi-user presence comparator.
Verify the completed staged tree with all sprint gates and a clean independent
review.

## Boundary and tier

- wasm-bindgen: untouched.
- Pixels across the boundary: no.
- Render-loop allocation: none introduced.
- unsafe: none.
- Tier A (WebGPU): browser presence uses the existing stack route.
- Tier B (WebGL2): browser presence uses the existing stack route.
- Tier C (CPU): local stack preview is the equipped browser acceptance path.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Unit | Dense cursor updates, duplicates, reordered messages, expiry and reconnect | Presence adapter tests |
| Browser | Roster, cursor reprojection and Follow through real Compare windows | `displays.mjs` using the existing synthetic acquired stack |
| Receipt | Presence is acquired and proved through the actual local control | Display workflow catalogue and standing receipt |

## Parity surface covered

None. Prove the local showcase route directly.

## Deviations

None proposed.

## LLD impact

Update `docs/lld/viewport.md` for presence admission, teardown and visible state.

## User-facing documentation impact

Update README, Use, More, and changelog for Compare presence and Follow.

## Open questions

None. The operator chose presentation-only Follow and local camera controls.
