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

The initial approval covered the exact `jxl-jbr` 0.2.1 vendor patch. The dated
qualification decisions below cover the expanded scope. Load only the bare
codestream under the image-header preflight and `AllocTracker`. The private
qualification control used `JxlImage::frame(0)` through `IndexedFrame`.
Evaluate the pinned `jxl-frame` bundle and bounded feed for the final .111
route to avoid the high-level reader's input staging. Require a fully
loaded, single normal VarDCT frame. Pass the independent `jbrd` slice to
the bounded entry on the vendored `JpegBitstreamData`. Call its
`reconstruct` with the validated frame, empty metadata slices and
`JxlThreadPool::none()`, then write through a capped JPEG byte writer.
Use direct exact `jxl-jbr` 0.2.1 and `jxl-threadpool` 1.0.0 dependencies
in `ocelli-codec` with default features off. Keep one graph-wide identity
per package and retain `jxl-oxide` 0.12.6 for the ordinary .110/.112 route.

Before registration, verify the vendored licence files and published
package checksum, record each changed file and hash in `PATCH-PROVENANCE.md`
and extend the standing vendor pin check. Limit source changes to checked
marker/table/index handling, declared-size checks and resource accounting
within the dependencies listed in the qualification decision below. Preserve
the original dependency API for unchanged callers. Independently review the full reachable call
graph on native and wasm, including the original JPEG decode and abort
builds. When the patch cannot satisfy the route's bounds or the no-panic
evidence, registration remains unavailable.

### Qualification decision, 2026-12-05

The operator selected “Expand the qualification scope” after the Mac
checkpoint showed that the original `jxl-jbr` patch could not enforce all
allocation bounds on its own. The scope adds the exact already resolved
`jxl-grid` 0.6.2, `brotli-decompressor` 5.0.3 and `jpeg-decoder` 0.3.2
packages to the authorized `jxl-jbr` 0.2.1 patch. Keep one graph-wide
identity per package. The other dependency versions and patch scope stay
as approved.

| Provider | Permitted change and required boundary |
|----------|--------------------------------------|
| `jxl-grid` 0.6.2 | Charge the checked aligned size before reservation. Use fallible backing allocation and refund the full charge on an allocation refusal or drop. Qualify padded size and overlap, including reconstruction grids on the same tracker as frame grids. |
| `brotli-decompressor` 5.0.3 | Own the live decoder state and output separately, and return a named limit or allocation refusal before using a rejected reservation. Preserve the streaming API and validate completion. |
| `jpeg-decoder` 0.3.2 | Bound the JPEG phase's simultaneously live buffers, including MCU row, coefficient, scan and plane storage and final output. Preserve existing baseline JPEG entry point, profile validation, outputs and caller publication behavior. |
| `jxl-jbr` 0.2.1 | Account for headers, auxiliary output and reconstruction workspace under the original separate limits. Refuse unsupported marker, table and scan state before use and pass the existing grid tracker to the reached reconstruction allocation sites. |

Verify the published archive checksum, version and both original notice
files where supplied. Retain the original files' inventory and record all
changed source hashes in each patch provenance record. Extend the standing
vendor pin and unsafe-count audits to the exact vendored copies, preserving
any existing audited dependency code and adding no unsafe code. Keep
ordinary .110/.112 and baseline JPEG consumers on their existing public
routes and qualify their unchanged behavior with the standing controls.

Test each live budget at its exact required byte count and one byte short,
including failure before allocation or publication and release or rollback
after refusal. Check configured and actual aggregate peaks. Qualify the
reached paths on native, including the release abort build, and using the
actual built wasm worker. The 8 MiB output, 8 MiB decompressed auxiliary
output, 16 MiB input and reconstructed JPEG limits, 24 MiB working storage,
64 MiB tracked grid maximum and 64 MiB baseline phase scratch limits below
remain in force. Keep .111 unavailable until all bounds and correctness
evidence and independent review qualify the route. Further dependency
patches or altered limits require a new design decision.

### Parser qualification decision, 2026-12-05

The operator selected “Expand the S50 qualification design again” after the
checkpoint identified non-grid allocation owners that the high-level API
cannot account for before allocation. The decision adds exactly these
already resolved packages to the preceding approval.

| Provider | Permitted change and required boundary |
|----------|--------------------------------------|
| `jxl-image` 0.13.0 | Charge and reserve reached image metadata storage fallibly before allocation. Keep the controlled image header on the same workspace allowance as the frame and reconstruction owners. |
| `jxl-frame` 0.13.3 | Charge frame header, table-of-contents and group descriptor storage at their respective lifetimes. Account for the encoded payload copies alongside the existing grid tracker and input-copy cap without double charging. |
| `jxl-vardct` 0.11.1 | Charge retained matrix and pass-order tables plus temporary construction storage against the existing shared workspace. Derive exact requests with checked arithmetic. |
| `jxl-coding` 1.0.1 | Charge reached entropy state, context maps and permutation workspace before allocation. Release the charge when its owner drops. |

