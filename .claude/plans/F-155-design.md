# F-155, Shared annotation editing with conflict resolution

**Status**: approved
**Epic ref**: E37.2
**Sprint**: S73
**Estimate**: 14w

## Normative source, transcribed

[HLD §37](../../docs/hld/26-differentiating-capabilities.md#37-live-multi-user-sessions):

> A **CRDT over the presentation-state struct and the annotation set**. Both are already serialisable structs on the Rust side (§17.4), so this is a sync layer over data that exists rather than a new subsystem.

> **Transport, authentication and session lifecycle sit outside the core.** ocelli-viewport exposes state deltas and applies them, and nothing more. Anything else couples the engine to a deployment model.

[HLD §14, decision D13](../../docs/hld/11-decision-log.md):

> The annotation type is a DICOM SR content tree

## What the specification does not cover

The specification leaves room opt-in, admission of existing marks,
conflict granularity, deletion and undo semantics to this story. F-154
provides the admitted same-origin window session on a shared local source.
F-156 owns presence and F-157 owns remote session transport.

## Problem and reproducer

Open a linked local stack in two windows through Compare and put a mark on
the same slice in each. The existing room merges presentation fields.
Each page has its own F-284 annotation store and its marks are never
sent to the other window. A whole-frame replacement would drop concurrent
edits to different marks. Page-local `noteKey` and SVG selection IDs cannot
identify an annotation in another window.

## Proposed scope and compatibility

Provide an explicit annotation-sharing control in Annotations for members
of an admitted F-154 local room. Keep this participation separate from the
presentation link. The operator chose to share only marks created after
opt-in. Exclude pre-existing and imported annotations from the room, including
later edits to them. Represent a shared annotation with an admitted file and
frame ordinal, stable tracking UID, and an existing validated SR content
group. Use the existing mark-to-group and group-to-mark adapters. Transfer
no image pixels or source files through the annotation messages. Use each
receiver's source and geometry when rebuilding a visible overlay.

Replicate at annotation-group granularity. Independent marks merge.
Concurrent edits to one group choose a deterministic logical-clock and
actor winner. A deletion is retained as a tombstone for the room lifetime.
A subsequent intentional recreation gets a fresh identity. Keep Undo and
Redo on the existing private history. Display shared marks as an overlay of
content groups over those private records. Use the existing Remove control
for a shared deletion. Imported reports and Save marks use private marks
for the document lifecycle. Leaving sharing hides the room's marks in that window.

Use `SharedAnnotations` in the Rust viewport crate and `AnnotationReplica`
in the F-154 metadata-only Wasm package. `publish` stamps a put or remove
for one tracking UID. `merge` accepts a newer put or a permanent removal.
Use the room clock and actor UUID ordering and cap each encoded operation at
32 KiB. Join requests replay winners and removals individually. Use a
separate ephemeral channel keyed by the admitted F-154 room name. Bind each
operation to the source by file and frame ordinal. The in-memory SR group
omits its image reference on the wire. The recipient verifies the source
ordinal and supplies its own image context. Share manual marks that round
trip through the existing content group codec. Validate the group and its
tracking identity before merge.

## Consumer and provider map

| Consumer | Provider | Observable result |
|----------|----------|-------------------|
| Annotations controls and overlays | `commitMarks`, F-284 `annotation-state.ts`, existing content group adapters | Successful local mark edits can become one shared operation |
| Linked peer | Rust annotation replica through `ocelli-wasm` | A duplicate or reordered message produces the same map and tombstones |
| Local history | F-284 editorial history and the current per-mark revision | Undo preserves intervening peer edits and selection resolves to the live mark |
| Documents | Existing Save marks and Load document APIs | Document I/O stays on the private SR store across sharing changes |

## State transitions and ownership

The viewer maps an admitted frame ordinal onto its page-local annotation
record. Its successful transaction is the local publication point. The
reducer orders deltas and retains tombstones. The receiver validates the
snapshot or delta against its room and source before replica mutation.
Compose shared groups with F-284's canonical private records and rebuild
the derived `notes` view once at the apply point. An incoming
application updates the baseline without emitting a local operation. Retire
pending work on source change, sharing exit or page close. When a peer
update supersedes an open local draft, leave the accepted shared mark intact
and make a stale commit visibly refuse.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong implementation rejected |
|----|-------------------------------|-------------|-------------------------------|
| AC1 | Concurrent additions or edits to different marks converge | Native reducer permutations, then two real linked windows with messages held until both local edits commit | Whole-frame last writer erases the other mark |
| AC2 | Concurrent changes to the same group choose one whole group | Reordered native deltas and Annotations edit controls in the two windows | Arrival-order resolution or a mixed group with incompatible points |
| AC3 | Remove a mark while an update is delayed | Native tombstone test and browser removal with a delayed message and stale draft | Ghost annotation reappears or receives a stale measurement |
| AC4 | Join, leave or replace the admitted source | Real popup lifecycle and UI in both windows | Sharing before opt-in, wrong-source overlays, or late paints and echoes |
| AC5 | Existing annotations stay local | Begin with a local mark before enabling sharing, then add and edit a shared mark | Silent copying of pre-existing content or lost shared edit |
| AC6 | Undo following a peer edit preserves surviving group state | Earlier local edit, intervening peer edit and Undo from Annotations | Local history snapshot overwrites newer peer edits |

## Tests

| Test | Evidence |
|------|----------|
| Native ordering, duplicate refusal, malformed operations and delete | `crates/ocelli-viewport/tests/shared_annotations.rs`, synthetic content groups and tracking UIDs |
| Privacy, alignment, concurrent edits, delayed delete, opt-in and Undo through the built viewer | `examples/folder-viewer/tests/browser/displays.mjs`, real Chromium with the existing synthetic stack. Frame identity follows the source file and frame, using the DICOM PS3.3 C.7.6.2 image-plane context opened locally. |

## Verification

Use the same equipped Mac and the real Chromium virtual-display workflow
already used by `displays.mjs`. Reuse its synthetic local stack. Observe
group content, visible marks, selection and outbound message counts after
settled application. Use native tests for duplicate, older, malformed and
bounded state. Run the release Wasm size and equipped sprint gates. Register
the actual Annotations workflow in the capability matrix. Appendix B has
no cross-window conflict comparator.

## LLD impact

- `docs/lld/viewport.md`, annotation admission, replica ordering and private history.

## User-facing documentation impact

- README, Use and More, how to join and which marks are shared.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only.
- Pixels across the boundary: no new pixel transfer.
- Render-loop allocation: none. State work runs on annotation commit.
- unsafe: none proposed.
- Tier A (WebGPU): merge is independent of the renderer.
- Tier B (WebGL2): merge is independent of the renderer.
- Tier C (CPU): the existing local linked stack is the showcase route.

## Open questions

None. The operator chose to keep existing marks local and share only new
marks after opt-in.
