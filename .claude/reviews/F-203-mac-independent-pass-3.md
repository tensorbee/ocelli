# F-203 independent review pass 3

Verdict requires changes. Four defects, zero smells and zero nitpicks.

Reviewed the tracked candidate against the approved S50 continuation, including AC15 and AC26. The worker HEAD was `372e748c18eec02f9dbc64b9d9aea2821e3f4699`. A copied index produced tree `3bfd26f384912ddce4eac8e67b6c5b3cd79a618c`. A tracked-file diff found the worktree matched that index. The review used the frozen HEAD archive with its staged patch applied under `/private/tmp/ocelli-f203-review.jSAMmN`. Patch SHA-256 was `0f19098480dea1f233457de7cf252232c54cbb892ae006b5ec62a677a7d10861`. The page and MPR browser test blobs were `c1cf5633a5dc6da847873996e0b7dd46d4af7b1e` and `4901b9df8b7535c17c60258ac3ca5b81ccaa0d03`.

## Findings

### D3. Volume inventory participates in the remote browser's latest intent

`volumeFetchRemoteCohort` calls the ordinary `searchInstances` admission in `examples/folder-viewer/src/page.html:18868`. Through `#run` and `#beginIntent` in `packages/core/src/dicomweb-viewer.ts:504–532,590–613,740–784`, that admission changes browser generation, clears its staged prospective selection and can abort another browser intent. Ordinary browsing can in turn abort the volume's inventory even while the current acquired display still owns its cohort. The separately admitted slice reads begin after this inventory step.

An independent frozen-source Vitest case combined the actual page volume fetch and Back to studies with the actual provider and a controlled HTTP reply. Back succeeded and rendered its row while the display owner remained live. The inventory signal aborted and the MPR operation returned `Aborted`. Exit 1. This falsifies independent series admission while the acquired display still owns the load. Give the volume's QIDO inventory owner-scoped admission and retain the common request ceiling. Challenge both arrival orders, loss of the displayed owner and a real subsequent browser choice.

### D4. A superseded refusal tears down the opening viewport

The remote first-presentation branches in `examples/folder-viewer/src/page.html:19226,19283` run `volumeLeaveCell` before the existing newest-request guard when any slab or plane refusal arrives while the remote MPR is opening. An earlier live request can reject after a newer request is eligible. Leaving then bumps the generation and makes the newer valid result stale.

An independent VM test executed both actual callbacks with a refusal for sequence 1 behind live sequence 2. Both left axial mode and changed generation from 9 to 10. Exit 1. The leave test double modeled the actual authority retirement. The failure precedes renderer involvement. `more.html` documents that an older slab refusal restores nothing. Guard the opening leave with the newest request and cover acceptance of the later result, alongside rollback on a refusal of the newest request.

### D5. A presented secondary remote preset plane loses its scrubber

The three-plane preset produces secondary cells which own a presented remote MPR plane without a remote acquired-display record. Their `syncControls` path at `examples/folder-viewer/src/page.html:16528` falls through to the local source. `remoteSyncViewportChrome` at line 2896 and the volume presentation event at line 18423 gate their scrubber write on the original remote stack display. Selecting a secondary plane therefore exposes a disabled 0 / 0 scrubber without a local image, or the underlying local range when there is one.

An independent VM test executed those actual controls and the axis extent helper for a settled secondary sagittal viewport, index 8 of extent 32. It observed disabled, value 0, maximum 0 and counter 0 / 0. Exit 1. The browser preset row asserts the additional plane displays, shared residency and absence of a duplicate selected slice request. It does not select the secondary and exercise its axis scrubber. Route chrome and presentation updates through the visible remote plane owner and cover its selection and dispatch.

### D6. The stage boundary can report a previous request's refusal

At `crates/ocelli-wasm/src/volume.rs:6364`, an invalid DICOM identity can make `volume_stage_remote` return zero without recording a refusal for that attempt. The worker accepts a digits-and-dots UID across its preliminary checks and maps `CommitRefused` through shared `volume_last_refusal` in `examples/folder-viewer/src/volume-worker.js:1149`. A UID containing an empty component reaches Rust and can surface a stale result from a different operation.

The independent probe used the built release volume WASM and the actual compiled public volume upload helper. After a genuine missing-stage refusal, the new request used study UID `2..25.1`. The ticket was dropped, but the reported code stayed 2 instead of 68 (`remote-identity`). Exit 1. The WASM SHA-256 was `56a92248c5336ea29ead9fdb01d38b66aaf4b2bef774e467c1d08e1d9e44a1f9`. The frozen diff does not alter the Rust owner relative to that worker build. Ensure every stage failure maps to this request's category and add a preceding distinct refusal to the malformed-UID control.

## Other evidence

- The captured independent field-edit mutation used actual `syncVolumeBar` and `volumeThicknessCommit`. A pending focused value 12 survived presentation with maximum 20 and committed once. Deleting only the active-element condition overwrote it to the previous 10. The parent test command passed because it expected that distinction.
- Eight focused provider volume tests and three focused page controls passed. The page selection includes remote plane Invert, the owner catalogue preset, and the acquired scrubber dispatch. The candidate keeps the presented plane's inversion separate from the acquired display and starts with the shown window. The secondary-cell case above is additional.
- Source review traced grouping and a dense spatial index map before decode, dedicated exact kind/identity staging, remote-only pending byte accounting with replacement excluded, and last-recipient discard. These mechanisms do not clear the inventory or late refusal defects. No independent numeric load probe or browser run was made in this pass.
- Inspected the README, Use, More and LLD changes. Preserve the approved web capability in product README reconciliation with F-294. The stale-refusal and chrome defects affect the documented remote interaction.
- Worker evidence separately records 26 actual built boundary cases and physical GPU tests for AC15, plus a Tier C resize/edit witness on the staged tree. Those are author receipts. This review did not rerun a browser, corpus or feature profile.

The independent reproductions are the frozen copy's `packages/core/src/f203-review-composition.test.ts` and `review-remote-{opening,secondary,refusal,controls}.mjs`. The candidate needs fixes and a new exact review.