Prefer the direct `Frame` route if it can use the original image header,
byte alignment and transform parsing, frame geometry and complete payload
checks without an additional dependency patch. Validate the coded geometry
before allocating grid data or loading group payloads. Account for any
metadata allocated during header or table-of-contents parsing through the
shared workspace at its allocation site. A geometric upper bound guides
admission and cannot substitute for checked, fallible reservation. Keep
the high-level `jxl-oxide` dependency at its standing identity and public
behavior. Additional dependency changes require another design decision.

Preserve each original published archive hash, notice, file inventory and
exact package identity. Record each changed source hash and extend the
standing vendor and unsafe audits. Add no unsafe code. Retain the phase-one
128 MiB and phase-two 80 MiB maxima, the individual limits below, native
release abort and actual wasm worker verification, and exact-cap success
and one-byte-short refusal controls. The .111 UID stays unavailable until
the complete bounded route and its consumers qualify under independent
review. The existing .110/.112 and baseline JPEG consumer controls remain
required.

A positive progressive reconstruction control may use only a newly
generated synthetic image and its original progressive JPEG and JPEG XL
pair, with no optional ICC, EXIF or XMP. Record the generator source or
commands, exact approved tool versions, both content hashes, a verified
progressive marker and scan count, and exact reconstructed-byte equality.
The progressive control exercises the shared reconstruction workspace.
The admitted .111 output profile continues to require baseline JPEG.

### Modular qualification decision, 2026-12-05

The operator approved adding exactly the already resolved
`jxl-modular` 0.11.3. The raw VarDCT quantization matrices used in
JPEG reconstruction reach this decoder for their three channels.
The existing tracker covers the aligned sample grids. Additional
modular metadata and decoder clones require allocation ownership at
their own sites. The released package archive must match the lock
SHA-256 `2a2f045b24c738dd91d482be385512b512721ae08a671bd4b27bf1c47f215235`.
Preserve both published notices, the original file inventory, the
source revision and one exact graph-wide identity. Record every patch
digest and preserve the existing audited unsafe blocks. Add no unsafe
code.

Charge reached channel descriptors, subimage and transform metadata,
MA tree construction, temporary lists and decoder state against the
shared 24 MiB reconstruction workspace. Aligned grids continue to use
the separate grid allowance. Check dimensions and capacity before
reserving. Hold the charge with each retained owner and account for both
capacities during a replacement. A controlled decoder clone must
independently reserve its mutable history and any deeply copied maps.
Shared immutable state keeps its charge until the final owner drops.
Preserve the existing ordinary decoder entry points and keep ownership
checks in the private controlled caller until qualification.

Use the existing synthetic positive baseline, progressive and
multi-group controls. Check exact reconstruction, exact-cap admission,
one-byte-short refusal, release after failure and combined peak accounting.
Exercise the reached controlled clone paths and overlap with grid charges.
Keep the original phase limits, standing .110/.112 and baseline JPEG
consumer checks, native release abort check and actual built wasm worker
requirements. The .111 registration and public capability claims remain
unavailable pending complete qualification and independent review.

### Ownership and commit

The operator approved qualification of reusable tracker slots on
2026-12-06. The controlled route uses eight process-local pairs of
preallocated counters. Each pair keeps the existing working-storage
and grid limits independent. Its trackers and all derived allocation
handles must release the pair before another reconstruction can claim
it. A ninth simultaneous claim reports a typed busy refusal before
reconstruction work begins. Ordinary decoder callers keep their
existing independently allocated trackers.

Test concurrent claims, independent balances, cancellation or failure
after a partial charge, retained handles, and reuse with different
limits. Record the static footprint and exact native and wasm artifact
sizes. The per-frame limits and requirements for public worker and
independent verification still apply.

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

### Shared Brotli engine qualification

The operator approved qualification on 2026-12-06 after the private
registry build exceeded both standing decode module size limits. Keep
`brotli-decompressor` 5.0.3 and `jxl-jbr` 0.2.1 at the existing pins.
Use one concrete Brotli stream engine for the ordinary streaming entry
point and the complete checked reconstruction payload. Keep the public
ordinary writer and dictionary entry points and their auto traits.
The checked caller must be able to refuse backing allocation, retain
the exact charge for its lifetime, and return that charge on release.
The independent auxiliary-output cap and exact input consumption stay
in force. No new dependency or unsafe code is needed for this design.

