# F-139, GSPS write

**Status**: approved
**Epic ref**: E34.1
**Sprint**: S62
**Estimate**: 6w

## Normative source, transcribed

[HLD §34](../../docs/hld/26-differentiating-capabilities.md#34-standards-native-annotations).

```text
- **GSPS is written as well as read.** BlueLight does this; cornerstone3D does not.
```

PS3.3 A.33.1 defines the Grayscale Softcopy Presentation State IOD and its
mandatory modules. C.11.11 requires a referenced series and its referenced
images or frames within the document's Study Instance UID. C.10.4 defines
column then row for inclusive displayed-area corners from the DICOM `1\1`
origin, and vertical then horizontal for the pixel aspect ratio. C.11.10
requires presentation creation date, time and the content-identification
macro. The file meta and dataset SOP class and instance identifiers agree as
required by PS3.10. [GSPS IOD](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.33.html)
[Presentation relationships](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.11.html)
[Displayed area](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.4.html)
[Presentation identification](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.10.html)

## What the specification does not cover

The backlog calls for writing GSPS and the sprint plan leaves a viewer action
conditional. The approved scope includes a writer mirroring the F-258 reader's
single referenced grayscale frame subset and a local showcase export in
Annotations. The writer should retain the source Study UID, retain
separate source-series and output-series identities, and use caller-supplied
output SOP UID/date/time. Internal coordinates use zero-based extents and
frame indices. Convert them once when writing Part 10. Keep source shapes
bounded and named refusals value-free.

## Problem and reproducer

The folder viewer can read and apply the bounded single-frame GSPS subset.
The Rust reader in `crates/ocelli-dicom/src/grayscale_presentation_state.rs`
resolves one referenced image, a displayed area, linear modality transform,
a selected window and presentation polarity, and bounded graphics. There is
no Rust writer that emits that subset. A synthetic two-by-three MONOCHROME2
image and unequal aspect pair `2\3` allow independent decoding of identifiers,
area, frame number and window parameters. For a zero-based area beginning at
column 1, row 0 with extent 2 columns by 2 rows, the serialized corners are
`2\1` and `3\2`. Internal frame 1 becomes referenced frame 2.

## Scope, API and compatibility

The Rust API is `write_grayscale_presentation_state(request: &GspsWriteRequest<'_>) -> Result<Vec<u8>, PresentationStateError>`
in `ocelli-dicom`. The request holds a `PresentationTarget`, output document
identity, a bounded `PresentationArea`, exact positive vertical/horizontal
ratio, linear modality parameters, supported window and explicit Presentation
LUT Shape, and the supported bounded graphic objects where their source
coordinates are available. Stream an admitted dataset to bounded Part 10
output using the existing DICOM object and file meta support. Use Explicit VR
Little Endian. Reject unsupported transforms, malformed identities, oversized
values and missing mandatory identity data before publishing bytes. Use the
existing single-image GSPS reader to exercise reapplication. Standard read-only
views and rendering paths remain available on their existing tiers.

Add an explicit **Export GSPS** action in
**Annotations** for one supported local monochrome acquired frame. The caller
supplies the settled source identity, admissible window and polarity, and
can export fitted whole-frame display within this subset. Refuse an active
state the product cannot describe faithfully, including unsupported crop or
orientation, source replacement before export and an incompatible image.
Use the folder viewer's local Rust export path and existing download handling.
If the preview's manual invert after byte quantisation differs on an
actual source sample from the DICOM presentation LUT before quantisation,
refuse the export and tell the operator how to clear that inversion.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Rust document writer | `ocelli-dicom` GSPS writer and existing Part 10 object support | Explicit source identity, caller-supplied output identity and bounded parameters | Complete Part 10 object or value-free refusal |
| Existing GSPS reader and preview | F-258 Rust parser and local acquired preview | Matches study, referenced image, selected frame and photometric interpretation | Window, polarity, area and supported graphics match literal values |
| Independent conformance observer | pydicom in locked corpus tooling environment | Uses synthetic source geometry and checks exact VRs and nested sequences | Independently observed identifiers and serialized coordinates |
| Annotations action | Current folder viewer source snapshot, Rust export and download | One fitted local monochrome frame with an admitted settled presentation | Downloaded GSPS and same presentation when reapplied |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Write | Valid geometry, reference and output identity | Returns one complete bounded Part 10 object | Invalid state returns an error without publishing output |
| Writer or viewer route | Wrong UID, malformed frame ordinal, nonmonochrome source or unsupported presentation | Explicit refusal | Existing source and display are retained |
| Download | Valid settled frame, then source moves while writing | Publish only if request still belongs to that frame | Stale work releases bytes without publishing or changing the display |
| Readback | Written object applied to matching and mismatched sources | Matching source replays supported presentation | Mismatched source follows the existing refusal |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| DICOM output | Rust writer's bounded storage | Caller-supplied SOP Instance UID | Part 10 object returns successfully | Invalid request produces no partial object. Reusing a caller UID requires the caller to own its uniqueness. |
| Source and display | Existing viewer frame state | Source UID, frame index and viewport generation | Publication of an admitted download | Duplicate requests are checked. A stale request leaves its replacement display usable. |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|------------------------------|------------------------|
| AC1 | Write a synthetic multiframe monochrome reference, asymmetric area and exact aspect ratio | `gsps_writes_reference_and_area`, with independent pydicom verification of UID nesting, ordinal, VRs, signed corners and aspect order | Reusing the source Series UID as the output Series UID, off-by-one frame or transposed spacing | Feature Rust and independent decoder |
| AC2 | Apply the written LUT and displayed area and compare literal settings and sample value through the existing parser | `gsps_write_round_trips_supported_state` on single frame and selected multiframe controls including both LUT shapes | Reversed pipeline, duplicate polarity, source identity mismatch | Feature Rust |
| AC3 | Invalid dimensions, range, fields, frame or unsupported state produce named refusal, then the valid case succeeds | `gsps_writer_refuses_before_output` and independent decoder labels | Partial file, truncated invalid values or acceptance of different source data | Feature Rust |
| AC4 | Annotations downloads a GSPS from an admitted local acquired frame and reapplying it reproduces the observed settings | Built release viewer in approved Chrome with synthetic image and a nonconstant window control, independent readback of download and negative stale-source and unsupported-geometry cases | Standalone writer bypassing the actual current state, or download after source changed | Feature and equipped viewer |

## Approach

Use the existing parsed DICOM, `PresentationTarget`, typed presentation
parameters and writer patterns from `ocelli-dicom`. Define writer request data
where the existing types do not preserve export metadata. Validate every
conditional field admitted by the subset before building the dataset. Apply
one-based conversion after checked arithmetic. The pydicom probe checks
literal independent expectations and the Rust reader checks composed behavior.

## Dependencies, write ownership and resources

F-094 is complete. The existing F-258 read/apply route and Rust DICOM document
writers are source dependencies. F-139 owns the writer and its fixture proof.
The viewer delivery also owns its export action, catalogue and acceptance case.
Both S62 stories use README and browser resources as well as shared delivery
ledgers. Plan serial waves.

## Verification and evidence reuse

Run `bin/ocelli.sh check ocelli-dicom`, `bin/ocelli.sh test ocelli-dicom`,
independent pydicom readback on synthetic inputs and the planned cross-target
check. Run the actual release folder viewer and
browser acceptance on approved Chrome `159.0.8154.113` on the equipped Mac.
The consolidated sprint gate, corpus and oracle comparison cover the final
staged union. The independent DICOM readback supplies the GSPS writer evidence.

## Boundary and tier

- Rust serialization owns the writer. The local viewer route uses the existing download boundary for document bytes.
- No rendered pixels are serialized into a GSPS object.
- Serialization allocates in response to a document action outside frame rendering.
- DICOM object construction uses safe Rust.
- Tiers A, B and C can serialize the same admitted CPU metadata. Device-specific rendering stays with the existing viewer path.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | PS3.3 C.10.4 area, C.11.11 references, C.11.2 and C.11.3 presentation fields | `crates/ocelli-dicom/tests/grayscale_presentation_state.rs` |
| Conformance | Independent Part 10, sequences and value representation readback | Locked pydicom tooling with generated synthetic input |
| Browser | Annotations download, reapplication and stale-source refusal | `examples/folder-viewer/tests/browser` |

## Parity surface covered

Appendix B has no GSPS adapter row. HLD §34 defines the write requirement.
The story supplies independent write evidence for the declared subset and
readback interoperability with Ocelli's existing reader.

## Deviations

No new deviation proposed.

## LLD impact

`docs/lld/dicom-ingest.md` and `docs/lld/feature-availability.md`. Also
update the showcase workflow catalogue and document export notes.

## User-facing documentation impact

Document the Rust GSPS writer and supported subset in README. Add the workflow to the Use guide and More capability matrix, with
a named browser case.

## Open questions

None. The operator approved the Annotations export in the S62 design round.
