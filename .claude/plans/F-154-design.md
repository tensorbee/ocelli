# F-154, CRDT over viewport presentation state

**Status**: approved
**Epic ref**: E37.1
**Sprint**: S72
**Estimate**: 12w

## Normative source, transcribed

[HLD §37](../../docs/hld/26-differentiating-capabilities.md#37-live-multi-user-sessions):

> A **CRDT over the presentation-state struct and the annotation set**. Both are already serialisable structs on the Rust side (§17.4), so this is a sync layer over data that exists rather than a new subsystem.

> **Transport, authentication and session lifecycle sit outside the core.** ocelli-viewport exposes state deltas and applies them, and nothing more. Anything else couples the engine to a deployment model.

[HLD §17.4](../../docs/hld/14-the-boundary-in-code.md#174-state-readback):

```rust
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ViewportState {
    pub camera: [f32; 16],
    pub voi_center: f32,
    pub voi_width: f32,
    pub slice_index: u32,
    pub num_slices: u32,
    pub flags: u32, // bit 0 invert, bit 1 loading, bit 2 error
    pub _pad: [u32; 3],
}
```

## What the specification does not cover

The HLD leaves conflict grouping, ordering, admission and viewer opt-in open.
F-155 owns shared annotations, F-156 presence and F-157 remote session
transport. The existing same-origin linked-window session can exercise the
Rust logic in production before the remote transport exists.

## Problem and reproducer

Open a linked local monochrome stack in two actual viewer windows through
Compare. Concurrent edits in separate controls currently create two full
snapshots. The single revision in `display-session.ts` keeps the winning
snapshot and can discard an unrelated edit made by the other window.
F-050's saved snapshot also contains per-window and per-frame information,
including CSS dimensions and bound VOI LUTs, that cannot be copied wholesale
between independent viewer surfaces.

## Scope and compatibility

Propose a transport-independent reducer in `ocelli-viewport`, with a bounded
metadata adapter in `ocelli-wasm` and one consumer in the existing Compare
linked-window flow. Resolve concurrent updates by a logical clock and a
deterministic actor tie break for each independent group. Treat center, width
and function as one value. Preserve the existing grayscale and source-admission
rules. Keep frame identities in the admitted handoff and keep viewport extents,
pixel data, loading and error status, and frame-specific LUT data local.

Keep pan, zoom, rotation and flips independent in S72, as the operator
confirmed in the sprint design round. Use three registers for applied frame
selection, the effective scalar window and inversion. A series context uses
the first file ordinal and frame in the admitted shared source. Window and
inversion registers are scoped to that context. A selection carries the
window and inversion observed with its own frame as a fallback when the
winning independent register belongs to another series. A change of series
publishes all three groups with one version.

Use `SharedPresentation` in `ocelli-viewport` with bounded JSON seed,
restore, merge, current value and published-paint operations. A register
orders its `u64` clock and canonical actor UUID. Cap clocks at the largest
safe JS integer and reject invalid values before applying any group. The
standalone presentation Wasm module exposes `DisplayReplica` with `admission`,
`state`, `presentation`, `merge`, `publish` and `free` through its generated
glue. The render build with the export measured 2,351,097 bytes against a
2,317,649-byte ceiling. Keep that ceiling and move the reducer to the
metadata-only module built by `bin/ocelli.sh wasm-presentation`. The Compare
adapter lazily loads it when a linked popup is admitted.
BroadcastChannel version 2 messages carry bounded serialised replica state.
The existing direct child handoff carries the current composed presentation
for the first draw alongside that replica state. Rooms exist in memory.

## Consumer and provider map

| Consumer | Provider | Observable output |
|----------|----------|-------------------|
| Compare linked window | F-137 handoff and same-origin transport | Session only joins after the same source is admitted |
| Navigate and Image controls | `page.html` accepted preview and existing apply path | Real local user edits generate only the changed groups |
| Linked peer | Rust presentation reducer through Wasm | Merge is independent of delivery order and duplicate updates are idempotent |
| F-050 snapshot API | Existing `StackViewport` snapshot codec | Saved documents retain their existing format and behavior |

## State transitions and ownership

Keep source ownership in `page.html`, versioned shared presentation in the
reducer and the transport in `display-session.ts`. Distinguish accepted remote
metadata from a successfully painted frame. Apply against the bound source,
and discard stale paint completion after a newer choice, source change or
unbind. Suppress echo at the remote paint commit. A remote refusal keeps the
last painted state. A subsequent compatible update must still be applicable.
Keep frame-specific values scoped to a compatible stack. Before drawing,
verify the incoming selection belongs to the exact context in this window's
admitted source. The metadata parser and reducer validate before mutation.

The existing browser refusal control deliberately lets the receiver keep
navigating after an incoming invert preview fails. Track the accepted replica
separately from the last painted state so that navigation can proceed without
publishing an accidental change to inversion. Verify explicitly when pending
remote state gets a new compatible draw attempt.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected |
|----|-------------------------------|---------------------|-------------------------------|
| AC1 | Independent concurrent edits both survive | Rust tests merge the same deltas in different orders and with duplicates | Single revision for the whole presentation |
| AC2 | Concurrent edits to one group settle identically everywhere | Rust tests exercise the same clock with different actors and an atomic window triple | Arrival-order winner or mix of two window triples |
| AC3 | Two real Compare-linked windows converge and both render | Extend `displays.mjs`, using installed Chrome and the existing synthetic local stack through the showcase route | Test-only store, accepted metadata without a painted frame, or remote echo |
| AC4 | Unsupported input, old source or refused paint preserves the accepted view | Real viewer and bounded reducer tests, including recovery with a valid update | Unscoped updates, stale completion, or poisoned replica |
| AC5 | Joining or reopening a window receives all current group values | Browser popup lifecycle and native join-state tests | Reconstruction from only the latest writer or missed independent field |
| AC6 | Image camera controls stay independent between linked windows | Extend `displays.mjs` at visible Image controls and inspect the applied view in both windows | Silent change to existing linking or copied sender CSS dimensions |

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only.
- Pixels across the boundary: no new pixel transfer.
- Render-loop allocation: none. Merge on explicit presentation changes.
- unsafe: none proposed.
- Tier A (WebGPU): merge is independent of the rendering tier.
- Tier B (WebGL2): merge is independent of the rendering tier.
- Tier C (CPU): the current linked local preview is the showcase route.

## Verification and documentation

Run `bin/ocelli.sh test ocelli-viewport`, the focused display session tests,
and the real Compare workflow via `displays.mjs` against the built viewer.
Extend its `displays/default` standing invocation and the
`local-linked-display-session` receipt. Use the equipped Apple M4 Max host,
the installed Chrome version for this host and the harness's virtual displays.
Register the changed coverage in the existing `display-window-session`
capability and update README, Use, More and `docs/lld/viewport.md`. Appendix B
has no multi-user presentation comparator, so scope the claim to the
observed showcase behavior. No tolerance or deviation change is proposed.

## LLD and user-facing documentation impact

Update `docs/lld/viewport.md` and the README, Use, More and changelog for
Compare's linked-window presentation and independent camera behavior.

## Open questions

None. The operator confirmed that camera controls stay independent in S72.