Compare ordinary streaming and checked decoding against their earlier
controls. Retain the one-byte-short cases, exact reconstructed JPEGs,
release-abort and actual worker evidence. The qualification measures
both raw and gzip release output under the existing limits. The
production registry keeps its current availability until the entire
route has passed the checks and independent review.

### Shared phase-one account and lazy Checks module, 2026-12-06

The operator approved both the shared account and the lazy conformance
module. Every live phase-one backing allocation must debit a common
128 MiB account as well as every applicable component admission rule.
Retain the existing 16 MiB prepared input, 64 MiB grid maximum and
descriptor ratio, 8 MiB auxiliary, 24 MiB workspace and 16 MiB JPEG
writer limits. Price the actual backing allocation once in the common
account even where the allocation must satisfy two component rules.
Check both reservations before allocating and refund both on refusal
or drop. Reuse the bounded tracker-slot lifecycle. Exit phase one
before starting the baseline decoder and retain the existing 80 MiB
phase-two maximum. The reconstructed JPEG stays charged to its live
owner through the phase handoff.

Qualify the common account through valid representative reconstruction
with the existing component rules and with a reduced test-only total.
Observe exact-total admission, one-byte-short refusal before the
rejected allocation or publication, preserved output, refund, and
same-slot retry. Report the measured simultaneous peak and checked
component limits for native and actual release WASM. Run the existing
phase-two and ordinary codec comparisons as separate controls.

Move the browser Checks path out of the shipped decode WASM into its
own module when the reader first asks for Checks. Native checks and
the browser controls retain the established reports, envelope and
bounded completion. A local request uses its existing File ownership.
A remote request uses observations from the exact accepted parsed
instance, with the same study, series, instance and generation.
The handoff carries the bounded information needed for the report
while the decode owner keeps the accepted source. Exercise no extra
WADO fetch, no duplicate full remote body and no second Part 10 parse
of the remote input. Preserve stale, release, unavailable-asset and
independent image display behavior. The optional module must fit
the established lazy delivery rules. Record its independent release
size and qualify the existing render, decode and volume package
limits and cold request behavior on the combined candidate.

The operator's instruction to skip cybersecurity work limits new
qualification to ordinary valid inputs, functional admission and
publication, and resource limits. Use valid over-budget inputs and
valid source or descriptor mismatches for typed refusal and recovery.
The existing DHT and malformed-frame reproducer rows are historical
design scope outside the operator-approved qualification in this run.
Identify any retained external obligation separately. Keep production
.111 unavailable until the authorized source, existing gates,
functional browser controls and independent review qualify together.

### Lazy remote waveform module, 2026-12-06

The operator approved qualifying a separate remote waveform module after
the combined release decode build with lazy Checks and the private .111
route measured 2,554,834 raw bytes and 1,100,055 gzip bytes. Preserve the
standing 2,551,302 raw and 1,092,972 gzip limits. A removal-only trial
left 860 gzip bytes for a waveform handoff. Measure the real replacement
on the combined release tree before adoption.

Load the waveform preparation module on the existing remote waveform
path. Keep the accepted study, series and instance and the current
selection generation bound to the resulting WFM1 record. Preserve exact
samples, parse count, source and record release, report availability,
named refusals and retry. The remote probe must show one WADO body and
one Part 10 parse, without a second full remote body backing or a second
parse. Bound the projected source and record ownership across the
handoff. Preserve the existing native local waveform path, and verify
that ordinary remote image and Checks paths retain their results and
avoid loading the waveform asset. Record the optional release module's
own size and actual browser workflow on the exact combined build.

### Shared remote compressed colour layout, 2026-12-06

The operator approved qualifying the shared decode layout correction.
The approved synthetic .111 instance and its original .50 companion
declare YBR_FULL_422. Both passed staging and refused at decode in the
tentative browser build. The standing browser build also refused the
unchanged .50 companion. The actual native viewer returned identical
RGB bytes for both original Part 10 files.

Use the decoder-reported photometric and sample layout for unpacking and
accounting for its output. Keep the parsed source metadata, source
identity and declared input layout available to the decoder and other
source readers. Let the existing colour transform consume the decoded
layout so an RGB-returning decoder does one conversion. Preserve the
existing paths for unchanged layouts, including native and preserved
YBR samples, colour profiles, overlays and monochrome. Resolve the
output layout before counting samples. The native pair layout rejects
odd columns, while the compressed image carries an independent JPEG
layout and may have an odd width (PS3.3 C.7.6.3.1.2 and PS3.5 Table
8.2.15-1). The 7 by 3 synthetic companion pair has a real 4:2:2 JPEG
sampling grid and independently restored original JPEG bytes. Do not widen
the declared storage, release byte or visual comparison limits.

