# F-330, Replace Ocelli's direct dcmjs usage with Rust and WebAssembly DICOM document support

**Status**: draft
**Epic ref**: E19.20
**Sprint**: S54
**Estimate**: 6w provisional

## Normative source, transcribed

HLD [§14, D2, D3, D10 and D13](../../docs/hld/11-decision-log.md):

> wasm-bindgen in one crate only

> Pixels never cross the boundary

> Keep dcmjs for SR generation

> The annotation type is a DICOM SR content tree

HLD [§34, annotation model](../../docs/hld/26-differentiating-capabilities.md):

> The in-memory type **is** a DICOM SR content-item tree.

The operator chose a Rust/Wasm replacement for the three Ocelli document
paths in S54. Approve the scoped deviation from D10 with this design. Preserve
D2, D3, D13 and the established explicit rendered-capture export boundary.
Use PS3.16 TID 1500 and TID 2010, PS3.3 A.8 and C.8.6 for Secondary Capture,
PS3.3 C.12.4 for source references and PS3.10 §7 for the Part 10 envelope.

## Scope and reproducer

At the S54 design base, `packages/core` directly depends on `dcmjs@0.52.2`.
Inspect the installed package closure and run the existing five DICOM document
suites. Port Ocelli's existing subset, including single and grouped TID 1500,
single and grouped TID 2010, and the basic and rendered Secondary Capture
read/write routes. Preserve public TypeScript types, refusal rules and
interoperability with documents created by previously published versions.
The independently pinned reference tool and its dependencies remain inventoried
by F-329. F-329 owns the final audit of the installed consumer.

## Consumer and provider map

| Consumer | Provider and contract |
|----------|-----------------------|
| Core document callers | Existing public entry points in `tid1500.ts`, `tid2010.ts` and `secondary-capture.ts`. Preserve synchronous return and invalid-input behavior unless the operator explicitly approves a public initialization or API change |
| Folder viewer save, import and rendered export | Same provider as the published package. Preserve identity, references, geometry and captured bytes. Retire the dcmjs import-map path after its consumers are migrated |
| Native callers | Reuse `ocelli-dicom` Part 10 parser, existing object writer building blocks and bounded Rust data types. Keep browser bindings in `ocelli-wasm` |
| Independent verification | Previously released bridge output and an independent reader, using permitted fixtures and tools. Keep the reference package graph separate |

## Ownership, compatibility and approach

Establish the installed-consumer bootstrap contract first. Measure Node,
bundled browser, unbundled browser and folder-viewer startup. The exported
document calls are currently synchronous, including before viewer
initialization. Prove a compatible way to load the codec before use across
those routes before approving the boundary. Do not silently return null for
a missing module or convert the existing exports to promises. If preserving
the current contract is incompatible with the release size or loader model,
give the operator the measured alternatives before changing the public API.

Reuse the existing Rust Part 10 parser, file meta/dataset encoding through
the current dicom-rs object machinery and the Secondary Capture provenance
projection. Add bounded native document readers and writers with the logical
inputs already carried by the TypeScript surface. Validate whole documents
before publishing results. Preserve file identifiers, ordered sequences,
UID and frame references, units, SCOORD/SCOORD3D coordinate semantics, lengths
and pixel padding. Reuse the explicit capture bulk-byte path and existing
settled raster. Keep live render pixels and allocations out of the document
path. A refused or stale request never publishes a partial object.

## Numbered acceptance inventory

| ID | Required evidence |
|----|-------------------|
| AC1 | Native and built WASM implement the same document contracts. Existing callers preserve their types, bootstrap, valid results and invalid-input refusals |
| AC2 | TID 1500 single/grouped fixtures preserve codes, NUM, units, geometry, evidence and order in both legacy-to-new and new-to-independent-reader directions |
| AC3 | TID 2010 single/grouped fixtures preserve titles, IMAGE/WAVEFORM/COMPOSITE roles, frame and SOP references and unrelated-template refusals |
| AC4 | Basic and rendered Secondary Capture preserve exact pixels, dimensions, VRs, padding, pixel aspect ratio and de-identified source references across old and new readers |
| AC5 | Clean packed Core/React install has no dcmjs or adm-zip and imports/runs the real document API. Its package gates detect a reintroduced dependency. Folder viewer save/export/import works without the former dcmjs asset |
| AC6 | Applicable browser startup, tier and Wasm release-size checks pass. Existing rendering and reference harness contracts remain intact |

## Tests and evidence

Reuse `packages/core/src/{tid1500,tid1500-groups,tid2010,secondary-capture}.test.ts`
and `examples/folder-viewer/src/mark-documents.test.ts` as the first
compatibility baseline. At the original S54 design base all 138 tests in
those five files passed. Establish independently produced legacy and valid
reference inputs before changing the implementation, preserve hand-computed
pixel and geometry outcomes, and test malformed inputs and repeated
operations through the published and native entry points. Use approved
anonymised DICOM for product checks and keep patient data out of evidence.
Recheck the packed dependency graph and generated module after the last edit.

## Boundary, tier and documentation

Document import/export applies equally on Tier A, B and C where the existing
caller admits the document. Rendering capability remains independently resolved.
Use bindgen only inside `ocelli-wasm`. Retain the existing explicit capture
boundary. Update D10 via a tracked deviation at approval, then update the
document and TypeScript packaging LLD, release notes and folder viewer setup
as acceptance requires.

## Open questions

The Linux design probe must identify a bootstrap that preserves the
synchronous API for cold Node and browser callers and satisfies package size
and entry-point checks. If that path works, record it and approve the design
with its D10 deviation. If it cannot work, preserve the draft and present the
measured API or initialization alternatives to the operator.
