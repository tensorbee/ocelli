# F-314, No Modality LUT Sequence for XA and XRF images

**Status**: approved
**Epic ref**: E17.7, beside F-300 (to be confirmed when the backlog row is filed)
**Sprint**: S52
**Estimate**: 1w (provisional, about 1 day of work)

## Normative source, transcribed

### The operator's decision, 2026-12-09

> Ocelli must not apply a Modality LUT Sequence to X-Ray Angiography (1.2.840.10008.5.1.4.1.1.12.1), X-Ray Radiofluoroscopic (1.2.840.10008.5.1.4.1.1.12.2), Enhanced XA (1.2.840.10008.5.1.4.1.1.12.1.1) or Enhanced XRF (1.2.840.10008.5.1.4.1.1.12.2.1) images. Rescale, or identity, applies instead.

### DICOM PS3.3

- **A.14.3, Table A.14-1, X-Ray Angiographic Image IOD modules.** The Modality LUT module is C, "Required if Pixel Intensity Relationship (0028,1040) is LOG", and may be present otherwise, so it is optional for DISP. The XRF IOD, A.16, carries the same row.
- **C.8.7.1.1.2, Pixel Intensity Relationship.** For LOG, the Modality LUT "scales the pixel values back to be proportional to the X-Ray beam intensity". That output is a quantitative space, and the stored values are the display-ready ones.
- **A.47-2, Enhanced XA Image Functional Group Macros.** No Pixel Value Transformation functional group is listed, so an Enhanced XA or Enhanced XRF instance has no conforming home for a Modality LUT Sequence.
- **C.7.6.16.2.13.1, Pixel Intensity Relationship LUT.** The LUT is "not as replacement of the Modality LUT in the display pipeline".
- **C.11.1.** Absent Rescale Slope and Rescale Intercept are the identity, the rule `rescale_or_identity` already applies.

### HLD section 18.1, `docs/hld/15-lut-chain.md`

> If a Modality LUT Sequence is present it wins over slope and intercept.

### The reference, cornerstone3D 5.8.2

`@cornerstonejs/dicom-image-loader` `imageLoader/isModalityLutForDisplay.js`:

```js
function isModalityLUTForDisplay(sopClassUid) {
    return (sopClassUid !== '1.2.840.10008.5.1.4.1.1.12.1' &&
        sopClassUid !== '1.2.840.10008.5.1.4.1.1.12.2.1');
}
```

It skips XA and Enhanced XRF and applies the sequence to XRF and Enhanced XA. cornerstone-core's loader carries the same two UIDs.

## What the specification does not cover

1. **Which classes.** All four. PS3.3 gives the same reason for each, and the reference's two-UID list has no reason in the standard for the other two. This departs from the reference on 12.2 and 12.1.1, so it is deviation D-39.
2. **Where the class is read.** The top-level SOP Class UID (0008,0016), Type 1 in the SOP Common module, trimmed of its UI NUL pad by `semantic_text`. An absent, empty or multi-valued SOP Class UID is not one of the four, and the sequence applies as today.
3. **Pixel Intensity Relationship is not consulted.** The operator's decision is by class. A DISP image carrying the sequence skips it as a LOG one does.
4. **The skipped sequence is not read at all**, so a malformed one on these classes no longer refuses the frame.

## Problem and reproducer

An XA image with Pixel Intensity Relationship LOG carries a Modality LUT Sequence mapping its display-ready stored values back to beam-intensity values. `open_frame`, `frame_modality_lut` and the decode route's `frame_lut_tables` apply it, so the frame is drawn in the quantitative space, typically inverted or compressed in contrast against the reference.

## Scope, API and compatibility

One predicate in `crates/ocelli-dicom/src/frame_open.rs`, `modality_lut_skipped(metadata)`, and one resolver, `resolved_modality_lut(multi, frame)`, which answers `None` for the four classes. Every reader of the sequence goes through it:

