# F-135, prompted mask export with provenance

**Status**: approved
**Epic ref**: E32.4
**Sprint**: S66
**Estimate**: 6w

## Normative source, transcribed

[HLD section 32](../../docs/hld/26-differentiating-capabilities.md#32-prompted-segmentation-in-the-browser).

> Output lands in a labelmap texture and serialises to DICOM SEG carrying model identity, version, the prompt itself, and operator.
>
> **No pixel data leaves the browser.**

## What the specification does not cover

The export produces a single binary segment from the committed model
mask in local Acquired MPR. The existing native manual SEG export is an
independent consumer of the same Part 10 writer. Use a separate prompted
export action in Segmentation so a working manual labelmap and an
applied model mask are distinct sources.

Record a model name and version entered by the user and a user-supplied
operator identifier. The model filename can suggest a name. The worker
records the SHA-256 of the exact ONNX bytes passed to inference so
renaming or replacing a model cannot silently alias a different file.
Version is the user's declared model release. It is separate from the
ONNX format, runtime and Ocelli engine versions. Keep these inputs in
session memory and allow preview-only prompting when they are absent.
To export, enter the requested fields and apply the prompt with them.

Use Segment Algorithm Type SEMIAUTOMATIC and the SEG Algorithm
Identification Sequence. Include the model name, version, and AI
algorithm family (DCM 123110). Encode the accepted integer prompt
coordinates, source slice reference, propagation flag, engine version
and exact model digest in a bounded versioned Algorithm Parameters
payload. Write the operator as Content Creator's Name for this
single-segment document. See [PS3.3 C.8.20.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.20.2.html),
[PS3.3 10.16](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_10.16.html),
[PS3.3 10.9](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_10.9.html)
and [PS3.16 CID 7162](https://dicom.nema.org/medical/dicom/current/output/chtml/part16/sect_cid_7162.html).

## Problem and reproducer

S65 base f0caabfe. Point or box prompting applies a GPU overlay in Acquired
MPR. Its model and request are transient and no action downloads that
result. The current Export DICOM SEG action accesses the native manual
edit journal and has no access to the committed browser model result.

## Scope, API and compatibility

Keep existing manual SEG and preview-only ONNX prompts working. The
private volume worker owns the exportable mask handle and provenance
associated with the successful publication. The page requests export
by its active volume cell, generation and displayed mask publication
token. The worker confirms current ownership before starting and before
publishing the returned artifact. Send only complete Part 10 bytes back
for the browser download. No image samples, scores or unencoded mask
cross the page, and the export has no network or loopback request.

Reuse held original single-frame source identities and per-slice geometry
in spatial order. The seed is resolved with the same stack-to-spatial
mapping used by inference. A single-slice texture layer always maps to its
seed's source frame. Propagated layers map to their respective source
slices. The common references and compression history cover the entire
inference volume, including slices without emitted masks. Refuse incomplete
or inconsistent source evidence. Source metadata is optional under the
residency budget and can be reclaimed before ordinary MPR data. Use the existing writer's
geometry, budget, BINARY packing, and source-reference validation.

## Consumer and provider map

| Consumer | Provider | Observable result |
|----------|----------|-------------------|
| Segmentation | Current active viewport and applied result owner | Export the selected mask or show the named refusal |
| Volume worker | Successful prompt publication and browser-local encoder | Named tier, device and revision refusals, or a complete Part 10 artifact |
| Part 10 writer | Snapshot with geometry and optional prompted provenance | Correct standard tags and pixels, existing native layout when metadata is absent |
| DICOM SEG reader | Existing binary SEG ingest | Recovered masks and source references from the exported file |

## State transitions and invariants

A successful publish commits the mask handle, normalized prompt and
provenance together. Preview-only publication has no exportable metadata.
A refused run leaves the prior committed result owned by its original
publication. Source replacement, viewport disposal, worker/device loss,
or replacement of the displayed overlay invalidates the old export
owner. Export can complete only when its selection, generation,
residency and publication still match. A retry reads the current result.

## Ownership, commit and recovery

GPU texture ownership stays in the volume worker. Use a bounded GPU
readback of the committed texture only when exporting. Async work may
own a snapshot temporarily, and only the current owner can return it.
Apply a combined byte budget to the padded GPU staging, compact label
data, encode workspace and final Part 10 handoff. Enforce a single
export in flight in the worker. Only a valid received artifact can
trigger browser download. Release all temporary bytes on refusal.

## Numbered acceptance inventory

| ID | Expected observation | Evidence and wrong behavior rejected | Stage |
|----|----------------------|--------------------------------------|-------|
| AC1 | Point or reverse box on a local volume downloads a SEG with exact source frames and expected nonempty pixels | Built release wasm and physical Tier A browser, independent synthetic voxel, source identity and bit assertions for a nonzero seed and a propagated volume | Implementation |
| AC2 | One SEG contains the accepted prompt and captured model name, version, exact model digest and operator | Independently parse standard algorithm and creator tags from the downloaded bytes, vary current controls after the successful prompt | Implementation |
| AC3 | A stale, replaced, released or incomplete result does not download a mismatched SEG. A supported retry downloads current content | Actual worker or browser lifecycle control and a positive retry | Implementation |
| AC4 | Preview-only prompts, the native manual writer and Tier B/C refusal retain their contract | Existing browser and native cases plus inspection of expected legacy DICOM bytes | Implementation |
| AC5 | Size and malformed metadata cutoffs refuse before an unbounded allocation or publication. Ordinary MPR retains priority over prompted export metadata | Native writer and residency tests and generated release wasm worker boundary controls | Implementation |

## Approach

Extend the existing bounded Part 10 writer, preserving its legacy native
entry point. Share the DICOM content snapshot and validation instead of
creating a separate serializer. Keep the applied GPU mask as the single
source of pixels and snapshot its checked layer mapping. Capture model
identity and prompt in the existing publication path. Reuse the
annotation provenance field semantics from F-142, and encode them in
SEG-specific attributes instead of inserting an SR tree into SEG.

## Dependencies, write ownership and resources

F-142 is complete. F-134 and F-264 provide the rendering action and writer.
This single serial story owns the Rust DICOM writer, volume worker route,
Segmentation controls, synthetic browser and writer tests, capability
inventory and delivery ledgers. The physical GPU is exclusive.

## Verification and evidence reuse

Execute the real generated volume-worker release module with the current
approved Chrome 159.0.8154.113 on the physical GPU. Generate synthetic
non-square CT slices with distinct instances, deliberately reordered
stack/spatial indices, and a literal point/box ONNX fixture. Inspect the
downloaded bytes with an independent tag and pixel reader. Produce
negative, recovery and mutation evidence before feature verification.
The complete profile binds to the staged final tree.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only
- Pixels across the page boundary: completed Part 10 artifact only
- Render-loop allocation: none. Export is a user-initiated snapshot
- unsafe: none
- Tier A: local prompted export when the source is admitted
- Tier B: prompted export unavailable. Manual SEG is unchanged
- Tier C: prompted export unavailable. Manual SEG is unchanged

## Tests

Native writer and browser fixtures derive part 10 encoding and frames
from PS3.3 C.8.20.2 and C.8.20.3, PS3.5 section 8.2, and the synthetic
model's values. Include a valid and stale result, prior non-exportable
preview, source and provenance changes, and a legacy native control.

## Parity surface covered

DICOM SEG interoperability and segmentation representations.

## Deviations

Existing D-07 and D-27 apply.

## LLD impact

DICOM ingest, volume ownership and feature availability.

## User-facing documentation impact

README, Use and More describe prompted export, model and operator
fields, and the distinction between manual and prompted export.

## Open questions

None. The local-model decision from S64 and the privacy requirement
resolve distribution and export placement. User-entered release and
operator values are captured by the prompt action.
