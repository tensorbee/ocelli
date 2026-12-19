# F-330, Replace Ocelli's direct dcmjs usage with Rust and WebAssembly DICOM document support

**Status**: approved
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

## Bootstrap and ownership

Build a document-only release module from `ocelli-wasm` with the existing
DICOM crate and without either renderer. Ship its generated bytes and the
matching synchronous bindings together in Core. Generate them before source
tests and packaging from a clean checkout. Keep them out of Git. Include
the compiled dependency notices, check the bytes against the build, and
measure raw and compressed sizes separately from the rendering budgets.

On the first document operation, decode the embedded bytes and call
`initSync` once per realm. Cache only a fully initialized instance. A
loader failure surfaces as an initialization error and permits retry.
Keep the loader outside the malformed-document catch. Importing Core or
creating a view must not instantiate the document module. Exercise cold
calls in Node, a bundled app, an import-map app and the release viewer.
Keep public declarations and the synchronous nullable return types.

The viewer's hashed page policy currently blocks Wasm compilation.
Allow `'wasm-unsafe-eval'` only on the page that calls the document
codec, retaining its script hashes and existing worker policies. Keep
the help pages strict. Require the document call to fail under a test
policy missing that permission. Retest tampered inline scripts and
JavaScript evaluation refusal. Use the same packaged code for all callers.

The Rust API owns Part 10 and document validation. Preserve byte offsets,
bounded allocation, sequence depth, item counts, character sets, deflated
input and missing versus unread text. Pass bulk bytes outside JSON.
Validate nested values before coercion. Return an owned result that remains
valid after memory growth and a second operation. On rejection, drop all
temporary state before retry. A refused call between two valid calls must
neither mutate prior results nor expose stale data. Capture tests compare
every channel and the final odd-length pad independently.

## Verification ownership

F-330 owns the Core and viewer document path, generated artifact, package
guard and removal of the legacy runtime dependency. F-329 audits the
resulting installation and independent tools. The second lane records
synthetic legacy expectations before replacement. Compare old writes to
new reads, and new writes to an independent reader, including evidence
order and frame identity. Mutate an encoded field, a pixel and the packed
dependency graph separately to demonstrate detection. Check Appendix B's
SR TID 1500 adapter row through the public package and the viewer.

## LLD impact

Update `docs/lld/public-api.md`, `docs/lld/key-object.md`,
`docs/lld/typescript-packaging.md` and the viewer policy references that describe the loader.

## Design probe, 2026-12-18

On Linux at bd01dfe4 the five existing suites passed all 138 tests.
The installed dependency is dcmjs 0.52.2. The release folder viewer
served the page in Chrome 159.0.8154.112. A Playwright route supplied
the existing checks module and its matching bindings as a stand-in.
The probe called `ocelli_version()` twice and required the same string
synchronously, using the named `initSync({module: bytes})` on first use.

The 709553-byte module produced a 947734-byte minified esbuild ESM
bundle, 407136 bytes gzip. A single cold run measured import and
first call separately using performance.now, in milliseconds. Node
24.23.0 took 4.6 and 5.3 with Buffer decoding. The bundled and separate
ES modules on the viewer page took 43.3 and 5.9, and 39.2 and 5.7,
respectively, using Uint8Array.fromBase64. Navigation took 233 and
198 ms. These observations establish loader feasibility only. Check
the actual built module, notices, packed exports, first-call timings
and viewer workflows again at acceptance. The existing page policy
refused the compile and adding only the Wasm keyword allowed it.

## Legacy compatibility notes, 2026-12-18

The legacy writer omitted the root content item's Value Type. PS3.3 C.17.2
requires `CONTAINER` on the root of an SR content tree, so the Rust writer
emits it. The legacy reader accepts the new bytes. The legacy probe's only
writer-semantic differences are that attribute on the three single-value
TID 1500 fixtures, with no reader or old-reader failure.

The legacy document reader accepts a deflated Part 10 stream whose compressed
stream is not padded to an even length. The document reader keeps that
behaviour, while the imaging `parse_part10` path remains strict about PS3.5
A.5's required pad. A deflated document with a named Specific Character Set
is read as unread groups, matching the legacy reader, rather than refused.

The basic Secondary Capture writer keeps the legacy pixel acceptance, so a
4096 by 2049 raster round-trips. Only the rendered capture keeps the
8,388,608-pixel bound. The basic raster is capped at 64 MiB, and the data set
carries one MiB of headroom so the reader can read back every raster the
writer accepts. The Part 10 file is capped at 66 MiB before it crosses to
Wasm, and a writer refuses any output its reader would refuse.

## Deviations

D-42 scopes the operator's replacement of D10 to Ocelli's three
document families. The independent reference stays pinned.

## Open questions

None. Preserve synchronous cold calls. Keep build or CSP failures
observable even when a malformed input would normally return null.