| Reader | File | Route |
|--------|------|-------|
| `modality_lut_item`, through `modality_of` | `ocelli-dicom/src/frame_open.rs` | local open, `open_frame`, example-server |
| `modality_lut_element`, through `frame_lut_tables` | `ocelli-dicom/src/frame_open.rs`, `frame_presentation.rs` | remote decode route, `remote.rs` `modality_luts` |
| `voi_second_is_signed` | `ocelli-dicom/src/frame_open.rs` | the VOI LUT descriptor's signedness, both routes |
| `frame_has_modality_lut_sequence` | `ocelli-dicom/src/frame_presentation.rs` | folder viewer `preview.rs` `modality_blocked` |
| `frame_modality_lut` | `ocelli-dicom/src/frame_presentation.rs` | public reader, delegates to `modality_lut_item` |

The volume route, `ocelli-wasm/src/volume.rs` `plane_record`, also reads the sequence through `frame_has_modality_lut_sequence`. Before F-314 it read (0028,3010), the VOI LUT Sequence, under the name `MODALITY_LUT_SEQUENCE`, so a real Modality LUT Sequence was drawn rescale-only and a VOI LUT Sequence was refused. F-314 corrects the tag, AC13.

No public signature changes. Non-goal: the colour refusal in `remote.rs`, which follows the resolver unchanged.

The volume route and the VOI LUT Sequence, decided by the operator on 2026-12-09: refuse by name. F-203's design named the Modality LUT Sequence refusal and the window pair or automatic window, and said nothing about a VOI LUT Sequence, which the earlier, mistaken refusal had hidden. A slice carrying a VOI LUT Sequence (0028,3010), at the top level or in the Frame VOI LUT functional group (0028,9132), now refuses before construction as `VolumeRefusal::VoiLutSequence`, name `voi-lut-sequence`, code 100, "VOI LUT not supported on the volume route". Code 100 is the next after 99 and was checked free in every worktree's `volume.rs` and `volume-worker.js`. The XA and XRF rule does not apply to it, because D-39 concerns the Modality LUT only.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `open_frame` | `modality_lut_item` | local route | `OpenedFrame::modality()` |
| `StagedDecode::decode_staged` | `frame_lut_tables` | remote route | samples and facts record |
| folder viewer preview | `frame_has_modality_lut_sequence` | refuses `Window` when true | preview drawn or refused |

## State transitions and invariants

Invariant: for the four classes, no reader answers that a Modality LUT Sequence exists, so stage 1 and the VOI descriptor signedness agree on every route.

## Ownership, commit and recovery

none. Pure reading.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | XA 12.1, LOG, a sequence mapping stored 3 to 20, no rescale: local stage 1 is the identity, stored 3 to 3 | `xa_modality_lut.rs` `the_four_classes_skip_the_sequence_on_the_local_route` | applying the sequence | implementation |
| AC2 | XRF 12.2, same file: identity | same test | the reference's two-UID list | implementation |
| AC3 | Enhanced XA 12.1.1, the sequence in the shared Pixel Value Transformation item: identity | same test | a top-level-only check | implementation |
| AC4 | Enhanced XRF 12.2.1, as AC3: identity | same test | dropping one UID | implementation |
| AC5 | XA with Rescale Slope 2 and Intercept 7 beside the sequence: stored 3 to 13 | `an_xa_rescale_applies_in_place_of_the_sequence` | identity forced over a present rescale | implementation |
| AC6 | Control, CT Image Storage with the same sequence: stored 3 to 20 | `a_ct_control_still_applies_its_sequence` | a skip applied to every class | implementation |
| AC7 | Public readers agree: `frame_modality_lut` and `frame_has_modality_lut_sequence` answer none for the four, some for CT, and `frame_lut_tables` keeps no table | `the_public_readers_agree_with_open_frame` | a skip in `modality_of` alone | implementation |
| AC8 | The VOI descriptor signedness: signed pixels, VOI first value 0xFC00, reads -1024 for XA and 64512 for CT | `the_voi_descriptor_follows_the_skipped_sequence` | `voi_second_is_signed` still seeing the sequence | implementation |
| AC9 | Remote route, each of the four classes, stored `[0, 2, 3, 5, 7]`: samples are the stored values | `remote_independent.rs` `xa_and_xrf_skip_the_modality_lut_on_the_decode_route` | applying it remotely | implementation |
| AC10 | Remote control, CT with the same sequence: `[10, 10, 20, 40, 40]` | same test | as AC6 | implementation |
| AC11 | Facts record window source: XA under the range rule records `window_source` 3, centre 3.5 and width 7 over the identity values, and with a file pair records `window_source` 0 and the pair | `xa_window_source_reads_the_identity_values` | a range over the LUT output, centre 25 width 30 | implementation |
| AC13 | Volume route, `crates/ocelli-wasm/src/volume.rs` `plane_record`: a series with a Modality LUT Sequence (0028,3000) on one slice refuses `ModalityLutSequence`, code 21, F-203's design. A VOI LUT Sequence (0028,3010) never refuses as code 21, AC14. A series of each of the four classes carrying the sequence constructs. The fixture derives both tags from PS3.6 literals in the test module, never from `volume.rs` | `a_modality_lut_sequence_refuses_by_name`, `a_voi_lut_sequence_refuses_by_name`, `xa_and_xrf_modality_lut_sequences_do_not_refuse_the_volume` | the pre-F-314 read of (0028,3010) under the Modality LUT name, a top-level read that bypasses the F-314 rule | implementation |
| AC14 | Volume route VOI LUT Sequence, the operator's decision of 2026-12-09: a series with a VOI LUT Sequence on one slice, top level or in the shared Frame VOI LUT group, refuses code 100 `voi-lut-sequence` before construction. The same series without it constructs. The worker's `REFUSAL_NAMES` table carries `[100, "voi-lut-sequence"]` | `a_voi_lut_sequence_refuses_by_name`, `a_series_without_a_voi_lut_sequence_constructs`, `every_refusal_code_the_worker_answers_is_distinct`, `volume-worker.test.ts` "pins the refusal vocabulary" | the check removed, the condition inverted, a top-level-only read | implementation |
| AC12 | Oracle comparison on an XA corpus row | not available, the corpus holds no XA row | n/a | external, owner the operator |

