# F-145, ICC colour management pipeline

**Status**: approved
**Epic ref**: E35.3
**Sprint**: S78
**Estimate**: 10w

## Normative source, transcribed

HLD [section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> **ICC colour management is a correctness requirement.** A real pipeline stage after the LUT chain: scanner RGB → CIEXYZ → sRGB via the embedded profile.

HLD [section 18](../../docs/hld/15-lut-chain.md#18-the-lut-chain) stage 4:

| Stage | From → To | Source |
|-------|-----------|--------|
| 4. Palette / ICC | Display → RGB | Palette colour LUT, or the display colour pipeline |

Existing VOI formulas from section 18.2. This story adds colour
management and leaves these earlier stages intact.

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

Section 18.3 fixture input and exact output columns:

| Input (HU) | LINEAR | LINEAR_EXACT |
|------------|--------|--------------|
| −160 | 0.000 | 1.594 |
| 40 | 127.819 | 127.500 |
| 240 | 255.000 | 255.000 |
| −60 | 63.910 | 63.750 |

DICOM [PS3.3 C.8.12.5](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.5.html)
places the slide profile inside the Optical Path Sequence item.
[PS3.3 C.11.15.1.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.15.html)
defines RGB input and XYZ or Lab PCS. For this route, a top-level profile
cannot stand in for an optical-path profile. The DICOM JSON attribute can
carry inline bytes or a BulkDataURI, per
[PS3.18 F.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part18/chapter_F.html).
[ICC.1:2022](https://www.color.org/specification/ICC.1-2022-05.pdf)
defines header/class validation, input intent selection, the pipeline
order and the distinctions between legacy and modern PCS encodings.

## What the specification does not cover

Deliver through the S77 whole-slide route and the existing local and DICOMweb stack workflows.
Include the existing matrix/TRC subset and RGB input lookup profiles
using the standard 8-bit and 16-bit table types and the v4 A-to-B LUT
type. Admit only understood PCS, stages, channel shapes and intents.
Implement in Rust without a shipped colour-management dependency.
ICC.1:2022 sections 9.2.1 to 9.2.3 and 10.10 to 10.12 define the
input tags and table pipelines. Select a supported input transform
for the declared rendering intent and refuse profiles whose selected
transform needs an unimplemented process or absolute adaptation.
Use the installed Little CMS command-line converter as an independent
instrument. Route stack frames through the same supported transforms on the native and Wasm paths.

Carry the metadata profile per SOP and selected optical path. Accept
inline bytes or a bulk profile from the configured archive origin with a
4 MiB response limit and redirects refused. Keep profile acquisition lazy
and scoped to an admitted source. Unmanaged output for an absent or
refused profile is disclosed in Inspect and on the slide status when
that condition affects a visible tile, consistent with D-30.
Grayscale slides continue through their existing path.

## Problem and reproducer

Open a synthetic S77 slide with an optical-path ICC profile which
changes the colour of a non-neutral device RGB patch. At S77 the
visible patch carries the original channel values, and neither the
path's profile nor a refusal is surfaced. F-240 can transform matrix/TRC
profiles at the stack colour stage, while its parser intentionally
refuses lookup profiles and does not supply the S77 slide route.

## Scope, API and compatibility

Extend the stage-4 arithmetic in ocelli-pixel and expose a bounded
slide RGB conversion entry point. Keep the existing parse and transform entry points for stack callers. DICOM JSON path metadata
makes the profile representation available only for the selected
SOP/path. An immutable session transform produces display sRGB before
the frame is admitted to the display cache. The browser route draws the
result in the sRGB canvas colour space. Keep F-144's frame-only pixel
retrieval and its existing Navigate controls.

## Consumer and provider map

| Consumer | Concrete provider | Caller policy | Observable result |
|----------|-------------------|---------------|-------------------|
| Slide series admission | ocelli-dicom slide metadata | Read Optical Path Sequence evidence by SOP and path | Scoped profile declaration |
| Slide frame admission | Folder viewer native route and ocelli-pixel | Validate representation and apply the path transform once | sRGB RGB bytes or raw bytes with an explicit disposition |
| Slide canvas and Inspect | Folder viewer slide controller | Publish only the latest camera plan and its visible tile dispositions | Displayed colour and accurate applied or unmanaged status |
| Native and Wasm stack | Existing F-240 colour stage | Admit supported lookup profiles through the existing colour stage | Managed colour or explicit refusal |

## State transitions and invariants

Bind profile bytes and decisions to a live slide reservation and an
admitted SOP/path before admitting any tile that uses them. Distinguish
missing, refused and applied profiles. An older request cannot publish a
newer source's profile or tiles. Use the same admitted transform and
disposition for fresh and cached frames. Different SOPs may declare
different profiles for the same proven optical channel. Evaluate each
tile with its own declaration. Reopening or retrying a profile creates
a new source identity.

## Ownership, commit and recovery

The browser acquires remote bytes for the configured origin. The Rust
viewer owns profile validation, conversion and the display cache.
Compile a profile once per relevant source identity and settle it
before admitting affected tiles. Malformed, unsupported and failed
retrieval outcomes never carry the applied status. Cache the settled
disposition with the display bytes. Limit raw and compiled profile residency to
16 MiB per source, separately from the existing 32 MiB tile cache.
Apply the transform at frame admission with a bounded destination of
the original nominal RGB byte length. Preserve camera/source cancellation.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|----|-------------------------------|--------------------|--------------------------------|-------|
| AC1 | An RGB WSI frame with selected-path matrix/TRC data shows managed colour | Actual Chromium Open whole slide and sRGB patch, compared with independently derived expected values | Device RGB bypass or reading the top-level profile | Feature |
| AC2 | Legacy and modern RGB lookup profiles map asymmetric patches through XYZ and Lab as declared | Rust fixtures and independent `transicc` runs with recorded intent, PCS encoding and samples | Wrong channel order, table precedence, encoded PCS range or repeated transfer function | Feature |
| AC3 | Two resolutions have distinct profile declarations for the same optical channel | Actual Navigate Zoom and Fit assert the exact canvas output for both levels and a cached revisit | Reusing the wrong SOP's profile or applying it twice | Feature |
| AC4 | Inline and bounded same-origin bulk profile declarations resolve, wrong origin and malformed responses refuse | Chromium archive trace and Inspect state | Whole instance download, untrusted remote URL, cross-source profile reuse or silent failure | Feature |
| AC5 | Missing or refused profile and abandoned source | Browser fixture checks disposition, visible pixel samples and a current-source retry after stale work | An unmanaged tile labelled managed or an old source repaint | Feature |
| AC6 | Existing stack colour and browser oracle routes run with supported lookup profiles | Existing native, Wasm, package and equipped browser tests plus standard 74 judged-view comparison | Unrelated colour or device regression | Sprint |

## Approach

Keep ICC arithmetic in ocelli-pixel and the slide carrier in
ocelli-dicom. Extend the native slide session in the Folder viewer to
resolve path profiles and compare frame-cache identity and
disposition. Extend the existing browser whole-slide route, More
inventory, Use, README and Chromium evidence. Encode final display
samples with the existing sRGB transfer. Keep legacy Lab and v4 Lab
encoding rules separate where the specification requires it.

## Dependencies, write ownership and resources

F-240 supplies matrix/TRC and sRGB, F-271 records independent matrix
evidence, and F-144 supplies frame retrieval and caching. They are
complete. The operator approved F-240 and F-144 as the practical
prerequisites. The imported E4.9 reference remains recorded as an
audit finding. One serial story owns product,
tests, sprint ledgers and the equipped browser.

## Verification and evidence reuse

Use generated ICC fixtures and solid or asymmetric synthetic RGB
frames. Record version and invocation for the installed `transicc`
tool, verify known patch points independently of the implementation,
and investigate discrepancies against the existing F-240 one-code
comparison rule. Prove the colour route's RED and GREEN by a semantic
mutation. Use the agreed equipped Chrome `159.0.8154.113`, the existing
release Folder viewer and the WADO frame fixture. Verify the exact
staged tree with the feature floor and corpus, then all sprint gates
and the complete reference comparison. The standard paired
comparison does not measure profiled slide colour. Record release
size and repeat-pan timing if a product size or speed claim is made.

## Boundary and tier

- wasm-bindgen stays in ocelli-wasm.
- The slide route adds no Wasm transfer and uses its existing Canvas 2D surface.
- Profile parsing and conversion happen during source or frame admission.
- No unsafe code is needed.
- Tier A, B and C use the same independent native slide route.
- Verify the shipped stack Wasm path and retain explicit unavailable GPU ICC dispositions under the existing tier policy.

## Tests

| Category | Evidence |
|----------|----------|
| Fixture | ICC.1:2022 device-to-PCS tables, normative encoding and independently computed sRGB patches |
| Refusal | Size, element scope, unsupported intent, path mismatch, malformed profile and bulk response refusal |
| Browser | Actual slide, Navigate, Inspect, profile per SOP, cache revisit and stale-source recovery |

## Parity surface covered

Appendix B Viewport types, WHOLE_SLIDE. The comparator has no paired
profiled slide observation.

## Deviations

D-30 records existing unmanaged display dispositions. The approved scope
must state which profile carriers and routes can now apply colour.

## LLD impact

Update DICOM ingest, DICOMweb and the pixel-pipeline description.

## User-facing documentation impact

Update README, Use, More and the changelog with supported slide profiles
and the observable Inspect disposition.

## Open questions

Resolved in the S78 design round. The operator approved F-240 and F-144
as the practical prerequisites and chose whole-slide and stack delivery.
