# F-157, Remote collaboration transport, authentication and session lifecycle

**Status**: approved
**Epic ref**: E37.4
**Sprint**: S75
**Estimate**: 11w

## Normative source, transcribed

[HLD §37](../../docs/hld/26-differentiating-capabilities.md#37-live-multi-user-sessions):

> A **CRDT over the presentation-state struct and the annotation set**. Both are already serialisable structs on the Rust side (§17.4), so this is a sync layer over data that exists rather than a new subsystem.

> **Presence is ephemeral and deliberately not in the CRDT** […] cursors, viewport follow and participant lists should not survive a reconnect or accumulate history.

> **Transport, authentication and session lifecycle sit outside the core.** ocelli-viewport exposes state deltas and applies them, and nothing more. Anything else couples the engine to a deployment model.

The operator requires standalone viewing and embedding to work without
collaboration sign-in or an available session service.

## What the specification does not cover

The HLD leaves service ownership, identity provider, room access policy,
deployment, and source admission to the host. The local Folder viewer
and example server bind to loopback and handle source image operations.
They do not provide an authenticated public collaboration service.
An opt-in session service needs its own configured origin and bounded
lifetime. The operator chose a self-hosted relay with expiring room invitations.

## Problem and reproducer

Open the same local grayscale stack in independent browser contexts,
then look under Compare. The current linked-window workflow depends on a
direct popup handoff and browser-local channels. Independent viewers
cannot open a remote room, prove membership, exchange edits, or recover
from a disconnected session. Standalone users should still open the same
stack and use their local controls when collaboration is disabled.

## Scope, API and compatibility

Offer remote session controls alongside Compare Participants. An operator
configures the session endpoint explicitly. The viewer opens a
collaboration connection only after the reader chooses to create or join
a room. Keep the standalone and local-linked workflows available with no
endpoint configured. Hold credentials out of screenshots, logs, browser
persistent storage and URL query strings.

Reuse the F-154 presentation and F-155 annotation codecs and keep the
F-156 cursor and follow state ephemeral. Preserve opt-in for sharing
new annotations, private document history, and independent camera
controls. Each participant opens their authorized source separately.
Before attaching a peer, verify compatible source identity and canonical
frame mapping so a room with a mismatched stack cannot change the view.
The relay carries collaboration metadata and explicitly shared marks.
It has no image transfer or archive route.

The host service validates the active participant, room and connection
on join and on accepted updates. Bound room lifetime, message sizes and
per-room queues, and expire transient presence on leave or failure.
A reconnect acquires fresh membership and a fresh presence identity.
A live member can supply the current shared presentation and marks
without replaying cursor or Follow history. No durable room storage,
public deployment or product-specific sign-in screen is assumed.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Standalone and embedded viewer | Existing stack and widget entry points | Collaboration endpoint optional | View and local annotation controls work without sign-in or network contact with a room service |
| Compare remote Create, Join and Leave | Configured host session service | Explicit consent and the selected authentication path | Active membership and visible room status |
| Incoming and outgoing messages | Browser transport adapter outside imaging modules | Current room, membership, source and protocol bounds | Valid metadata reaches the existing reducers and overlay |
| Reconnect and expiry | Service lifetime plus browser source generation | Previous member and source identities are retired | Resume current shared edits with fresh ephemeral state |

## State transitions and invariants

| Starting state | Input | Result | Refusal or recovery |
|----------------|-------|--------|---------------------|
| Standalone | No service, service unavailable or no join action | Ordinary reading continues | Explain a failed explicit join without changing the source or painted view |
| Ready to join | Compatible source and valid participant credential | Create a current room membership and attach the transport | Invalid or expired credentials and mismatched sources leave the viewer local |
| Active | Valid presentation, opt-in annotation or presence message | Apply through the existing admitted consumer | Another room, old connection or oversized record is refused before drawing |
| Active | Leave, expiry, source replacement or disconnect | Detach and retire pending preview work and ephemeral presence | Delayed updates cannot repaint the old session |
| Disconnected | Rejoin with currently valid credentials and source | New membership, current shared view and marks from a live relay or peer | Cursor and Follow start fresh |

## Ownership, commit and recovery

The optional host service owns active membership, admission and bounded
delivery. The viewer owns source files, credential handling for its
current connection, the existing replicas and the observed paint.
Mutating visible presentation still requires a successful admitted
preview. Repeated or delayed delivery reuses the ordering already
owned by each consumer. A room handoff cannot authorize unrelated data.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage |
|----|-------------------------------|--------------------|------------------------------|----------------|
| AC1 | Open and embed the viewer with no collaboration service | Existing folder and bundled consumer through real browsers | Standalone startup or drawing depends on sign-in |
| AC2 | Two independent browser contexts open the same synthetic stack and join one remote room | Connected through the actual optional service and Compare controls | Test-only channel or a same-browser BroadcastChannel masquerading as remote |
| AC3 | Exchange a successful presentation paint, a new opt-in mark and a visible cursor | Render and inspect the real receiving viewer | A successful service receipt that never reaches the viewport |
| AC4 | Present mismatching source or an expired, invalid or wrong-room membership | Defensive admission and a valid adjacent control | Stale or unrelated updates reach a replica |
| AC5 | Leave, replace the source or reconnect after a dropped connection | Three viewer observations across the original and new connection | Stale cursor and Follow state return, or a delayed update repaints a closed room |
| AC6 | Explicit join fails or refuses a peer preview, then a valid attempt succeeds | Observe the retained standalone frame and successful recovery | Authentication or preview refusal strands normal viewing |

## Approach

Reuse the browser presentation, annotation and presence modules with a
transport channel factory. The optional Node.js room server uses the
standard HTTP and cryptographic libraries. The service issues expiring
one-use invites and opaque in-memory member credentials. Browser
requests use authenticated HTTP exchanges, with polling restricted to an
active room. The relay binds to loopback for a configured HTTPS reverse
proxy. The viewer explicitly allows only the configured service origin.
The ordinary viewer policy is identical when no service is configured.
Participants independently open byte-matching local source files, sorted
into a canonical order by content digest for remote ordinal admission.
A participant can obtain a fresh invitation after leaving. No identity
provider or organization account is required.

## Dependencies, write ownership and resources

F-154 is the allocated dependency. F-155 and F-156 supply the existing
annotation and presence consumers. The story runs serially. The expected
write set is the showcase transport and controls, an optional host
service, browser tests, and the common delivery records. Actual browser
acceptance uses the equipped Mac. Test the service in a loopback harness with the shipped invite flow.

## Verification and evidence reuse

Use the existing synthetic source path for independent browser contexts.
Measure success at the visible viewport after the real service accepts
the update. Cover credential expiry and source refusal with controlled
test values and exercise reconnect through the public controls. Validate
the standalone viewer and embedding route with the service absent.
Add the actual remote control to the workflow catalogue and seal its
exact receipt. Run the feature floor, corpus, and equipped sprint gates
on the completed staged tree. Appendix B has no remote collaboration
comparator. No deviations are proposed.

## Boundary and tier

- wasm-bindgen: unchanged.
- Pixels across the new session boundary: none.
- Render-loop allocation: none introduced.
- unsafe: none proposed.
- Tier A (WebGPU): session transport is independent of the renderer.
- Tier B (WebGL2): session transport is independent of the renderer.
- Tier C (CPU): existing local stack preview for the browser proof.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Service and adapter | Membership, expiry, refusal, reconnect and bounded delivery | Service tests and folder viewer transport tests |
| Browser | Standalone without sign-in and remote collaboration in independent contexts | Built showcase and optional session service with the existing synthetic source |
| Receipt | The approved remote control and source produce observed behavior | Browser workflow catalogue and standing receipt |

## Parity surface covered

None specific to authenticated remote sessions. Prove the showcase route
directly.

## Deviations

None proposed.

## LLD impact

Update `docs/lld/viewport.md` for collaboration integration and recovery.
Document service configuration where the chosen service is implemented.

## User-facing documentation impact

Update README, Use, More and changelog with the remote join workflow and
its standalone and embedding behavior.

## Open questions

None. The operator chose an optional self-hosted room server with expiring invites.