## Approach

1. Fixtures first, built in code as the existing ocelli-dicom and ocelli-wasm tests build theirs, cross-checked with pydicom in scratch.
2. Add the predicate and the resolver, route the five readers through it.
3. D-39, LLD and user docs.

## Dependencies, write ownership and resources

None declared. Write set: `frame_open.rs`, `frame_presentation.rs`, the two test files, `docs/hld/DEVIATIONS.md` (append D-39), `crates/ocelli-wasm/src/volume.rs`, `docs/lld/pixel-pipeline.md`, `docs/lld/volumes.md`, `docs/lld/feature-availability.md`, `examples/folder-viewer/src/volume-worker.js`, `examples/folder-viewer/src/volume-worker.test.ts`, `examples/folder-viewer/src/use.html`. F-310 appends its own deviation row in another worktree, so D-39 is appended after it.

## Verification and evidence reuse

`cargo test` and clippy for ocelli-dicom, ocelli-pixel and ocelli-wasm with `decode-worker`, `cargo fmt --check`, prose, `bin/ocelli.sh wasm` for the decode module. Decode module size, measured by `bin/ocelli.sh gate wasm` on Linux: 2,557,924 raw bytes, +268 over the 2,557,656 measured before F-314, attributed to F-314 under the operator's one-off sprint-end decode re-baseline. The budget is not edited here.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): n/a, the change is in stage 1's parameter reading, which every tier shares
- Tier B (WebGL2): n/a, as tier A
- Tier C (CPU): n/a, as tier A

## Tests

Hand-computed values cite PS3.3 A.14.3, C.8.7.1.1.2 and C.11.1. Mutations: drop one UID, red on that UID's row. Remove the check, red on every skip row.

## Parity surface covered

Modality LUT, stage 1, with D-39's two extra classes.

## Deviations

D-39, the four classes against the reference's two and against HLD 18.1's unconditional precedence.

## LLD impact

`docs/lld/pixel-pipeline.md`, stage 1. `docs/lld/volumes.md`, the volume route's
VOI LUT Sequence refusal. `docs/lld/feature-availability.md`, the same
refusal's row. The last two were edited by the story and added to this list
at completion.

## User-facing documentation impact

`examples/folder-viewer/src/use.html`, the decode route and stage 1 paragraphs. README.md and more.html do not describe stage 1 per class.

## Open questions

None. The operator decided the four classes on 2026-12-09.
