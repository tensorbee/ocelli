# F-259, Safe JPEG XL JPEG Recompression decoding and showcase workflow

**Status**: approved
**Epic ref**: E38.54
**Sprint**: S50
**Estimate**: 5w

## Normative source, transcribed

`docs/hld/18-codec-registry.md` §21:

```rust
pub trait Decoder: Send + Sync {
    fn transfer_syntaxes(&self) -> &'static [&'static str];
    /// Decode one frame into `out`. Must not allocate.
    fn decode(&self, src: &[u8], desc: &FrameDesc, out: &mut [u8])
    -> Result<(), CodecError>;
}
```

D-21 allows bounded atomic adapter storage for library-owned decode results.
D-28 leaves .111 unavailable on both targets. Record the qualified design
and current availability in D-21 and D-28. Update the availability claim
only after the registered route passes the required evidence.

[DICOM PS3.5 2026e A.4.12](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_A.4.12.html)
describes .111 as “reversible JPEG transcoding” and specifies one Fragment
per frame. [PS3.5 2026e 8.2.15 and Table 8.2.15-1](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.15.html)
distinguish preserving the original JPEG encoding from rendering the JPEG XL
image. The table's .111 rows are:

| Photometric Interpretation | Samples per Pixel | Planar Configuration | Pixel Representation | Bits Allocated | Bits Stored | High Bit |
|---------------------------|-------------------|----------------------|----------------------|----------------|-------------|----------|
| MONOCHROME2 | 1 | absent | 0 | 8 | 8 | 7 |
| YBR_FULL_422, XYB, RGB | 3 | 0 | 0 | 8 | 8 | 7 |

`docs/hld/23-performance-rules.md` §26:

> No allocation in the render loop.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

## What the specification does not cover

The accepted reconstruction provider, decode working-set caps and subset of
original JPEG processes are project decisions. This slice supports reversible
8-bit JPEG Baseline through the existing `.50` decoder. Reconstructed JPEG
with a different process, dimensions, precision or sample count refuses.
Bitmap storage, render transforms and supported JPEG XL general/lossless
decoding continue through their existing owners.

## Problem and reproducer

At S50's base `07c01219`, the codec registry refuses the UID
`1.2.840.10008.1.2.4.111` even for the generated
`syntax/jpegxl_recompression_rgb8.dcm`. The declared scope is a safe,
working registry route that draws the same frame in the folder and remote
worker routes. The existing positive generator in `scripts/corpus_synth.py`
already checks that independent libjxl restores its synthetic source JPEG
bytes exactly. The current tests also pin deliberate non-registration.