Qualify the unchanged manifest pair through the actual built DICOMweb
worker and canvas, recording exact byte equality to its .50 companion
with the established local baseline. Separate the ordinary .50 baseline
refusal, the corrected shared route, and .111 qualification. Run the
existing compressed-colour and other common-route controls on the combined
release. Keep production .111 unavailable until the authorized checks
and independent review qualify together.

## Consumers and evidence

| Consumer | Shared provider | Observable policy |
|----------|-----------------|-------------------|
| Native local folder and oracle candidate | Folder `preview.rs` registry and native oracle `produce.rs` registry | Local canonical canvas draws the restored JPEG. Oracle candidate outcome and reference availability remain separate |
| DICOMweb showcase and the library worker | `ocelli-wasm/src/decode_support.rs::build_registry` | Production stage admits the UID. A wrong or malformed payload refuses the decode, and the prior valid publication cannot become the requested frame |
| Existing .110/.112, baseline JPEG and other syntax callers | Their current modes in the same registry | Continue to use established container, colour and output policy |
| F-202 AC8 stage-refusal browser test | `examples/folder-viewer/tests/browser/worker.mjs` | Use a valid synthetic transfer syntax that the parser recognizes and the image registry leaves unavailable. Retain the existing stage code and before- and after-settlement checks. Exercise the admitted .111 descriptor refusal separately at decode |

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Permanent observation | Wrong implementation rejected | Stage |
|----|--------------------------------|-----------------------|-------------------------------|-------|
| AC1 | Valid synthetic .111 on native folder and DICOMweb worker paths, colour and monochrome | Extend `crates/ocelli-codec/tests/jpegxl.rs` and browser `worker.mjs` with `f-259-primary` observations on real canvases. Pin original JPEG bytes and independently checked libjxl reconstruction, then compare exact bytes before baseline decode. Check asymmetric colour and luminance samples against the companion .50 frame | A JPEG XL raster decode, silent output conversion twice, or a detached demo | implementation and integrated |
| AC2 | Valid encoded sources that exceed an approved allocation bound or disagree with the declared frame descriptor refuse before the rejected allocation or publication. Preserve the accepted output | Release codec and built WASM cases cover separate aggregate and component limits, exact-limit and one-byte-short admission, untouched caller output and same-slot retry. Record the admitted large valid fixture and its simultaneous working-set peak | Unbounded intermediate expansion, partial caller write or an allocation after a bound refusal | implementation and integrated |
| AC3 | .110, .112 and .50 retain existing semantics and independent reference values | Existing JPEG XL, registry and JPEG tests on native and wasm. Portable suite uses the same provider pin | Unrelated syntax begins passing boxes to the reconstructor or changes conversion | implementation and integrated |
| AC4 | A valid JPEG XL source whose encoded dimensions disagree with the declared frame refuses after a valid publication. The earlier canvas stays visible, a valid retry draws and superseded source replies stay retired | Observe named decode refusal, unchanged prior canvas, absence of a renderer settle for the refused source and the healthy retry. Retain F-202 stage recovery controls separately | Previous or stale bytes are announced as the requested frame, or a valid retry stays refused | integrated browser |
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

Wasm binding ownership stays in `ocelli-wasm`. The original JPEG stays
inside the decoder. The established decoded-sample transfer remains the
viewer boundary. Tier A WebGPU, Tier B WebGL2 and Tier C CPU all reuse
the same decode provider in their supported stack routes.

## LLD impact

Update `docs/lld/codecs.md`, `corpus.md` and `dicom-ingest.md` for the
reconstruction provider, approved synthetic rows and source admission.
Update `build-targets.md`, `feature-availability.md`, `benchmarks.md`
and `guards.md` for the lazy modules, shared display path, standing and
supplemental measurements, and exact package and graph controls.

## User-facing documentation impact

The product README and Use describe local and DICOMweb support for the
Baseline JPEG profile. More records the admitted capability and the tested
5.8.2 reference disposition. The permanent `jpegxl-reconstruction.mjs`
selector and the standing `worker.mjs` controls run in the same
`viewer-browser` gate. The reconstruction selector owns the companion
canvas, descriptor refusal, retry and superseded completion observations.

## Open questions

None. The applicable scope is the dated qualification decision above.
Implementation and independent qualification evidence remain open
acceptance work. Keep .111 unavailable until those checks pass.
