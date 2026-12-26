# F-146, Additive multi-channel blending for immunofluorescence

**Status**: approved
**Epic ref**: E35.4
**Sprint**: S79
**Estimate**: 10w

## Normative source, transcribed

HLD [section 35](../../docs/hld/26-differentiating-capabilities.md#35-whole-slide-imaging-in-the-same-scene-graph):

> **Optical paths drive additive blending** for multiplexed immunofluorescence.

> **ICC colour management is a correctness requirement.** A real pipeline stage after the LUT chain: scanner RGB → CIEXYZ → sRGB via the embedded profile.

The [S79 viewer integration](../../docs/sprints/SPRINT_PLAN.md#sprint-s79)
places the channel display entry in Image and active-channel and blend
settings in View. The F-146 allocation requires an exercised workflow in
the Folder viewer, its capability matrix, and browser acceptance.

[PS3.3 C.8.12.4](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.4.html)
defines unsigned 8-bit and 16-bit samples for the slide image and permits
one wavelength band per MONOCHROME2 frame. Bits Stored equals Bits
Allocated. High Bit is Bits Stored minus one. The two identity rescale
values for MONOCHROME2 are intercept 0 and slope 1.
[PS3.3 C.8.12.5](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.5.html)
scopes optical path identifiers to the sequence of each SOP. Illumination
wavelength identifies the illuminator. An optional Palette Color Lookup
Table Sequence supplies a preferred RGB display mapping for monochrome
samples and requires an optical-path ICC profile.
[PS3.3 C.8.12.6](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.6.html)
binds a frame to its optical path and slide matrix position.

## What the specification does not cover

The HLD leaves default display colours, gain controls, colour addition
arithmetic, compatibility with mixed channel geometries, and archive
representation coverage to the design. Use native unsigned 8-bit and
16-bit MONOCHROME2 in the existing Explicit VR Little Endian WADO frame
route. Use a single shared physical focus and co-registered tile grid per
resolution. Use a deterministic table of editable sRGB pseudocolours for
untagged paths. Never infer a sensor display colour from the illuminator.
Let the viewer choose visible channels and per-channel gain. Mark the
assigned colours as display settings. Combine the contributions in
linear sRGB, clamp the sum, encode sRGB once, then round to the existing
slide byte output. Respect supported archive-authored display colours. For an unsegmented
palette supplied as inline DICOM JSON on a path, use the existing palette
descriptor rules with that path's supported RGB input ICC profile, from
inline bytes or bounded same-origin BulkData. Treat an absent or
unusable profile for a declared palette, segmented palette, or
unsupported palette representation as an unavailable channel. Expose
the reason and retain partial rendering from valid channels. User colour
applies to untagged paths. Gain applies to either kind.

## Problem and reproducer

The S78 merge `99f6d59d` binds the Folder viewer's slide session
to the path of the first finest-level tile. Open a synthetic WADO slide
with two acquired MONOCHROME2 paths at the same positions. The current
plan requests only that first path and the viewer offers no composite.
The browser can already pan and zoom, and the native session caches
accepted frames. Reuse those entry points and prove native composition
with displayed pixels from distinct overlapping paths.

## Scope, API and compatibility

Expose an optional channel mode for compatible whole-slide sources.
Stay within one discovered slide pyramid, one physical focal plane, and
per-level tiles with an equal nominal grid and physical placement.
Use the existing evidence rules when matching paths across SOPs. Keep
explicitly mismatched and unsupported paths out of the blend and name the
limitation. No registration, reinterpretation of RGB components, extra
archive roots, or changes to existing single-path colour handling.

The local open reply includes a bounded channel inventory for eligible
sources. The slide plan accepts optional source-scoped channel selection,
sRGB colour and gain. The native route binds composite tile groups to
that accepted plan and returns RGB bytes for each requested group. Use
the existing WADO frame endpoints for each needed input frame, with
length derived from the current SOP and unsigned sample encoding. A
missing channel at a valid position contributes zero with a visible
notice when it affects the current composite. Treat malformed data as a
refusal. Do not publish a new display on a refused selection. Keep bounds
for source metadata, active channels, frame requests, resident samples,
and composite pixels. Reuse cached inputs when an operator changes
appearance.

For an untagged channel, divide its stored value by 255 or 65,535 based on
the admitted format. Decode the configured colour from sRGB to linear RGB,
multiply by that normalized value and the nonnegative gain, and accumulate
in stable channel order. Add only channels that cover the output sample.
For an authored palette, look up the stored intensity through its three
tables and apply the profile to the palette's encoded device RGB, using
the declared palette channel depths. Apply gain to the resulting linear
sRGB. Clip once after summing the selected contributions. The active
selection cannot change the meaning of a cached input frame.
The existing single-path viewer remains the entry for profiled RGB.

## Consumer and provider map

| Consumer | Concrete provider | Caller policy | Observable output |
|----------|-------------------|---------------|-------------------|
| DICOMweb slide open | `ocelli-dicom` discovery and native slide session | Discover acquired paths and prove same-level placement and focus | Bounded channel inventory and refusals |
| Image and View | Folder viewer slide controller | Validate the current source and send selected channels and appearance | Channel mode and current settings |
| Tile retrieval | Existing frame-response admission and session cache | Key raw channel data by admitted SOP and local frame number | Cache reuse with correct sampling format |
| Native tile composition | Slide session with Rust arithmetic in the pixel layer | Resolve stable group and settings from the accepted plan | Bounded RGB bytes and tile disposition |
| Slide canvas | Existing Canvas 2D blit | Publish only the current camera and channel selection | Visible composite with correct gaps and status |

## State transitions and invariants

| Starting state | Event | Commit | Refusal and preserved state |
|----------------|-------|--------|------------------------------|
| Existing RGB or monochrome slide | Open channel controls | Enable only for the admitted composite inventory | Ordinary viewing remains available |
| Settled composite | Toggle or adjust a channel | Publish latest completed plan and settings | Invalid values leave prior usable settings and pixels |
| Pan or Zoom | New camera or resolution | Validate each group against that level and focus | Old plans cannot replace current pixels |
| One tile has gaps | A selected channel has no frame or its retrieval fails | Compose remaining data and disclose the partial result | Missing data never becomes a plausible sample from another path |
| Closed or reopened source | Late old input or composite reply | Retire the request and its plan ownership | New source receives no stale bytes or state |

## Ownership, commit and recovery

The browser owns the camera, control settings, and generation for the
visible result. The native session owns metadata, plan membership,
validated sample storage and composition. Repeated requests may reuse
native frame bytes only after source, SOP, frame and representation
checks. Composite state is not written into the frame cache. Admission
can take place before presentation, and an aborted generation can never
publish. Bound transient output per group and reserve no unbounded raster
for the total matrix. Preserve existing ordinary slide routes and release
all source-scoped state on close.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|----|-------------------------------|--------------------|--------------------------------|-------|
| AC1 | Open a two-path and a multi-path slide at matching focus. Image opens channel display and View changes one channel | Chromium uses the real controls, observes list and exact overlap pixels | First-path-only access or an unexercised UI entry | Feature |
| AC2 | Compare distinct levels with different SOP and frame order, plus independently placed sparse tiles | Native PS3.3 C.8.12.5/C.8.12.6 fixtures and Chromium Pan, Zoom and Fit | Pair by frame ordinal, alias paths across SOPs, or pair distinct focal planes | Feature |
| AC3 | Add untinted and tinted sample points with gain and saturation | Independent calculation of the declared linear-light transform, native fixture and actual sRGB canvas pixels | Add gamma-encoded codes, clamp each early, or use the container's wrong range | Feature |
| AC4 | Cache source frames, change settings, leave and revisit a view | Browser checks request trace and pixels before and after channel changes and a repeated request | Archive re-download on gain changes, caching the tinted result as raw, or fetching disabled channels | Feature |
| AC5 | Miss one selected frame, refuse incompatible geometry or transfer, then retry, with stale request and source changes | Native and browser refusal, partial tile pixels and current-source recovery | Borrow frame from another channel, spatial interpolation without permission, or paint a stale plan | Feature |
| AC6 | Apply an unsegmented optical-path palette and its ICC before linear composition. Disclose unprocessable authored colour | Native palette and profile fixtures plus actual Chromium with an archive palette and BulkData ICC, and malformed inputs with a valid sibling channel | Skip the LUT, use the wrong path profile, apply sRGB twice, or silently substitute an assigned colour | Feature |
| AC7 | Verify unchanged ordinary slide RGB ICC and existing stack and volume paths | Existing F-145 browser cases, equipped gate and reference comparison | Change common transport or colour behavior as a side effect | Sprint |

## Approach

Use `crates/ocelli-dicom/src/slide_pyramid.rs` and its metadata module
for physical coordinates, focus and verified channel metadata. Extend
`examples/folder-viewer/src/slide.rs` and its short route in `serve.rs`
to group and compose already admitted frames. Keep the per-channel
appearance and one final sRGB transfer in Rust and reuse the F-145 colour
primitives. The existing `slide-view.js` owns cancellation and presentation.
Keep colour controls local to the slide source.

## Dependencies, write ownership and resources

F-145 is complete at the S78 merge. F-143 and F-144 supply discovery,
visible frame planning and cache admission. One serial story owns the
two Rust providers, the Folder viewer and standing browser evidence,
docs and sprint ledgers. Browser and GPU checks share the equipped host
and run serially.

## Verification and evidence reuse

Use synthetic JSON and raw frame bytes for the PS3.3 channel geometry and
unsigned sample encodings. Calculate overlap on an independent instrument,
with black, single-channel, dual-channel, saturated, asymmetric and edge
patches. The initial independent arithmetic cases use stored 128 of 255
with sRGB (255, 64, 0), and stored 16,384 of 65,535 with sRGB
(64, 255, 255). With unit gain, the combined pixel is (190, 143, 137).
Prove RED and GREEN with one semantic colour or address mutation.
Drive the existing standing whole-slide scenario in actual Chromium and
bind the new capability to its own accepted evidence. Run the Rust
DICOM, pixel and Folder viewer tests, plus feature floor and corpus on the
final staged feature. Then run the equipped sprint profile and reference
comparison on the assembled tree. The standard 74-view gate does not
judge a multiplexed slide. No speed claim without a measured release
workload.

## Boundary and tier

- wasm-bindgen stays in ocelli-wasm. There is no new Wasm slide export.
- No new stack or volume pixel channel crosses the Rust/Wasm boundary.
  The standalone slide route keeps its existing HTTP presentation path.
- Bound per-tile work. Reuse native frame bytes. No allocation in the
  stack or volume render loop.
- No unsafe.
- Tier A, Tier B and Tier C use the same native slide arithmetic and
  Canvas 2D presentation.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | PS3.3 C.8.12.4 unsigned values, C.8.12.5 path declarations and C.8.12.6 placement, with independently calculated overlap RGB | Rust pixel, DICOM and slide tests |
| Browser | Actual Image and View controls, two resolutions, cache, missing input and source cancellation | Standing Chromium workflow |
| Refusal | Unknown path, malformed samples, mixed focus, oversized plan and unsupported presentation | Native and Chromium tests |

## Parity surface covered

Appendix B Viewport types, WHOLE_SLIDE. Observe multiplexed channel control
and additive output in the Folder viewer. The standard comparison has no
paired multiplexed slide observation.

## Deviations

No new deviation. D-30 continues to describe the existing unmanaged RGB
dispositions. For channel composition an unsupported authored transform
is disclosed and contributes no sample.

## LLD impact

Update DICOM ingest, DICOMweb and the pixel pipeline.

## User-facing documentation impact

Update README, Use, More and the changelog with channel controls, input
scope, and any displayed limits.

## Open questions

Resolved in the S79 design round. The operator chose to honour supported
archive palettes and ICC profiles in S79. The supported carriers and
disposition for unavailable authored colour are specified above.