The pinned `jxl-oxide` 0.12.6 exposes `JxlImage::reconstruct_jpeg` and the
pinned `jxl-jbr` 0.2.1 is the reached reconstruction crate. The current
registered JPEG XL path strips the container boxes before feeding it. Do not
remove that check from `.110` or `.112`. The existing DHT assertion is only
one barrier. The Brotli writer in the pinned `JpegBitstreamData` grows an
unbounded `Vec` before final length validation. The generic auxiliary box
path also handles compressed metadata outside the grid budget. The latest
published version pair remains the pinned pair at S50 opening. Upstream
[PR 511](https://github.com/tirr-c/jxl-oxide/pull/511) concerns DHT
reconstruction and cannot qualify memory safety by itself.

## Scope, API and compatibility

Add a private concrete recompression decoder in `ocelli-codec` as part of
`register_jpegxl_decoders(&mut Registry) -> Result<(), RegistryError>`.
Keep `Decoder::decode(&self, src: &[u8], desc: &FrameDesc, out: &mut [u8])`
and the existing caller-owned output. Registration validates all three UIDs
before mutating the registry. Decode validates unsigned 8-bit OB and one or
three expected samples against both frame headers before publishing. Reuse
`JpegDecoder::baseline()` on the restored JPEG. Its checked parser verifies
original dimensions, coding process and precision, its decoder caps output
and it writes only after a full successful decode. Describe three-channel
output as RGB/interleaved and monochrome as preserved. The viewer's common
colour owner then skips a second YBR conversion.

Extend `jpegxl_icc.rs`'s checked container walk with a recompression mode.
Collect one complete codestream and exactly one `jbrd` payload, retaining
existing legal fragment padding validation. The supported subset excludes
compressed auxiliary boxes and embedded ICC, EXIF and XMP reconstruction.
Refuse ambiguous inputs, unsupported reconstructed profiles and metadata
the adapter cannot faithfully preserve. Validate the .111 descriptor
against Table 8.2.15-1 before loading the image. Preserve each existing
consumer's normal `InvalidCodestream`, `FrameMismatch`, unsupported-format
and decode error handling. A budget refusal is a codec decode refusal and
must be separately observable in the bound controls. Publish no bytes
before successful JPEG decode.

The operator approved qualification of an exact `jxl-jbr` 0.2.1 vendor
patch. Use `jxl-oxide` 0.12.6 to load only the bare codestream under the
existing image-header preflight and `AllocTracker`. Require a fully loaded,
single normal VarDCT frame. Use `JxlImage::frame(0)` to borrow its `Frame`
through `IndexedFrame`. Pass the independent `jbrd` slice to a new bounded
entry on the vendored `JpegBitstreamData`. Call its `reconstruct` with the
validated frame, empty metadata slices and `JxlThreadPool::none()`, then
write through a capped JPEG byte writer. Add direct exact `jxl-jbr` 0.2.1
and `jxl-threadpool` 1.0.0 dependencies in `ocelli-codec` with default
features off. Keep one graph-wide package identity for `jxl-jbr`, patched
from `vendor/jxl-jbr-0.2.1`. The adapter avoids `JxlImage`'s generic
auxiliary-box processing and does not require a `jxl-oxide` fork.

Before registration, verify the vendored licence files and published
package checksum, record each changed file and hash in `PATCH-PROVENANCE.md`
and extend the standing vendor pin check. Limit source changes to checked
marker/table/index handling, declared-size checks and reconstruction
allocation accounting. Preserve the original dependency API for its
unchanged transitive caller. Independently review the full reachable call
graph on native and wasm, including the original JPEG decode and abort
builds. When the patch cannot satisfy the route's bounds or the no-panic
evidence, registration remains unavailable.

### Ownership and commit

| Resource | Owner and limit | Commit or release |
|----------|-----------------|-------------------|
| Caller input and descriptor | Existing native and wasm owners. Encoded frame at most 16 MiB and descriptor output at most 8 MiB | Borrow for one decode and keep the exact frame identity |
| Codestream preparation and JXL grids | Recompression decoder. At most 16 MiB for all held codestream input copies and `min(26 * output_len, 64 MiB)` for tracked grids | Drop scratch when staging fails or after the JPEG byte stream is complete |
| Reconstruction data and workspace | Recompression decoder. At most 8 MiB cumulative Brotli output and 24 MiB live working storage outside the separate codestream, grid and JPEG-output budgets. Count untracked image parser buffers, reconstruction vectors, Brotli state and coefficient/scan scratch at their actual lifetime overlaps | Reject before an over-budget allocation or write. Release the image and reconstruction context before baseline JPEG decode |
| Reconstructed JPEG and baseline scratch | Capped JPEG writer at most 16 MiB. The second phase permits at most 64 MiB of JPEG decoder and output scratch, including internal coefficient or scan storage | Reconstructed bytes stay private until the existing baseline decoder qualifies and publishes the complete output |
| Published pixels | Existing decoder output contract and viewer frame generation | Commit only on successful decode and current consumer generation. Refusal preserves caller output and cannot publish stale pixels |

The maximum codec-owned live scratch is 128 MiB for phase one and 80 MiB for
phase two. These are product limits for the baseline subset, excluding the
caller's borrowed input, caller output and existing worker residency. The
16 MiB input and 8 MiB output ceilings stay below the worker's existing
64 MiB DICOM staged body ceiling. The grid ratio follows the original
JPEG XL adapter with an absolute cap specific to .111. Decoder and
reconstruction owners enforce the limits at allocation and copy sites with
fallible allocation and checked arithmetic. The bounds must cover any
internal allocation that happens before declared-size checking. Verify
configured caps, actual peaks and independent boundary fixtures before
enabling registration. Native panic interception and wasm retry cannot
qualify an aborting path.

## Consumers and evidence

| Consumer | Shared provider | Observable policy |
|----------|-----------------|-------------------|
| Native local folder and oracle candidate | Folder `preview.rs` registry and native oracle `produce.rs` registry | Local canonical canvas draws the restored JPEG. Oracle candidate outcome and reference availability remain separate |
| DICOMweb showcase and the library worker | `ocelli-wasm/src/decode_support.rs::build_registry` | Production stage admits the UID. A wrong or malformed payload refuses the decode, and the prior valid publication cannot become the requested frame |
| Existing .110/.112, baseline JPEG and other syntax callers | Their current modes in the same registry | Continue to use established container, colour and output policy |
| F-202 AC8 stage-refusal browser test | `examples/folder-viewer/tests/browser/worker.mjs` | Replace the former .111 fixture with synthetic JPEG 2000 Part 2 multi-component lossless UID `.92`, recognized by the parser and absent from Ocelli's codec registry. Retain the stage code and before/after-settlement checks. Separately exercise malformed registered .111 at the real decode phase |

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Permanent observation | Wrong implementation rejected | Stage |
|----|--------------------------------|-----------------------|-------------------------------|-------|
| AC1 | Valid synthetic .111 on native folder and DICOMweb worker paths, colour and monochrome | Extend `crates/ocelli-codec/tests/jpegxl.rs` and browser `worker.mjs` with `f-259-primary` observations on real canvases. Pin original JPEG bytes and independently checked libjxl reconstruction, then compare exact bytes before baseline decode. Check asymmetric colour and luminance samples against the companion .50 frame | A JPEG XL raster decode, silent output conversion twice, or a detached demo | implementation and integrated |
| AC2 | Malformed or truncated reconstruction refuses atomically, including the known DHT refusal case, over-budget input and dimension mismatch | `jpegxl.rs` release codec cases and built `pkg-decode` through `worker.mjs`, with a separate bound control at each aggregate/phase limit. Check exact-limit versus one-byte-over under a reduced test cap, retained native output sentinel, and that refusal precedes allocation or publication. Qualify an admitted large synthetic frame and record actual working-set peak | A native-only handler, unbounded intermediate expansion or partial caller write | implementation and integrated |
| AC3 | .110, .112 and .50 retain existing semantics and independent reference values | Existing JPEG XL, registry and JPEG tests on native and wasm. Portable suite uses the same provider pin | Unrelated syntax begins passing boxes to the reconstructor or changes conversion | implementation and integrated |
| AC4 | Malformed registered frame after a valid publication, then valid retry, plus stale source selection | Extend `worker.mjs` with `f-259-refusal-retry`: observe refusal and actual canvas generation, absence of stale publication and restored healthy draw. Keep F-202's own before/after-settlement stage controls | Previous or stale bytes are announced as the requested frame | integrated browser |
| AC5 | Existing mono, colour, ICC, viewport and annotation routes continue working | Permanent viewer and worker suites on the staged integration tree | Narrow codec change breaks unrelated consumer state | integration |
| AC6 | A, B and C use the same library decode when their stack renderer is available | Native local proof and built wasm worker proof, with actual or declared forced tier disposition recorded in the showcase matrix | Tier-dependent pixel decoding or an invented fallback | integrated and external where applicable |
| AC7 | More and Use describe the actual route and named limits | F-262 inventory, README/LLD and version-scoped reference observations | A codec registration passes for a user-visible workflow without canvas proof | integration |
| AC8 | Measure release decode on the new route and changed common path | Run focused decode instrument before and after any shared codec-path change. Include the permanent .111 workload and peak allocations as observed. Re-run applicable standing viewer subjects for changed viewer hot paths | Debug timing, omitted auxiliary allocation or changed baseline claimed as improvement | release acquisition |

## Dependencies, verification and documentation

F-229, F-239, F-244 and F-245 are complete. Own `crates/ocelli-codec`
JPEG XL code/tests, approved dependency and pins, generated synthetic
fixture code, and the F-202 worker test affected by the old fixture. The
codec registry and decode worker consumers share source across the sprint,
and viewer, corpus and browser evidence must be acquired serially. Run
`bin/ocelli.sh check ocelli-codec`, focused codec and registry tests, the
`bin/ocelli.sh wasm-decode`, the real `worker.mjs` browser check after its
production artifact and viewer build, applicable benchmark controls,
dependency/source gates and the final staged feature profile. Check the
existing decode wasm size ceiling with the release artifact. Any change to
that ceiling needs its own measured, reviewed decision.

Apply verified capability text in README, Use, More, `docs/lld/codecs.md`,
`docs/lld/feature-availability.md` and `docs/SOURCE-POLICY.md`. Preserve the
5.8.2 reference's absent JPEG XL row, while refreshing its candidate-side
description. The S50 D-11 comparison determines what the newer reference
does. Appendix B's relevant row is STACK. This slice adds a decode capability
within that viewport and claims no new tool, event or adapter parity.

Wasm binding ownership stays in `ocelli-wasm`. No reconstructed bytes or
pixel buffers cross the public wasm/browser boundary. No new unsafe or
render-loop allocations are planned. Tier A WebGPU, Tier B WebGL2 and Tier C
CPU all reuse the same decode provider in their supported stack routes.

## Open questions

None. The operator approved qualifying the exact pinned vendor patch in the
S50 design round. Implementation and independent qualification evidence
remain open acceptance work. Keep .111 unavailable until those checks pass.
