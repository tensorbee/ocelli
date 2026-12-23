# Public API

**F-IDs that contributed:** F-100, F-101, F-104, F-050, F-103, F-102, F-X003, F-068, F-069, F-072, F-071, F-073, F-074, F-075, F-076, F-077, F-078, F-079, F-080, F-084, F-081, F-082, F-083, F-085, F-086, F-087, F-088, F-090, F-091, F-089, F-092, F-093, F-094, F-095, F-098, F-099, F-096, F-097, F-196, F-105, F-108, F-106, F-107, F-109, F-112, F-114, F-111, F-115, F-116, F-117, F-118, F-199, F-200, F-201, F-230, F-231, F-236, F-225, F-215, F-245, F-205, F-279, F-247, F-248, F-249, F-263, F-265, F-284, F-202, F-252, F-283, F-241, F-258, F-264, F-300, F-301, F-302, F-303, F-305, F-299, F-320, F-322, F-324, F-325, F-330, F-328, F-124, F-126, F-127, F-141, F-142
**Last updated:** 2026-12-23

The viewport, scene and tool surface. It is a new API, HLD section 2.1.
F-101 built the wire. F-104 moved every boundary number into one Rust table
and generates the TypeScript declarations from it. This file names what that
wire carries. The wire lives in `ocelli-viewport`, `ocelli-wasm` and
`@ocelli/core`, not in this file.

## Display filtering

`ocelli_compute::filter_cpu` accepts dimensions, two row-major word
slices and a checked `Filter`. The low byte is a display level. Bit
8 marks padding or a presentation mask hit. Other bits are invalid.
`FilterKernel::encode` takes the same input on Tier A and returns a
borrowed output buffer on the caller's compute frame.

Denoise takes the median of nine values. Smooth uses the outer
product of [1, 2, 1] divided by 16. Sharpen subtracts that rounded
result from twice the centre. Gradient uses the sum of absolute
Sobel responses divided by four. Saturate to a byte, then blend at
25, 50, 75 or 100 percent. Round nonnegative quotients half up.

The native preview accepts and echoes `X-Ocelli-Filter`, for example
`smooth:50`. Omit it for Off. The render module's `setCpuFilter`
uses zero for Off or 256 times the operation number in the above order
starting at one, plus the percentage. Invalid codes preserve state.
The decode module's `filter_without_padding` reports eligibility.

## Seeded region growing in Rust

In `ocelli_compute`, `classify` writes a binary eligibility plane from
finite valid modality values, validity flags and segment labels. Both
limits are inclusive. Padding and other segments block growth. An
eligible voxel already in the active segment can connect two regions.

`Region` takes dimensions and a zero-based seed in column, row, plane
order. Concatenate planes in row-major order with columns varying
fastest. `grow_cpu` takes the eligibility words, an equally sized output
mask and a queue with at least one word per voxel. `RegionGrow::encode`
records the same connectivity on Tier A and returns a pooled GPU buffer.
Read one word per voxel from the start of the buffer.
Both paths reject an ineligible seed. The caller owns the label edit.

## Local viewer temporal data

The Rust helpers read the explicit classic and enhanced temporal tags. The local folder viewer's `/inspect` reports `temporalPosition`, `temporalCount` and bounded geometry tokens. `POST /time-groups` returns `timeGroups[time][slice]` in original display order, with the inverse. The renderer includes time in `BrickKey` and `VolumeRaySource`. Ordinary inputs use time zero.

## The generated boundary module

`crates/ocelli-viewport/src/boundary.rs` is the one definition of the
command, state and ring numbers. It holds the eleven command ids and payload
lengths, the VOI function, preset, colormap and invert bytes, the flag bits,
the `ViewportState` and `RingHeader` layouts, the event stride and field
offsets, and the seven ring kinds. `snapshot.rs` is the one definition of the
snapshot magic, version and error codes. `crates/ocelli-viewport/tests/typegen.rs`
writes `packages/core/src/generated.ts` from both and compares the committed
file byte for byte. A change to a Rust payload length or a struct field fails
the `test` gate until the file is regenerated:

```bash
UPDATE_TYPES=1 cargo test -p ocelli-viewport --test typegen
```

`viewport.ts`, `commands.ts` and `ring.ts` import the generated constants
rather than restating them. `VIEWPORT_STATE_BYTES` is
`size_of::<ViewportState>()`, and every `STATE_*_OFFSET` is `offset_of!` on
that struct, so the 96-byte readback and its offsets are the layout rather
than a second description of it. The ring's 48-byte stride and field offsets
come from `RingEvent` the same way.

## Conformance report reader

The index exports `readConformanceReport(text: string)`, `CONFORMANCE_RULES`,
`CONFORMANCE_SCOPE` and `SOP_CLASS_NOTES`, and the types
`ConformanceFinding`, `ConformanceMeasure`, `ConformanceModules`,
`ConformanceReport` and `ConformanceSopClassNote`. `ReadConformanceResult`
and `ConformanceRefusal` are not re-exported from the index. The returned
discriminated union is described inline. It is `{ ok: true, report }` on
success and `{ ok: false, reason }` on refusal, with `reason` one of
`json`, `scope`, `rule` and `shape`.

`@ocelli/core` validates the report JSON, not file values. There is no
TypeScript DICOM checker and no wasm memory access in this path. Invalid
JSON is `json`. A scope string that is not the catalogue sentence is
`scope`, and that check runs before findings, so a wrong sentence wins
over an unknown rule. An unknown rule id is `rule`. Any other mismatch is
`shape`. `edition` must be a string. It is not forced to `2026d`. No
promise is made that all extra unknown keys are refused. Each finding's
`section` is resolved from the catalogue, and the section on the wire is
ignored. The returned report has `scope`, `edition`, `findings`,
`modules` and `counts`. The wire `rules` array is not part of it.

`ConformanceModules` is discriminated by `evaluated`. When true it names
the IOD, table, module list and conditions not checked. When false the
module presence rules were not evaluated, and value findings can still be
present. The SOP class selector and its note have the privacy limits
[described in DICOM ingest](dicom-ingest.md#conformance-report).
`counts.elements` counts visited elements. `counts.notCheckedUn` counts
UN elements whose values were not checked.

`crates/ocelli-dicom/tests/conformance_typegen.rs` generates
`packages/core/src/conformance.generated.ts`, distinct from the boundary
`generated.ts`. `SOP_CLASS_NOTES` is the closed
set `not a valid UID` and `not a DICOM UID`. The scope sentence, exactly
as generated, is:

> This report checks the rules it lists and nothing else. It is not a statement that the file conforms to DICOM.

The rule ids, grouped by family, are:

- Length: `VALUE-LENGTH`, `FIXED-LENGTH` and `BINARY-LENGTH`
- VR and repertoire: `VR-MISMATCH`, `REPERTOIRE` and `CHARSET-UNDECLARED`
- Multiplicity: `MULTIPLICITY`
- Text formats: `AE-SPACES`, `AS-FORMAT`, `DA-FORMAT`, `TM-FORMAT`,
  `DT-FORMAT`, `DS-FORMAT`, `DS-RANGE`, `IS-FORMAT`, `IS-RANGE`,
  `UI-FORMAT`, `PN-FORMAT` and `UR-FORMAT`
- Presence: `TYPE1-ABSENT`, `TYPE1-EMPTY`, `TYPE1C-ABSENT`,
  `TYPE1C-EMPTY`, `TYPE2-ABSENT` and `TYPE2C-ABSENT`

The generated file is the authoritative list, not this section.

## The boundary wire this file documents

HLD section 17.1 packs commands little-endian:

```text
[u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
```

HLD section 17.3's event is a 48-byte stride. `kind` is `u32`, `viewport` is
`u32`, `seq` is `u64`, and `payload` is 32 bytes.

HLD section 17.4's readback is:

```text
camera: [f32; 16]
voi_center: f32
voi_width: f32
slice_index: u32
num_slices: u32
flags: u32
_pad: [u32; 3]
```

`flags` bit 0 is invert, bit 1 is loading, bit 2 is error. Bit 3, value 8,
means refining. `readViewportState` reads a 96-byte copy into plain numbers.
`drainRing` reads a copied event buffer. Neither function views wasm memory.
`coreAvailable()` stays false until a built module is loaded.

## The Rust crate exports F-247 adds

`ocelli-pixel` exports `PresentationMask`, `MaskDisplay`, `MaskHit` and
`MaskError` from its `mask` module, and `cie_lab_to_linear_srgb` and
`encode_srgb` from `icc`.
`ocelli-dicom` exports `has_presentation_mask` and `presentation_mask`
beside `read_overlays`, and `ocelli-render` exports `mask_display_bytes`
beside `display_index`. These are Rust-side exports for the two drawing
consumers. `@ocelli/core` gains nothing: no `@ocelli/core` export, command
kind, ring kind or TypeScript declaration exists for the mask. On the remote
route the mask bits do cross a wasm boundary without ever being pixels: the
decode module's `mask_ptr` and `mask_len` exports hand the wire form to the
page's worker relay, and the render module's `accept_presentation_mask`
accepts it beside the frame commit, so the library surface still sees only
the page's toggle, the two reply headers and the notice text.

## Options and refusals

An options object in `@ocelli/core` refuses a key it does not declare.
`packages/core/src/options.ts` holds one key list per type and
`refuseUnknownOptions`, and each entry point calls it before it reads a field.

**The in-scope rule.** Every exported interface or type alias in
`packages/core/src` whose name ends in `Options` or `Request`, plus
`FrameCommitMeta`, `RenderedSecondaryCapture` and `StackFrameKey`.
`OPTION_KEY_LISTS` maps these fifteen names to their keys:

| Type | Checked by |
|------|------------|
| `DicomwebClientOptions` | `new DicomwebClient` |
| `DicomwebBoundedDeliveryOptions` | `new DicomwebClient` |
| `QidoSearchOptions` | `searchStudies`, `searchSeries` and `searchInstances` |
| `DicomwebProviderOptions` | `new DicomwebProvider` |
| `PointerDispatchOptions` | `createPointerDispatch` |
| `CursorControllerOptions` | `createCursorController` |
| `WadoInstanceRequest` | `postWadoInstance` |
| `KeyObjectRequest` | `writeKeyObject` |
| `SecondaryCaptureRequest` | `writeSecondaryCapture` |
| `FrameCommitMeta` | `writeFrame` with a ticketed sink, and `acceptTransferredFrame` |
| `ResidentFrameRequest` | `frameResident` and `showResident` |
| `RenderedSecondaryCapture` | `writeRenderedSecondaryCapture` |
| `StackFrameKey` | `releaseFrame` |
| `VideoSourceOptions` | `loadVideo` |

`VideoDicomwebRequest` is the fifteenth name, and the video routes refuse its
unknown keys through their own normalizer instead: `openDicomweb` rejects
with `VideoError` code 0 and `loadVideo` rejects with
`VideoControlRefused("dicomweb")`.

`writeStack` does not check its `StackFrameKey` records, so a key with an
extra field installs there and `releaseFrame` refuses the same object with
`UnknownOption`. Records such as `HandoffMeta` and `PackedCommand` are not
checked.

**What is refused.** An own key from `Reflect.ownKeys`, string or symbol, that
the list does not name throws `OcelliError` code `UnknownOption`. The message
is `` `${owner} has no option ${JSON.stringify(key)}` ``. The key is cut to 64
UTF-16 units first, and a symbol is written as `String(symbol)`.
`error.option` holds the same text. An inherited key is not checked. A
declared key whose value is `undefined` is accepted. A value that is not a
non-null, non-array object throws `InvalidOptions`, message
`` `${owner} is not an options object` ``. `acceptTransferredFrame`, and
`writeFrame` with a ticketed sink, throw `InvalidOptions` with `frame meta is
not an object` for a meta that is not an object, which includes a function.
An array gets the generic message. The keys of
`CursorControllerOptions.cursors` are checked against `STACK_COMMANDS`, with
that path as the owner.

The refusal comes before any fetch, allocation or write. The three QIDO
searches and `loadVideo` reject their promise rather than throw synchronously.
`writeKeyObject` and `writeSecondaryCapture` return `null` for content they
cannot write, and still throw `UnknownOption` for an unknown key.
`docs/lld/errors.md`, "Shell errors are a second namespace", lists every
shell code.

**The census.** Each key list `satisfies` the type's keys, and
`OPTION_LISTS_COMPLETE` is `true` only when every list names every field, so
a new field fails `npm run typecheck` until its list names it.
`options.test.ts`, "every options type has a key list", scans every non-test
`.ts` file in `packages/core/src` for an exported `*Options` or `*Request`
type, adds `FrameCommitMeta`, and expects exactly the names in
`OPTION_KEY_LISTS`. A new such type with no key list fails that test.

## The DICOMweb viewer provider

F-245 adds one flat core module, `packages/core/src/dicomweb-viewer.ts`,
exported from the package index. `DicomwebProvider` composes on the existing
`DicomwebClient` and adds typed QIDO envelopes and one staged instance.
`DicomwebProviderOptions` is in `OPTION_KEY_LISTS` as
`DICOMWEB_PROVIDER_OPTION_KEYS`, so `new DicomwebProvider` refuses an unknown
key like every other entry point. The legacy `DicomwebClient` surface, its
option keys, its `Promise<void>` returns and `postWadoInstance` are
unchanged. The envelope, receipt and staging contract are recorded in
`docs/lld/dicomweb.md`.

F-202 adds no export to `@ocelli/core` and none to any other package. The
remote display's worker protocol, the message kinds the page exchanges with
its decode worker and render worker and the frame hop between them, is the
folder viewer example's own, written in `examples/folder-viewer/src` and
served by that viewer, and the library's surface is unchanged by it. The
pieces the example reuses, `holdSessionBytes` and `exportDecodedFrame` in
`packages/core/src/bulk.ts`, already shipped.

## The video source, F-241

The browser package uses its video worker and the host browser's
WebCodecs implementation. The folder viewer's macOS hardware decoder is
local to that application and exposes no package option. Verifying
Main 10 frame identity in the browser library remains S50 work. That
check requires readable ten-bit planes.

F-241 adds the library video surface, `packages/core/src/video.ts`, exported
from the package index: the `VideoSource` class, `loadVideo`, `readMetadata`,
`VideoError` and `VideoControlRefused`, the `VIDEO_ERROR_CODES` worker codes,
and the value and protocol types beside them, `VideoStream`, `VideoMetadata`,
`VideoSourceOptions`, `VideoPresentationState` and
`VideoModuleExports` among them. A `VideoSource` owns one worker built on
`packages/core/src/video.worker.ts` and binds one presentation canvas whose
control transfers to it, so the element must not already have been
transferred. The inputs are mutually exclusive and typed as never together: a
`stream`, an `instance` or a `dicomweb` request. F-320 makes `loadVideo` use
`VIDEO_SOURCE_OPTION_KEYS` in `options.ts` to refuse unknown own keys before
transferring the canvas, creating a worker or fetching. TypeScript checks that
same list against `VideoSourceOptions`. `moduleUrl` names the built video
module's `ocelli_wasm.js` while `mpeg2ModuleUrl` names
F-242's MPEG-2 module, required for an MPEG-2 stream and refused when present
and not a non-empty string. The stream bytes cross by structured clone, not
by transfer, so a refused open leaves the caller's stream intact for its
retry, and the presentation is a worker-side fence: an obsolete response
cannot settle, refuse or publish a newer show. `readMetadata` parses the
worker's metadata JSON into a `VideoMetadata` on the main thread, and
`VIDEO_ERROR_CODES` is the one numeric code vocabulary both sides share, so
a refusal crosses the worker boundary as a code and a message, never as a
pixel.

## Scene and stack viewport

A scene is an ordered list of viewport ids. It holds no pixels and no device.
Order is the order of addition. `ViewportId` is a branded number.
`viewportId` mints one. A scene stores those values. A slice index stays a
plain number.

A stack viewport records drawing availability, the sixteen camera numbers,
window centre, window width, the VOI function, the selected slice, the slice
count, a colormap, an optional window preset and an explicit invert shape.
It does not draw.

Drawing availability is `available`, `degraded` or `unavailable`, the three
states in `feature-availability.md`. The plan word `full` is published as
`available`. The stack viewport's GPU drawing is `unavailable` on tier C, and
`TIER_C_DRAWING` publishes that answer. The CPU raster path, F-X003, draws
tier C through the CPU canvas exports. It is a separate surface rather than a
fallback declared by this story, so the stack viewport's answer stays
`unavailable`. F-301's `createStackView`, "Stack view, F-301" below,
is the surface that draws a stack into the caller's element, on the CPU
raster through one render worker per view under D-36.

The VOI function is `linear`, `linear_exact` or `sigmoid`. Those names map
to `VoiFunction::Linear`, `VoiFunction::LinearExact` and
`VoiFunction::Sigmoid`. Colormap names are `grey` and `stops`, the two
tables F-044 uploads. Preset names are `soft_tissue`, `lung` and `bone`.
`WindowPreset`, `Colormap` and `Invert` are declared here. `Invert` is
`identity` or `inverse`. Flag bit 0 packs `inverse`.

## Commands

The tool surface is this set and no other command:

| Command | What it asks for |
|---------|------------------|
| `Fit` | Letterbox the current image. Pan returns to zero. Zoom returns to one. Rotation and flip stay. |
| `Pan` | A canvas translation. Not a patient-space move. |
| `Zoom` | Scale about the image centre. |
| `Rotate` | Clockwise radians on a y-down canvas. |
| `FlipHorizontal` | Mirror x about the image centre. |
| `FlipVertical` | Mirror y about the image centre. |
| `SetWindow` | Centre, width and one of `linear`, `linear_exact` or `sigmoid`, through the existing chain. |
| `ApplyPreset` | `soft_tissue`, `lung` or `bone`. |
| `SetInvert` | `identity` or `inverse`. It does not XOR with photometric interpretation. |
| `SetColormap` | `grey` or `stops`. |
| `Scroll` | A step along stored order. |

A tool binding maps one caller-chosen name to one of those commands. The
pointer gesture stays in the shell. Hit-testing stays in `ocelli-geom`. The
sixty-three cornerstone tool classes are not these names. F-103 is the event
model. Annotation tools are not in the set.

`packages/core/src/viewport.ts` exports the types. It does not call wasm.

## Tool lifecycle

F-068 stores interaction state in `packages/core/src/tools.ts`.
`createToolRegistry` returns a caller-owned registry. There is no module
singleton. A group holds tools, modes and pointer bindings, and the
viewports attached to that group.

Modes are `active`, `passive` and `off`. A new tool starts `off` with no
bindings. `active` requires at least one pointer binding. `passive` and
`off` require an empty binding list. A pointer binding is one of
`primary`, `auxiliary` or `secondary`, plus a set of `alt`, `ctrl`,
`meta` and `shift`. Modifier order does not make a second binding. A
repeated modifier on one binding is one modifier.

Setting a tool `active` on a binding moves every other active owner of
that binding, in the same group, to `passive` and clears that owner's
bindings. The moved names come back in registration order. The same mode
and the same binding set return an empty demotion list. A refused call
writes nothing.

A viewport id belongs to at most one group. `viewportId(0)` is a valid
id. A negative, non-integer or unsafe number is refused. Destroying a
group releases its viewports. Removing the active tool does not promote
another tool.

The tool name is caller-chosen and is not required to equal the command.
The command is still one of the eleven. Registering a tool does not pack
that command and does not listen for events. Reads return copies.
Hit-testing and measurement stay in `ocelli-geom` and are not computed
here.

## Pointer dispatch

F-069 normalises pointer, touch and wheel input in
`packages/core/src/pointer.ts`. `createPointerDispatch` returns a
caller-owned dispatcher for one viewport in one tool group. `takeFrame`
returns at most one packed buffer. It does not call wasm.

`Pan`, `Zoom` and `Rotate` come from a caller basis captured at pointer
down. Those camera writes replace the stored value. The last sample in
the frame is the one sample. `Pan` is `basis.panX + (x - originX)` and
`basis.panY + (y - originY)`. It is not the client position. `Zoom` is
`basis.zoom * exp(-(y - originY) / 256)`. `Rotate` is
`basis.radians + (x - originX) / 256`. `Scroll`
is one step per frame. A wheel sums its samples and then clamps once to
the i32 range. A drag whose command is `Scroll` contributes the sign of
that frame's y change. The other seven commands pack nothing.

A click is a net movement strictly under 3 CSS pixels. Once a sample is
at least 3 CSS pixels from the origin, later samples of that gesture
still pack. A second down after an up is a new gesture even before
`takeFrame`. A second pointer id does not pack. Touch uses the touch
names. Mouse and pen use the pointer names.

## Cursor and tool state

F-072 emits the shell tool events from a wrapper around the F-068 registry and writes one CSS cursor. `createToolState` does not keep a second mode store. A direct `registry.setMode` does not emit. On a successful `setMode` the subject is first. `tool.modeChanged` fires when the stored mode changes. `tool.activated` fires after that event, and only when the new mode is active. Each demoted tool then emits `tool.modeChanged` to passive, in the order the registry returns. A refusal emits nothing. `registerTool` and `removeTool` emit nothing. A throw from the listener is not caught and does not roll the registry back.

`createCursorController` reads the group it was given. The active tool that owns primary supplies both the idle cursor and the dragging cursor. Primary counts in any binding slot, and a modifier does not remove it. That remains true when the cursor string is `default`. If nobody owns primary, the first active tool in registration order supplies both phases, including when that cursor is `default`. No active tool, and an unknown group, use `default`. `sync` writes `style.cursor` on every call.

The local cursors are Pan `grab` and `grabbing`, Zoom `zoom-in`, Rotate and SetWindow `crosshair`, Scroll `ns-resize`, and Fit, FlipHorizontal, FlipVertical, ApplyPreset, SetInvert and SetColormap `default`. An override replaces one command for that controller. It does not change the shared table. This module does not listen and does not import the pointer dispatcher.

## Annotation drawing

F-071 draws a caller-supplied display list into one SVG element from `packages/core/src/annotation.ts`. `createAnnotationLayer` binds that element and one listener. The list is canvas-pixel marks. It is not the SR content tree. F-094 owns that type. Points are not projected here.

`sync` validates the whole list before it writes. A refusal leaves the previous children in place and emits nothing. The refusals are `bad-mark`, `blank-id`, `non-finite` and `duplicate-id`. The first failing mark in list order wins. One mark is checked as structure, then a blank id, then a non-finite coordinate, then a duplicate of an earlier id. A list that is not an array is `bad-mark`. An element with no owner document is `bad-mark`. A blank id is `trim().length === 0`. A stored id is not trimmed.

On success the layer replaces the element's children, stores a copy of the list, and then emits. Removals come first, in the previous order. Each next mark follows. A new id emits `annotation.added`, and `annotation.completed` after that when the new mark is completed. The initial visible, locked and selected flags do not emit change events. An id that remains emits `annotation.modified` when points or text differ, then `annotation.completed` only when completed goes from false to true, then `annotation.visibilityChanged`, `annotation.locked` and `annotation.selectionChanged`, and only for the flags that differ. `annotation.rendered` is last. Its ids are the accepted list in order. An identical list still rewrites the SVG and emits only `annotation.rendered`. A throw from the listener is not caught and does not roll the write back.

Each mark is one `g`. `data-ocelli-id` is the id. `data-selected` and `data-locked` are `true` or `false`. A hidden mark stays in the SVG with `display` `none`. A visible mark does not set `display`. A non-empty point list is one `polyline`. The `points` attribute is `x,y` pairs separated by one space, using `String` on each finite number. Comparison is `===`. A non-null text is one `text` element at the last point. Null text adds no text element. This module does not listen.

## Measurement tools

F-073 adds `length`, `height`, `cobb` and `bidirectional` in `ocelli-geom`. The angle tool is the existing `angle_at`. `length` of fewer than two points is `Degenerate`. One finite point still has `polyline_length` 0. One non-finite point is `Frame` from `polyline_length` and `Degenerate` from `length`. Height is the absolute caller-space `z` difference, not the Euclidean length. Cobb is `atan2` of the cross-product length and the absolute dot, in radians, in `0..=PI/2`. Bidirectional keeps the longer distance as `length` and the shorter as `width`. Identical endpoints stay 0. The functions take `Pt` and do not convert spaces. `packages/core/src/tools.ts` does not compute them.

F-074 adds `rectangle`, `ellipse` and `circle` in `ocelli-geom`. A rectangle is the absolute `x` and `y` differences and their product. `z` is not a factor. An ellipse area is `PI` times the absolute radii. A zero radius is `Degenerate`. A circle radius is the Euclidean distance and the area is `PI * radius * radius`. Identical points are `Degenerate`. The probe remains `Volume::sample_world`. Drag is the caller repeating that point. These functions do not compute a mean, a standard deviation, an SUV or a histogram.

F-076 adds `polygon_area` and `spline_point` in `ocelli-geom`. The area is half the absolute shoelace sum on `x` and `y`, and the function closes the ring. Fewer than three points is `Degenerate`. The spline is uniform Catmull-Rom and passes through the knots. `t` outside `0..=1` is `Degenerate`. Freehand length remains `length`. These functions do not compute region statistics.

F-075 adds `roi_statistics`, `histogram` and `suv_bw` in `ocelli-geom`. The mean divides by the count. The standard deviation divides by the count. The area is the caller's number. An empty sample list is `Degenerate`. A histogram value on an interior edge belongs to the higher bin. The maximum belongs to the last bin. SUV is not the modality LUT. Units other than BQML are unavailable. There is no default weight. Rectangle, ellipse, circle and polygon area stay the earlier functions.

F-077 adds `livewire_path` and `livewire_mask` in `ocelli-geom`. The path is 4-connected. The cost is the sum of the pixels entered, and the start pixel adds nothing. The mask marks visited pixels and does not fill an interior. An empty path is `Degenerate`. `polygon_area` and `spline_point` stay the F-076 functions. There is no TypeScript copy.

F-263 phase 1 adds `closed_spline_ring`, `SplineType` and `SPLINE_CHORDS`
beside `spline_point` in `ocelli-geom`, and `livewire_costs`,
`livewire_search`, `LivewireField`, `LivewireWindow` and
`LIVEWIRE_BYTE_CAP` beside `livewire_path`, whose F-077 signature and
contract do not change. `packages/core` gains
`nearestControlPointIndex` and the `SPLINE_ADD_DISTANCE_PX` and
`SPLINE_DELETE_DISTANCE_PX` constants beside `etdrsMarks`, whose ETDRS
spokes move from axis offsets to the reference's 45, 135, 225 and 315
degree diagonals from the 0.5 mm circle to the 3 mm circle.

F-284's record builder in `examples/folder-viewer/src/mark-documents.mjs`
turns page marks into the F-094 content trees the history store persists and
back, so an undo or redo rebuilds a mark from the tree rather than from
JavaScript objects that a put has already replaced. `markToRecordGroup(mark)`
builds one measurement group CONTAINER for one mark, or null: a kind the page
does not draw, `dragprobe` included, a non-finite point, a spline with fewer
than three control points, a livewire with fewer than two points, a non-finite
anchor, or an ETDRS grid without exactly one centre point and a positive
finite row spacing refuse. Every kind's own path is written in drawn order:
the probe and the text mark a POINT, the length, arrow, height, rect, ellipse
and circle one POLYLINE of their two endpoints, the angle one POLYLINE of
three, the Cobb one POLYLINE of four, the bidirectional two POLYLINEs, long
axis then short, the contour a POLYLINE of three or more, the spline a
POLYLINE of its control points, the livewire a POLYLINE plus the anchors while
they stand, and the ETDRS grid a POINT plus the stored `ETDRS ROW SPACING`
`99OCELLI` NUM in mm, from which the rebuild recomputes the rings through
`etdrsMarks` and never from the displayed image's facts. The full doubles ride
the SCOORD points with no rounding. The measurement result is never written,
because the rebuild re-measures, and the saved report's SOP Instance UID rides
a private UIDREF so a rebuild restores the page's own report. `marksToRecord(marks, img)` is the root CONTAINER of one group per mark in drawn order,
PS3.16 TID 1410 row 1's root, each group's IMAGE child omitted when either
SOP Class UID or SOP Instance UID is empty, and one refused mark refuses the
whole record so a commit writes nothing partial. `markToRecord(mark, img)` is
its single-mark form, the whole record tree for one mark, the same refusal.
`recordGroupToMark(group)`
is the rebuild: the kind comes from the tracking text, the geometry from the
group's own SCOORD items at full doubles, the colour, size, spline type token,
livewire anchors, ETDRS row spacing and saved report from the private items,
and it needs no image reference and no SOP Instance UID, so a mark on an image
without either still round-trips, returning `{ mark }` or `{ reason }`.
`groupTrackingUid(group)` reads the tracking UID one group carries, or an
empty string when it names none. `changedGroups(previousTree, nextTree)`
matches groups by that tracking UID and compares them structurally, not by
identity, returning the changed and kept UID lists, a group without a tracking
UID always changed and a null previous tree changing every group, so after any
put, undo or redo only the groups that really changed rebuild their notes.

F-078 adds `arrowMark`, `labelMark`, `keyImageMark`, `etdrsRegion` and `etdrsMarks` in `packages/core`. They return display-list marks for the F-071 layer. The arrow head is at most 12 pixels and at most a quarter of the shaft. A key image stores the text `KEY`. ETDRS radii are 0.5, 1.5 and 3 mm, and a boundary belongs to the outer side. The spokes were exact axis offsets, which the F-263 paragraph above moves to the reference's diagonals. The SR content tree remains F-094.

F-079 adds `ultrasound_direction` and `redact_rect` in `ocelli-geom`. The angle is the image plane and the length includes `z`. A missed rectangle sets `applied` false and leaves the buffer unchanged. A non-finite sample in the intersection writes nothing. `distance` stays the F-070 function. There is no TypeScript copy.

F-080 adds `stamp_brush` in `ocelli-seg`. A sample is inside when its squared index distance is less than or equal to the squared radius. A circle paints only the slice whose index equals `center_z`, and both zero bit patterns select slice 0. A sphere uses every slice. Radius 0 paints only an integer centre. A negative radius, a non-finite centre, or a radius whose square cannot be compared writes nothing. Segment 0 erases. `present_labelmap` is unchanged. There is no TypeScript copy.

F-084 adds `segment_at`, `label_segment` and `segment_bidirectional` in `ocelli-seg`. An in-range read returns the stored number, including 0. An outside column, a zero side, or a short buffer is `Degenerate`. A label stores trimmed text and keeps an existing segment in place. Segment 0 is `Background`. Blank text is `Blank`. The longest run wins, and an equal length keeps the run found first. One sample is a run of length 1 on both axes. `bidirectional` in `ocelli-geom` is unchanged. There is no TypeScript copy.

F-081 adds `cut_scissor` in `ocelli-seg`. It writes segment 0. A circle and a sphere call `stamp_brush`. A rectangle includes every index from its minimum through its maximum on the slice named by `z`, and both zero bit patterns select slice 0. An inverted span or a non-finite value writes nothing. `present_labelmap` is unchanged. There is no TypeScript copy.

F-082 adds `flood_fill` and `paint_fill` in `ocelli-seg`. A flood replaces the 4-connected region of the seed value. A paint replaces each sample whose stored value equals the seed. The written number is the caller segment. A different value stays. A diagonal is not connected. Segment 0 is a legal written value. An outside seed writes nothing. `present_labelmap` is unchanged. There is no TypeScript copy.

F-083 adds `threshold_roi` in `ocelli-seg`. A sample inside a rectangle or a circle is painted when its caller value is at or above `start` and at or below `end`. Both ends are included. Both zero bit patterns match. A value outside the shape stays, including a non-finite value. A non-finite value inside the shape writes nothing. An inverted span, a negative radius, or a radius whose square cannot be compared writes nothing. `present_labelmap` is unchanged. There is no TypeScript copy.

F-085 adds `edit_labelmap_with_contour` in `ocelli-seg`. A sample at an integer column and row is inside when it lies on a closed edge or when a ray toward increasing `x` crosses an odd number of edges. The ring closes from the last point to the first. A horizontal edge does not count. A non-finite vertex, a non-finite edge product, a non-finite intersection, or a product or offset of two non-zero deltas that is zero writes nothing. Fewer than three points writes nothing. `present_contour` and the representation enum are unchanged. There is no TypeScript copy.

F-086 adds `interpolate_labelmap` in `ocelli-seg`. A slice is a key when any sample equals the caller segment. Only slices strictly between consecutive keys are written. A nearer slice takes that end's mask. The exact halfway slice takes the union. Endpoint keys stay. Fewer than two keys writes nothing. An empty stack, a zero side, a bad length or mismatched slices write nothing. `present_labelmap` is unchanged. There is no TypeScript copy.

F-087 adds `windowDrag`, `windowRegion`, `stackDrag` and `MANIPULATION_TOOLS` in `packages/core`. A window drag adds the horizontal pixel delta divided by 256 to the centre, and the upward pixel delta divided by 256 to the width. A width that is not greater than 0 is refused. The caller basis is not written. A region window uses the mid-span of the caller samples, and a span of 0 is refused. A stack step truncates the upward delta divided by 256 toward zero, and a step of 0 is refused. Pan and zoom stay the F-069 expressions. The five names bind to Pan, Zoom, SetWindow, SetWindow and Scroll. These functions do not pack a command and do not apply a VOI LUT.

F-088 adds `crosshairLines`, `referenceLines` and `referenceCursor` in `packages/core`. The horizontal segment spans the viewport width at the projected y. The vertical segment spans the viewport height at the projected x. The edges are inside. A point outside, a non-finite coordinate, or a non-positive side returns nothing. `referenceLines` is `crosshairLines`. The functions do not project and do not read a frame of reference.

F-252 adds the linked cursor's geometry. `ocelli_viewport::link` adds `point_on_plane`, the patient point of an index point on an `ImagePlane`, PS3.3 C.7.6.2.1.1, refused when either spacing is zero, because `index_to_world` substitutes 1.0 there, `locate_on_plane`, the inverse projection as a `PlaneLocation` of fractional column, fractional row, first pixel centre 0, and the signed distance along `slice_normal`, and `nearest_slice_to_point`, the index into a stack of `Option<ImagePlane>` whose plane is nearest the point, each slice measured against its own `slice_normal`, ties to the highest index, a `None` entry skipped. `ocelli-volume` adds `HeldPlane::follow`, `HeldPlane::offset_from_plane`, `nearest_index`, `within_display_threshold`, `page_from_index`, `index_from_page`, `page_inside`, `named_hold` and `ObliquePlane::locate`, described beside their sections in `docs/lld/volumes.md`, and `ocelli_viewport::link` re-exports the threshold, dead-zone, page-pixel and plane-location rules with `HeldPlane` beside `FrameOfReferenceUid`, so the folder viewer reaches every rule through one crate and no rule has a second copy. `volume_cursor_cell` and `volume_cursor_point` in `ocelli-wasm`'s volume module are the MPR exports the volume worker calls, and neither returns a pixel. The behaviour is cornerstone3D 5.8.2's `ReferenceCursors` with two deliberate departures: `nearest_slice_to_point` is the scan over the whole stack, not `getClosestStackImageIndexForPoint`'s walk from the shown index, which breaks on the first increase and assumes spatial order a page list need not have, and the cursor draws F-088's full-span lines in place of the four-arm cursor, a style difference and not a capability loss. The threshold, the dead zone, the rounding and the page-pixel convention live in the Rust side, which the `/cursor` route and the volume worker call rather than restate.

F-090 adds `rotationDrag`, `orientationQuadrant` and `ROTATION_TOOLS` in `packages/core`. The drag is the F-069 delta. It adds the horizontal pixel delta divided by 256 to the caller radians. TrackballRotate, VolumeRotate and PlanarRotate bind to Rotate. The quadrant truncates the angle divided by a quarter turn toward zero, then wraps into 0, 1, 2 or 3. A negative quarter turn is 3. OrientationController is that function and is not a registry tool. The module does not write a camera.

F-091 adds `magnifyCircle`, `scaleLength` and `orientationMarker` in `packages/core`. A null scale is stored as 1. An advanced scale is finite and greater than 1. A radius that is not greater than 0 is refused. A non-finite centre is refused. The scale overlay is the product of the caller millimetres and the caller pixels per millimetre. A pixels-per-millimetre that is not greater than 0 is refused. Quadrant 0 keeps the four letters. Each later quadrant moves the first letter to the end. Quadrant 4 is refused and does not wrap. The annotation layer is unchanged. These functions do not read pixels.

F-089 adds `sliceIntersection`, `segmentationIntersection` and `overlayGrid` in `packages/core`. One segment is clipped to the viewport with Liang-Barsky. The edges are inside. A zero delta and a miss return nothing. A segmentation list drops a miss and refuses one non-finite coordinate. An empty list stays empty. The grid draws interior lines for an integer column count and row count of at least 1. One cell draws nothing. The module does not project and it does not call the crosshair module.

F-092 adds `cropPlanes` and `cropDrag` in `packages/core`. At most six planes are copied. Every component must be finite. A normal whose squared length is not finite, or is not greater than 0, is refused. The drag adds the caller normal times the horizontal pixel delta divided by 256. The normal is not normalised. A finite normal whose square overflows is a legal drag and an illegal plane. The kept-side test stays in F-062. The module does not call `set_clip_planes`.

F-093 adds `sculptVertex`, `eraseNearest` and `mipIndex` in `packages/core`. A polygon needs at least three points. The selected vertex moves by the raw pixel delta and the other points are copied. The caller list is not written. The nearest mark inside a positive radius is named. An equal distance keeps the earlier mark. The function does not delete the mark. The MIP index is the earlier maximum of the finite samples. One non-finite sample refuses the call. The module does not edit an annotation and it does not read a pixel.

F-094 adds `contentTree` and `provenanceItems` in `packages/core`. The annotation type is a DICOM SR content tree. The root relationship is absent. A child uses one of five relationships. One bad node returns nothing and the caller object is not written. Provenance children are the tool, the engine version, the algorithm and the operator. A null algorithm omits that child. An empty required string returns nothing. The drawing layer is unchanged.

F-142 adds Rust `set_annotation_provenance` and `read_annotation_provenance`
for a DCM Measurement Group container. New provenance requires tool,
engine version and operator. When an algorithm is named, its version is
required. A legacy algorithm name can be read without a version. A group
with no local provenance reads as absent. The setter refuses malformed
existing context or invalid proposed values before editing the group. The
writer uses the private 99OCELLI scheme and the reader also accepts
historical OCELLI fields. The accessor borrows strings from the selected group.

F-095 adds `createAnnotationState`, `putAnnotation`, `annotationsForFrame`, `undoAnnotation` and `redoAnnotation` in `packages/core`. A record holds an id, a frame-of-reference UID and a content tree that has already passed `contentTree`. A blank id, a blank UID, or a refused tree returns nothing and does not write the previous state. Records for one UID come back in insertion order. Undo moves one successful put back. The first state has no undo. Redo restores that put. A new put drops the redo states. The module does not measure.

F-284 slice A1 reworks the F-095 store and adds `ANNOTATION_HISTORY_CAP`, `removeAnnotation`, `putAnnotations` and `refreshAnnotations` in `packages/core`. The caller's contract, which the store does not check, is one record per image whose tree is a container of one group per mark. Every stored record, its whole tree, and every record list and history list is frozen, so a write to a record read off the state's records or history throws, while a record `annotationsForFrame` returns is a fresh unfrozen copy, and a put copies only the tree it names. Unchanged records and earlier history entries are shared by identity. The history holds at most `ANNOTATION_HISTORY_CAP` entries, 50, and every push past the cap drops the oldest entry, whether the push is a put, a remove, a batch put, an undo or a redo. `removeAnnotation` drops one record as one history entry and refuses a blank id or an id with no record. `putAnnotations` commits several record puts and record removals as one history entry, applies the removals first and the puts after, so an id in both is re-put, and refuses the whole batch when a put tree is refused, an id or UID is blank, a removal names no record, or both lists are empty. `refreshAnnotations` replaces the named records by id through the same `contentTree` validation and leaves undo and redo untouched, and refuses an empty list, a blank id or UID, a refused tree, or an id with no record. The structural-sharing bound this sharing carries is measured beside the store in `packages/core/src/annotation-state.ts`. The module does not measure.

F-284 slice A2a adds `markNearGeometry` and the `MarkNearKind` kind strings in `packages/core`, the eraser's per-kind near test. The points are the mark's client CSS px geometry the page already mapped through `imageToClient`, so the function converts nothing. A probe mark tests the nearest point, PS3.3 C.18.6.1.2 POINT. A text mark is three points, the anchor then two opposite corners of the drawn label box the page measures, and is near at the anchor within the radius or anywhere inside the box, edges included. Length and arrow test the segments of consecutive pairs, the arrow's shaft only, PS3.3 C.18.6.1.2 POLYLINE. A height mark is the bracket's four drawn points, start, mid column at the start's row, mid column at the end's row, end, tested as an open chain of the three segments the page draws. The page builds that bracket in image space and maps its four points through `imageToClient` to client px before passing them, so under a rotated view the chain keeps the drawn leg order instead of running along the other axis first. An angle tests the two arms of its three points. A bidirectional mark and a Cobb test the two segments of two pairs each, and no segment joins the pairs. A rect tests its four edges from its corners in cyclic order, and contour, spline and livewire test the drawn polygon path closed back to the first point. A circle takes the ellipse rule with its drawn semi-axes in client px, because the page draws a circle as an SVG ellipse and an index-space circle under a display aspect is a client ellipse. A circle or an ellipse is four points, the first pair the endpoints of one drawn axis and the second the endpoints of the other, in either order, the ellipse's major first per PS3.3 C.18.6.1.2 ELLIPSE, and the near distance is the shortest distance to the outline, the closest point on the curve, computed in the ellipse's own rotated frame by bisection on the closest-point parameter. An ETDRS grid is the centre point plus the drawn polylines in an extra `chains` argument, each chain the open polyline given, and is near within the radius of any drawn ring or spoke, or within 10 px of the centre. An equal distance is near. Non-finite input, a non-positive radius, a wrong point count for the kind, an unknown kind, a zero ellipse axis, an ETDRS grid without chains, an ETDRS chain with fewer than two points, and chains on a kind that takes none refuse with null. The function does not remove a mark, does not project, and does not read a pixel.

F-284 slice A2b adds `sculptPush` in `packages/core`, the sculptor push the page calls on a drag of the sculptor tool over a freeform, contour, spline or livewire mark, and with it `sculptExternal` and the `SculptExtent` type. The points are the mark's closed ring in client CSS px the page already mapped through `imageToClient`, and `x`, `y` and `radius` are the cursor circle's client centre and radius, so the function converts nothing, and no pixel crosses the boundary. `external` is the press's own external or internal side and `extent` is the image extent in client px, and both are required, the lead ruling after review pass 4, S1: the page reads the side once at the press through `sculptExternal` and keeps the answer for the whole drag, the lead ruling after review pass 3, D1, so a caller driving a drag cannot fall back to a per-move containment decision, and it passes the image extent captured with the press, so no push runs unclamped. `sculptExternal` answers whether the press's cursor centre sits outside the closed ring by the even-odd ray cast, which tests the closing edge the reference's `containsPoint` call never tests, true external, false internal, and refuses a non-finite press, a non-finite or missing ring point or a ring of fewer than three points with null. `SculptExtent` is the image extent in the rule's own client px, the bounds the pushed points are clamped to, Columns (0028,0011) and Rows (0028,0010) of PS3.3 C.7.6.3, the page mapping the image rectangle's four corners through `imageToClient` and passing their bounds. The push ports the reference walk of the pinned `@cornerstonejs/tools` 5.8.2 `SculptorTool.js` with the edge angles of `CircleSculptCursor.js`: the vertices inside the circle are removed and replaced by arc samples on the cursor circle between the crossing segments' midpoint angles, at most 0.25 rad apart with both arc ends as samples. Departures the plan states: the ring is normalised clockwise by signed area before the walk and the result is reversed back to the note's drawn order, an entry and exit angle whose gap, measured modulo 2 pi, is at most 1e-5 rad is a no-op that commits nothing, a departure, the reference comparing the angles exactly, an every-selection-skipped push commits nothing, and any point in the pushed ring closer than the caller's `minSpacing` client px to the last kept point is dropped on the clockwise working copy, the later point of the pair going, the ring's first point compared with nothing. The clamp runs before the spacing drop, the lead ruling after review pass 3, D1: every pushed point is clamped to the extent first, so a boundary pushed past the image edge clamps onto it before the drop and no two returned points sit under the spacing floor. Returns the pushed ring, or null when nothing changed and no history entry is committed, which covers a push whose ring never crosses the cursor circle, with no vertex within the radius or with every vertex within it, the equal-angle no-op, the every-selection-skipped no-op, a push whose result would keep fewer than three points, a stated departure the reference does not make, non-finite input, a non-positive radius, a non-finite `minSpacing`, a ring of fewer than three points, and an extent whose bounds are not finite or crossed. The caller list is not written. `sculptApplySelections` and `SculptIntersection` stay internal to `packages/core/src/sculpt.ts`.

The F-284 exports, with their signatures as `packages/core/src` has them:

```
export const ANNOTATION_HISTORY_CAP = 50;

export function putAnnotations(
  state: AnnotationState,
  puts: readonly AnnotationRecord[],
  removedIds: readonly string[],
): AnnotationState | null;

export function removeAnnotation(
  state: AnnotationState,
  id: string,
): AnnotationState | null;

export function refreshAnnotations(
  state: AnnotationState,
  puts: readonly AnnotationRecord[],
): AnnotationState | null;

export function markNearGeometry(
  points: readonly Point[],
  kind: MarkNearKind,
  x: number,
  y: number,
  radius: number,
  chains?: readonly (readonly Point[])[],
): boolean | null;

export function sculptPush(
  points: readonly { x: number; y: number }[],
  x: number,
  y: number,
  radius: number,
  minSpacing: number,
  external: boolean,
  extent: SculptExtent,
): readonly { x: number; y: number }[] | null;
```

F-098 adds `encode_seg` and `decode_seg` in `ocelli-seg`. Frames stay in caller order. Each frame keeps its referenced SOP instance UID. Two frames may name the same UID. A sample is a whole number of at least 0, and 0 is background. One bad frame refuses the whole call. Decode does not sort. The showcase download uses the Part 10 writer for [local segmentation editing](feature-availability.md#segmentation-editing-and-interchange). `present_labelmap` is unchanged. There is no TypeScript copy.

F-099 adds `import_rtstruct_contour` in `ocelli-seg`. A closed planar contour needs at least three patient points. Each z must lie within half the slice spacing of the caller slice. The stored z is the caller z. Segment 0 is refused. A non-finite point is refused. The shell does not export the import. `present_contour` is unchanged.

F-096 adds `persistMeasurements` and `loadMeasurements` in `packages/core`. The document is JSON with format `ocelli-measurement` and version 1. Every root is copied through `contentTree`. One bad node returns nothing. A count of 4000 content items returns nothing. An empty list loads as a new empty array. Rust callers can use the separate [bulk annotation API](dicom-ingest.md#bulk-annotation-storage) from 4,000 content nodes.

F-097 adds `writeTid1500` and `readTid1500` in `packages/core`. The Rust document codec writes a Comprehensive 3D SR document. The template identifier is 1500. Each root must contain one NUM. The number, the unit and the concept round-trip. An operator name is stored and is not returned. A count of 4000 content items returns nothing. SCOORD graphics are not mapped. The root content item carries Value Type `CONTAINER`, as PS3.3 C.17.2 requires, and the legacy reader accepts it. The codec is Rust in `crates/ocelli-dicom/src/documents.rs`, reached through a dedicated synchronous Wasm module generated into `packages/core`.

F-196 adds `writeKeyObject`, `readKeyObject`, `writeSecondaryCapture` and `readSecondaryCapture` in `packages/core`. The key object is TID 2010 with one description and one composite reference. The secondary capture is 8-bit MONOCHROME2. The detail is `docs/lld/key-object.md`. The codec is Rust in `crates/ocelli-dicom/src/documents.rs`, reached through a dedicated synchronous Wasm module generated into `packages/core`.

F-215 adds `writeTid1500Groups`, `readTid1500Groups`, `writeKeyObjects` and `readKeyObjects` in `packages/core`, and exports the `ContentItem`, `Concept`, `GraphicType` and `Relationship` types of `sr.ts`. `GraphicType` gains `ELLIPSE`, which takes exactly four points, and an `IMAGE` item gains an optional `frame`, a Referenced Frame Number of at least 1. `writeTid1500Groups` writes one Comprehensive 3D SR whose TID 1500 row 6 container holds one TID 1410 group per root, each a `(125007, DCM)` container of any value type, with the relationship written with a space. A `ReportSource` carries the patient and study attributes, Content Date and Content Time, the evidence and the predecessors. An empty group list is written only when the source names a predecessor, as a report whose row 6 container is empty. `readTid1500Groups` returns the groups, the Predecessor Documents Sequence instances and a count of groups it could not read, and decodes every string of the content tree as the file's Specific Character Set says. The set is read from the file's own (0008,0005) bytes, and each string is decoded with the set's label. The sets read are those of PS3.3 C.12.1.1.2 without code extensions: the default repertoire, written as no value or as ISO_IR 6, ISO_IR 100, 101, 109, 110, 144, 127, 126, 138, 148, 203 and 166, ISO_IR 192, GB18030 and GBK. ISO_IR 13 is not. In a single-byte set a C1 byte, 0x80 to 0x9F, makes the string unreadable. Under ISO_IR 166 byte A0 is NO-BREAK SPACE, and a byte of DB to DE or FC to FF, the positions ISO-IR 166 says shall not be used, also makes it unreadable. The walk reads Implicit and Explicit VR Little Endian and Explicit VR Big Endian. A file it cannot walk, such as a deflated one, is read as the default repertoire when it has no Specific Character Set, and has every group counted unread when it has one. The document reader accepts an unpadded deflated stream, matching the legacy reader, while the imaging reader keeps PS3.5 A.5's required pad. The reader reads such a file rather than skipping it. A UT split on a backslash is joined back whole. A file whose set uses code extensions or is not one of those is read, and every group in it is counted unread rather than shown with guessed text. A NUM may carry `unitMeaning`, the UCUM meaning, and the optional `unitVersion`, a string written as the Measurement Units Code Sequence item's Coding Scheme Version (0008,0103), PS3.3 8.2, only when present, so only a NUM that carries it is written with the version and a document already written keeps its shape and loads unchanged. `writeKeyObjects` writes one Key Object Selection whose references named in the evidence are IMAGE items for an image storage class, WAVEFORM items for a waveform class, and COMPOSITE items otherwise. `readKeyObjects` returns the references, Content Date, Content Time, Instance Number and Manufacturer. `writeKeyObject` follows the same rule, and `readKeyObject` reads all three. Every UID these writers make is a `2.25` value of 128 random bits, and every file carries the PS3.10 Table 7.1-1 file meta, File Meta Information Version and Implementation Class UID included. The detail is `docs/lld/key-object.md`. The codec is Rust in `crates/ocelli-dicom/src/documents.rs`, reached through a dedicated synchronous Wasm module generated into `packages/core`.

F-258 exports `writeRenderedSecondaryCapture` and
`RenderedSecondaryCapture` from `@ocelli/core`. The writer encodes an
already rendered 8-bit grayscale or interleaved RGB image as DICOM
Secondary Capture, with source study context and exact image references.
The optional `pixelAspectRatio` supplies positive relative vertical and
horizontal pixel sizes for the captured raster.
See [Rendered Secondary Capture](key-object.md#rendered-secondary-capture)
for the limits and required fields.

F-105 adds `enableElement`, `disableElement` and `dispatchOnElement` in `packages/core`. One element has one registration. The event type is the Ocelli name. The detail is the caller object. A second enable returns nothing. Disable removes the registration and then sends `viewport.unmounted`. The React host div uses the same functions. Tiers A, B and C are n/a.

F-108 adds `rewriteListenerNames` in `packages/core`. A listener string literal is rewritten when the event map has an Ocelli name. An unmapped name stays. `cornerstone.enable` stays. The guide is `docs/lld/migration.md`.

F-106 adds `attachSideBySide` in `packages/core`. One Ocelli element and one neighbour are stored. The same object cannot be both. Release disables only the Ocelli element. The neighbour is not enabled. Tiers A, B and C are n/a.

F-107 adds `setKindEnabled`, `kindEnabled` and `enableFlagged` in `packages/core`. Three kind flags start off. Stack turns on before MPR, and MPR turns on before volume. An element is enabled only while its kind is on. Turning that kind off disables the elements this story enabled. A mount that turns the kind off does not leave the element dispatching. Tiers A, B and C are n/a.

F-109 adds `shadowDivergence` in `packages/core`. The caller passes two byte buffers and an integer limit from 0 to 255. The count is the samples whose absolute difference is greater than that limit. Unequal lengths return nothing. The buffers are not written. The function does not render. Tiers A, B and C are n/a.

## Waveform record and display

F-265 adds `packages/core/src/waveform.ts`, exported from `@ocelli/core`.
`WAVEFORM_MAX_SAMPLES` is 4194304. `parseWaveformRecord(record: ArrayBuffer)`
reads the one little-endian WFM1 layout, the `WFM1` magic, a padded header
length of at most 65536, a JSON header at a four-byte-aligned body offset and
f32 calibrated samples, channel-major, and returns the header and a zero-copy
`Float32Array` view over the record buffer. Every framing, schema, count and
exact byte count failure refuses `waveform-record`. A frequency input that is
present but not finite positive refuses `waveform-frequency`, a non-finite
channel time offset or final sample time refuses `waveform-skew`, and a
non-padding non-finite sample refuses `waveform-calibration`. A NaN parses
only when the header carries `paddingValue`. Refusal messages are structural
sentences and never carry a header value, label, status or sample. The parser
does not calibrate and does not apply `displayScaleMmPerS`, which the header
carries raw.

The view and grid helpers group. `WaveformView` carries `timeStart`,
`timeSpan`, `amplitudeScale`, `amplitudeOffset`, per channel `visible` in
header order and the optional `showGrid` and `lineWidth` style fields.
`defaultWaveformView` is the difference-first full-duration fit, the neutral
reset state with scale 1, offset 0, every channel visible, `showGrid` true and
`lineWidth` 1, and refuses `waveform-skew` when the aggregate span is not
finite positive. `columnExtremes` is the decimation primitive. A half-open
column range returns the minimum and maximum finite sample indexes, ties keep
the earliest index, a column with no finite sample returns the `[-1, -1]`
sentinel, and an optional caller-owned `out` tuple is reset and returned by
identity on every return path. `paperGridPx` and `timeGridPx` compute minor
and major pitches in device pixels, null below the grid floor, into the
optional caller-owned `WaveformGridPx` under the same identity rule.

`prepareWaveform(ctx, samples, header)` validates the record against the
schema, the counts and the time axis, then stores the per context preparation.
`preflightWaveform` re-checks the view, the visibility list and every device
geometry before any canvas operation and returns false for an unusable view,
throwing `WaveformRecordError` only for a missing or mismatched preparation.
`drawWaveform` runs that preflight, then paints the black background, the two
grids, each visible channel's baseline, trace and pinned label, walking full
resolution or decimating device columns through `columnExtremes` when the
visible samples exceed twice the device width, and returns false when
preflight refused. `readWaveformPoint` maps a device point to the visible channel owning
that lane and returns the channel index, time, value and unit, or null. `caliperReadout`
returns one channel's time and value deltas and unit, or null. Both return
null for a non-finite point or an unusable view. The module does not calibrate
and it does not touch the DOM.

## React binding

`@ocelli/react` exports `OcelliViewport`, `useOcelliViewport` and
`createViewportPump`. The component takes a session prop. There is no context
and no module singleton. The pump enqueues commands. A frame with a non-empty queue submits one packed
buffer through `writeCommands`. An empty queue does not. Every frame drains
the ring once and dispatches F-103's named events to the caller. `OcelliViewport` also dispatches those events on the host div. `checkpoint` reads
`session.snapshot()` when the caller asks, and `restore` applies that record
and then one `Scroll`. The host element is a `div` with `data-ocelli-viewport`
and `data-ocelli-core`. This story does not render a canvas. The binding
reports `TIER_C_DRAWING` because it does not resolve a GPU tier and must not
claim a drawn image.

## Snapshot

F-050 adds `snapshot`, `snapshot_error` and `restore_snapshot` on the wasm
session, and `parseSnapshot`, `sessionSnapshot`, `sessionSnapshotError` and
`restoreSessionSnapshot` in `@ocelli/core`.

`snapshot` returns the UTF-8 JSON record as a copied array. An empty array
is a refusal, and `snapshot_error` names it. Zero means the last snapshot
succeeded. `restore_snapshot` returns zero on success and the same codes
otherwise. A refused restore leaves the camera, the display area and the
presentation unchanged. Scroll, flags and generation are not in the record.

`parseSnapshot` refuses an unknown version, a bad magic, malformed JSON and
an unknown field. `SNAPSHOT_MAGIC`, `SNAPSHOT_VERSION` and `SNAPSHOT_ERROR`
come from `generated.ts`. The record stores camera inputs. It does not store
the sixteen-number matrix that `readViewportState` copies.

## Events

F-103 publishes `decodeNamedEvent`, `OCELLI_EVENTS`, `CORNERSTONE_EVENT_MAP`,
`CORNERSTONE_EVENT_COUNT`, `EVENT_DELIVERY` and `UNMAPPED_EVENTS`.

`decodeNamedEvent` reads a copied ring event. It does not take a view over
wasm memory. The layout and the 5.8.2 mapping are `docs/lld/events.md`. The
ring stride, capacity and kinds are unchanged.

## Minimal resident stack initialization

The operator approved this F-101 extension on 2026-10-19. `writeStack` writes
ordered `StackFrameKey` records through the existing ticketed bulk buffer.
Each record is little-endian u64 series, u32 instance and u32 frame. An empty
or malformed sequence is refused before replacing the viewport stack.
`configure_stack(ticket, len)` consumes only its current allocation ticket
and returns a nonzero stack epoch. Reconfiguration invalidates the selected
source and exposes loading.

`FrameCommitMeta` optionally carries both `stackIndex` and `stackEpoch`.
The public metadata adapter routes them to
`commit_selected_frame(ticket, len, viewport, columns, rows, index, epoch)`.
Only the selected index in the installed epoch can commit. After Scroll
changes the selected index, the previous sample buffer is unavailable for
rendering. The existing bitmap stays while loading. A refused stale frame
does not become the neighbour's pixels. A legacy `commit_frame` is refused
while a nonempty stack is configured. Frame pixels remain worker-owned.
This is resident selection, not F-052 series loading, decoding or prefetch.

`writeCommands` obtains its immediate memory view after allocation, because
allocation may grow wasm memory. It delegates ticket authorization to the
existing command sink. No command ID or 96-byte readback layout changed.

## Session frame cache

F-231. `packages/core/src/frame-cache.ts` calls the session cache's exports
and `docs/lld/cache.md` says what the cache does. `setFrameBudget(wasm,
bytes)` sets the budget in bytes, a `u32`, and 0 is off, the default.
`frameResident(wasm, request)` and `showResident(wasm, request)` take a
`ResidentFrameRequest` of `index`, `epoch`, `content`, `columns` and `rows`.
`frameResident` answers whether the frame is held for that content id and
extent and is not a use. `showResident` draws a held frame and returns
true, returns false for a miss, a stale entry or a wrong epoch, and throws
`OcelliError` code `CommitRefused` when, under the current epoch, the index
is not the selected slice, as `writeFrame` does, so a caller can tell a refusal
from a miss. `releaseSeries(wasm, series)` returns the frames released.
`releaseStudy(wasm, series)` takes the caller's list of series, validates
every entry before the first call, skips duplicates and sums the counts,
one export call per series, because the cache holds no study.
`releaseFrame(wasm, key)`, F-302, releases the one frame a `StackFrameKey`
of `series`, `instance` and `frame` names, and returns true when it was
held and false when it was not, so a repeat is a no-op. The displayed frame
stays. It pushes no `cache.released`, since the release is the caller's own
act, and pushes `cache.pressure` only when the release crosses a band.
`requestFramePressure(wasm)` asks for one `cache.pressure` reading.

`FrameCommitMeta` gains an optional `content`, a `bigint` `u64`. A meta with
`stackIndex`, `stackEpoch` and `content` commits through
`commit_cached_frame`, and one with the two stack keys alone through
`commit_selected_frame` as before. A `content` without both stack keys is
refused with `InvalidValue`, so a content id is never accepted and then
ignored. `contentId(wasm, sopInstanceUid, transferSyntaxUid, encoded)` in
`bulk.ts` writes the three back to back into the bulk slot and calls
`content_id`, which hashes through `ContentId::of` in Rust and drops the
slot, so FNV-1a exists once and no pixel crosses up. An `undefined` answer
is a refusal and throws `CommitRefused`, because 0 is a legitimate id.

A non-`u32` index, epoch, column, row or budget and a `bigint` outside `u64`
are `InvalidValue`, and an unknown request key is `UnknownOption`, each
before any export call. `ResidentFrameRequest` and `FrameCommitMeta`'s new
key are in F-230's key lists in `options.ts`.

F-325 adds `SampleFormat = "f32" | "u16"` to `@ocelli/core`, exported from
`index.ts`, and a `sampleFormat` field, optional on `HandoffMeta` and
required on the render worker's port frame message, which is internal and not
the exported `FrameMessage` type. `"f32"` is four little-endian bytes per sample, the
form every route sent before. `"u16"` is one little-endian word per sample and
is sent only when the decode route proved every sample is an exact unsigned
integer in `0..=65535`. The stock pool's decode and render workers ship in the same `@ocelli/core`
build, so they always agree. A caller that passes its own `decodeWorker`
factory to `openStackDecodePool`, or its own `renderWorker` factory to
`createStackView`, must supply one from the same build, because each worker
names or reads the field the other expects. The `modules.render` and
`modules.decode` URLs must likewise come from the `@ocelli/wasm` version this
`@ocelli/core` depends on. A module from another version is unsupported. No
version is checked, only the exports each worker calls: an older decode module
lacks `sample_bytes_u16` and refuses every frame, and an older render module
lacks `commit_cached_frame_u16` and refuses the u16 frames. The render worker
requires the field and refuses a frame without it with `attribute`, and
`bulk.ts` alone defaults an absent handoff form to `"f32"`. A receiver never
infers the form from the buffer length: a length that disagrees with the named
form is refused. The
bulk sink gains an optional `commitAllocatedU16` method, backed by the
`commit_cached_frame_u16` export, which `bulk.ts` calls instead of
`commitAllocated` when the wire names `u16`. A sink
without it throws `ExportUnavailable` rather than reading the words as f32. The
four wasm exports are `commit_cached_frame_u16`, `cache_frame_u16`,
`sample_u16_ptr` and `sample_bytes_u16`, the last two the decode module's
reserved u16 wire address and length.

## Decode worker pool

`openDecodePool` opens one to eight decode workers for one owner. The
default count is 1 and the ceiling is 8. A count outside that range, a
non-integer, a non-object owner, or a second open of the same owner
returns null and does not call the starter. `threadingEscalation` returns
`stable`. `sharedMemory` is false. The product file does not name a
shared-memory buffer. The render worker is not started here. Tiers A, B
and C are not applicable.

## Stack decode pool, F-300 and F-299

`openStackDecodePool(owner, options)` opens the page's one stack decode
pool, which every stack view shares under deviation D-36, and returns a
`StackDecodePool` of `modules`, `size`, `close()` and F-302's
`releaseBodies()`. `StackWorkerOptions` is `modules`, the two `@ocelli/wasm`
glue URLs the caller serves same-origin as `{ render, decode }`,
`decodeWorkers`, an integer 1 to 4 that defaults to
`min(navigator.hardwareConcurrency || 1, 4)`, `defaultWindow`, `"auto"` by
default or `"range"`, F-303's `ptWindow`, a `decodeWorker` builder, and
`fetch`. The option types have key lists in `OPTION_KEY_LISTS`, so an
unknown key throws `UnknownOption`, an option group that is not an object
or a `fetch.headers` that is not a record throws `InvalidOptions`, and any
other bad value throws `InvalidValue`, all before any worker starts. A
second pool for the same owner throws `InvalidOptions`. Each decode worker is the package's
`stack-decode.worker.js`, constructed through `new URL(...,
import.meta.url)` unless `decodeWorker` is given. Starting and connecting a
view's render worker is internal, and F-301's `createStackView` does it.

F-325 starts only slot 0 for the stock default. A supplied `decodeWorker`
factory or an explicit `decodeWorkers` count starts every slot eagerly, as
before, and the stock default creates later slots on first dispatch, so an
environment error still surfaces at open. A later slot whose stock
construction throws answers that dispatch, a show or a prefetch, `aborted`,
and the next dispatch for that slot tries again. `warmStackDecoder(pool)`, internal to
`@ocelli/core`, posts one `warm` message to slot 0's worker on the first show,
once per pool. A custom factory owns its workers and is never warmed, and later
calls post nothing.

Each view's render worker joins the pool on a port id the pool never
reuses. Every request names its port. A frame posts on that port only. A
newer `fetch` from a port aborts that port's older one and never another
port's, which waits instead. A release tagged with a port drops the staged
body only when no other port it served remains, and an untagged release
drops it whatever the set holds. The pool gives each port's requests a
growing generation, echoed on the frame, so the render worker presents only
the newest. A decode worker trap fails the request it names with refusal
`trap`, which a caller never retries automatically, starts a replacement in
the slot, reconnects every live view and re-posts the other pending
requests. The message table's one home is the header of `stack-decode.worker.ts`,
and the protocol is internal to the package.

A `FrameSource` is `{ url, frame }`, an absolute `http:` or `https:` URL or
one relative to `document.baseURI`, and a 0-based frame. Another scheme, or
a negative or fractional frame, throws before posting. The decode worker
fetches the URL itself with `StackFetchOptions`' `credentials`,
`"same-origin"` by default, `headers`, and `cache`, `"default"` by default.
A non-2xx status refuses `http` with the status and leaves the body unread,
a `Content-Length` above 64 MiB refuses `too-large` before reading, and the
stream is cut at the same cap. The previous body is released only once the
new one is complete, so a transport refusal leaves it staged, and the new
body stages through `stage_part10` with the identity taken from the file. A
URL equal to the staged one decodes another frame with no network request.
`FetchRefusal` codes are `http`, `network`, `too-large`, `aborted`, `trap`,
`refused` with its `OcelliError` code, and the decode route's `not-part10`,
`wrong-uid`, `frame`, `unsupported-syntax`, `decode`, `attribute`,
`not-image`, `voi-lut` and `modality-lut`, plus `reconstruction-busy`. That
last one keeps the file staged, so retrying the same request decodes with no
network request.

`readFrameFacts(record)` reads the 76-byte facts record,
`FRAME_FACTS_BYTES`, at offsets generated into `facts.generated.ts` by
`facts_typegen.rs`. It returns `FrameFacts`, `kind`, `columns`, `rows`,
`frames`, `window`, `windowSource`, `monochrome1`, `icc`, `presentation` and
`content`, or null for any record that fails validation, among them one of
the wrong length, kind or sample length, a non-finite window or an unknown
source code. `windowSource` is `file`,
`auto`, `none`, `range`, `percentile` or `voi-lut`, record codes 0 to 5, and
`window` is null for `none` and `voi-lut`.

## The stack pool's PET window, F-303

`StackWorkerOptions.ptWindow` takes a `PercentileWindowRule`,
`{ upper, sampleTarget, minCount }`, or `null`, and defaults to `null`,
off. `INCUMBENT_PET_WINDOW` is `{ upper: 0.995, sampleTarget: 200000,
minCount: 10 }`, frozen, and both are exported from `@ocelli/core`.
`openStackDecodePool` checks the rule before any worker starts: an `upper`
that is not a number in `(0, 1]` and a `sampleTarget` or `minCount` that is
not an integer from 1 to 2^32 - 1 throw `InvalidValue`, an unknown key
throws `UnknownOption`, and a value that is not an object throws
`InvalidOptions`. `PercentileWindowRule` has its own list in
`OPTION_KEY_LISTS`, and `options.test.ts` names it beside `StackModuleUrls`
because its name ends in neither `Options` nor `Request`.

A pool with the rule on adds `ptWindow` to each decode worker's `start`
message, and a pool without it sends the start message unchanged. The
worker checks the same ranges again and refuses a start outside them with
`InvalidValue`, storing nothing, because the decode module takes the two
counts as u32 through ToInt32 and would read 2.5 as 2. The worker passes
the rule to the decode module's `set_window_rules` as `pt_enabled` 1 with
the three values, once at instance start, and a refusal fails the instance
load with `InvalidValue`. No export is added.
`readFrameFacts` reads `window_source` 4 as `"percentile"`, a window with
`source: "percentile"`, the record's function and no file index. The rule
and the record are described in `docs/lld/pixel-pipeline.md`, "The PET
percentile window, F-303".

## Stack view, F-301

`createStackView(host, options)` draws a stack into the caller's element.
It enables `host` through the seam, appends one `<canvas>` filling it,
transfers that canvas to a render worker of its own and joins the worker to
the caller's `openStackDecodePool` pool: one render worker per view and one
decode pool per page, deviation D-36. `StackViewOptions` is `pool`,
`frameBudgetBytes`, a u32 that defaults to 134,217,728 bytes,
`petInterpolation?: "linear"`, and `renderWorker`, a builder for tests and
CSP. An unknown key is `UnknownOption`. An invalid budget or PET option is
`InvalidValue`, and a host
that is already enabled throws `InvalidOptions`, each before anything is
appended or started. `@ocelli/core` exports `createStackView` and the types
`StackView`, `StackViewOptions`, `StackEntry`, `StackDisplay`,
`StackWindow`, `StackPoint` and `ShowResult`.

Every frame draws on the CPU raster, so `route` is `"cpu"` and `drawing`
is `"available"` on every tier, and no GPU claim is made. Without
`OffscreenCanvas`, a module worker or `transferControlToOffscreen`, nothing
is appended or started, `drawing` is `"unavailable"`, and every `show`
resolves `refused` with code `no-offscreen-canvas`. When the render worker
cannot start or bind, because the `renderWorker` builder throws, as `new
Worker` does under a `worker-src` policy that forbids the script, because
the pool is already closed, or because the bind is refused or traps, the
canvas is removed, the started worker is terminated, `drawing` becomes
`"unavailable"`, and every `show` from then on resolves `refused` with
code `render-worker-unavailable`. The same holds when a trap recovery
cannot start its replacement worker.

`setStack(entries)` takes up to 4,194,304 `StackEntry` records, F-299's
`FrameSource` of `url` and `frame`. The view keys each distinct URL as its
own series, in the order it first sees them, with instance 1 and the
entry's frame. A new stack is a new epoch: every kept frame of the old one
is dropped, and a pending `show` resolves `superseded`. `show(index)`
resolves `{ status: "shown", index, facts, resident }`, `{ status:
"superseded", index }` when a newer `show`, `setStack` or `clear` overtook
it, or `{ status: "refused", index, code }`. An index outside the stack
throws `InvalidValue`. A frame kept in the current epoch shows without a
fetch and resolves `resident: true`. Otherwise the view sends the URL to
the decode worker it last sent that URL to. For a new URL it reuses
the worker that handled the displayed frame if idle for this view, then
falls back to
round robin. A newer demand on a worker aborts that view's older request
there. When the requested frame is already in flight as a prefetch,
the view waits for cache admission. It retires a superseded demand on
the render worker before waiting, so a late delivery cannot draw. A
failed admission falls back to a demand fetch, and so does a frame
charged above the budget, because the render worker reports admission only
for a resident frame. Under a zero budget the view prefetches nothing. `rows`, `columns` and
`facts` are the shown frame's, null before the first.

`prefetch(indices)` caches frames without drawing them, one at a time on
each idle decode worker, below every `show`. A kept index, the shown index
and an index already requested for the current stack are skipped, so after
`setStack` or `clear` an index the old stack is still fetching is requested
again. A prefetched frame never
presents, moves the shown index or changes the readback, and its cache
entry is subject to `frameBudgetBytes` like any other. A prefetched frame
that re-caches a resident entry with the same content id and extent keeps
that entry's mask and table. An index outside the
stack throws `InvalidValue` with nothing posted.

`setDisplay(display)` takes `{ window, invert, zoom, pan }`. The view copies
and checks it: `window` is null or `{ center, width, fn? }` with a finite
centre, a width above 0 and `fn` one of the three VOI functions, `zoom` is
finite and above 0, and `pan` is two finite CSS pixel values. An unknown
key is `UnknownOption` and a bad value `InvalidValue`, before anything is
posted. The view never keeps or writes the caller's object. It compares
the copy by value with the last display it posted and posts at most one
batch per animation frame, so an equal display posts nothing and a mutated
one passed again applies. At most one batch is in flight. A display wanted
while one awaits its reply is held, latest wins, and posted when that reply
arrives, so a fast pan never queues batches the render worker must draw
one by one. A refused batch is not posted again unless a newer display was
wanted. A trap or destroy settle posts nothing. The held display is
dropped, and the recovery replays the caller's newest display. The view
forgets the ended worker's batch, so a batch that worker never answered is
never posted to the new one. A display set while the new worker binds is
posted to it as well as the replay, which repeats the same value. A `show` posts a pending batch at once, past one in
flight, so the
frame it shows commits under the caller's newest display. `zoom` and `pan` are the `Zoom` and `Pan`
commands, relative to fit. `fit()` sets them back to 1 and 0 and keeps the
window and invert.

The window owner is the caller while `display.window` is set and "frame
default" while it is null, when each frame's own facts window applies at
that frame's commit. A colour frame takes no window. `invert` inverts what
is drawn: the render worker packs `SetInvert` per frame, inverse exactly
when `invert` differs from the frame's MONOCHROME1 fact, because the core's
`SetInvert` is absolute and the stack session is told no photometric. A
MONOCHROME1 frame draws minimum white, PS3.3 C.7.6.3.1.2, and inverted
draws minimum black. A colour frame inverts each channel, D-29.

While a frame's own VOI LUT item draws, a caller window is refused whole.
The view dispatches an `error` event on the host, a `CustomEvent` whose
`detail` is `{ name: "error", code: "voi-lut-active" }`, and the drawn bytes
and readback stay. A caller window still set when such a frame commits is
not applied, and the same event fires. `useFileVoiLut(false)` drops the
item through `accept_voi_lut` with enable 0, in the next display batch, so
the caller's window applies. `useFileVoiLut(true)`, the default, installs a
frame's own item at its next commit or resident show. `setStack` keeps the
setting. `defaultWindow()` is the shown frame's own pair, null for colour
or for a frame without one.

`imageToCanvas`, `canvasToImage` and `fitScale` read only the 96-byte
readback the render worker returned with its last presented, shown,
displayed or resized reply, never a zoom or pan the view holds, and answer
null before the first. The camera there maps canvas CSS pixels to image
pixels, "The mapping" in `viewport.md`, so `canvasToImage(x, y)` is `(m0 x
+ m4 y + m12, m1 x + m5 y + m13)` and `imageToCanvas` is its closed-form 2
by 2 inverse. The camera is f32, so a point is exact to f32 rounding.
`fitScale()` is the CSS length of one image column at zoom 1. It divides
by the zoom of the display batch the readback reflects. A render worker
replaced after a trap reflects seq 0, the initial display at zoom 1, until
the replayed display is accepted.

F-305 adds the overlay surface, option A. `pixelMap()` answers a frozen
`StackPixelMap` of `rows`, `columns`, `affine`, `scale` and `generation`,
or null before the first frame presented, after `clear()`, while the canvas
is replaced after a trap, and after `destroy()`. `affine` is `{ a, b, c, d,
e, f }`, image pixels to canvas CSS pixels as `x' = a x + c y + e` and `y' =
b x + d y + f`, the CSS `matrix(a, b, c, d, e, f)` order. It is the
closed-form inverse of the readback camera in `f64`, `a = m5 / det`, `b =
-m1 / det`, `c = -m4 / det` and `d = m0 / det`, with `(e, f)` the canvas
point of image `(0, 0)` and `det = m0 m5 - m4 m1`, so it agrees with
`imageToCanvas` to f64 rounding. `rows` and `columns` are the extent of the
frame the readback's bitmap draws, taken from the `presented` or resident
`shown` reply that carried its facts, which is the drawn frame even when a
newer `show` superseded it. `scale` is `hypot(a, b)`. `generation` is a
count this view advances at every change it reports, not the display
batch's `seq`, since a resize or a new frame changes the map without a new
batch.

`onView(listener)` calls `listener` with each new map, compared by value on
`rows`, `columns` and the six numbers, and with null once when the map
drops. A refused batch, an unchanged camera republished by a window change
or a resize, and a resident reshow call nothing, and a batch posted but not
answered calls nothing until its reply arrives. The call is synchronous,
from the reply's message handler, before the reply settles any waiter, so
each map reaches the listeners as soon as its readback arrives and no
older map is delivered after a newer one. A drop to null is delivered at
once, on `clear()` and when a trap's recovery or a failed mount removes
the canvas. `destroy()` calls nobody. A listener that throws is reported
through `reportError` and the rest still run. A listener that destroys the
view, or moves the map on, for example by calling `clear()`, stops the
rest, which the newer call has already reached. A listener removed during a
delivery is not called. `onView` returns a function that removes that
subscription only, and the same function subscribed twice is called
twice. `destroy()` removes every
listener before it does anything else, so nothing is called afterwards,
and `onView` after `destroy()` subscribes nothing. `pixelMap()` and
`onView` do not throw after `destroy()`, unlike the other calls, so a React
store reading them during unmount sees null.

`clear()` drops the map at once and ignores every readback the render
worker posted before its `cleared` reply, so a frame presented by a `show`
the clear overtook never brings the map back for a canvas the clear blanks.

`imageToElement(map, x, y)` and `elementToImage(map, x, y)` are pure
functions of one snapshot, so an overlay render reads one consistent map.
`elementToImage` subtracts `(e, f)` and solves the 2 by 2 system by
Cramer's rule over `a d - b c`, and answers null when that determinant
is zero or any number is not finite. Image space is the corner origin of "The mapping" in `viewport.md`,
so the centre of pixel `(i, j)` is `(i + 0.5, j + 0.5)`, PS3.3
C.7.6.2.1.1, and a mask whose pixel `(i, j)` covers `[i, i + 1) x [j, j +
1)` moves between the two spaces with no half-pixel shift. Element pixels
are canvas CSS pixels from the canvas's top-left. The canvas fills its
host, so they are the host's pixels when the host has no border or
padding. `@ocelli/core` exports both functions and the types `StackAffine`
and `StackPixelMap`.

The view adds no `pointer`, `mouse`, `wheel`, `key` or `contextmenu`
listener to the host, the canvas or the window, so an app's own handlers on
a wrapper receive every event and may `preventDefault`. Its window
listener is `resize` only.

The readback is posted when the render worker has drawn, before the
browser composites that worker's canvas, and the main thread repaints the
overlay on its own frames, so during a pan the overlay and the bitmap can
differ by a few frames in either direction, and on the development host
the overlay mostly lags. F-305 AC6 measures that with `stack.mjs
--overlay-skew`, the row `stack_view.overlay_skew` in
`tools/bench/subjects.json`, as a signed offset, and requires the overlay
within one device pixel of the bitmap 100 ms after the last `onView`. On
the Linux development host, headless Chromium at ratio 2, a 200 CSS pixel
pan over 60 frames with immediate delivery left 30 to 40 of 40 to 42
captured frames more than one device pixel apart at a load average near
0.5. The overlay lagged by up to 26 device pixels and led by at most 2,
and the last `onView` came 62 to 96 ms after the last `setDisplay`. Two
runs at a load average of 5.5 to 5.7 left 17 of 31 and 23 of 35 apart,
lagging by up to 34 and leading by up to 20. These are development
numbers, not a bound. The figure on the equipped Mac is still owed.

The view watches its canvas with a `ResizeObserver`, a
`(resolution: Ndppx)` media query and the window's `resize`, and
`resize()` asks again. It posts a resize only when the CSS box or the ratio
changed, and the render worker refits and republishes once, so the image
stays centred and keeps the caller's zoom and pan. `viewport.resized` fires
on the host after the reply.

`clear()` drops the epoch, posts `clear` to the render worker, which blanks
the canvas through `clearCpuCanvas` and releases the stack's series, and
posts a release for this view's port to every decode worker, F-300's port
scoping, so another view's staged body and fetch in flight are untouched.
It resolves when every one answered, or, for the render worker's part,
when that worker is ended first. A closed pool holds no body, so its
release half resolves at once. Whenever the view ends a render worker, by
`destroy`, by replacing it after a trap, or by giving up a worker that could
not start or bind, it first rejects every request still waiting on that
worker as a trap does, so the clear resolves, and no display or resize
waiting on the worker dispatches an `error` event. A frame whose fetch began before the
clear never draws, and the next `show` sends the stack again. `destroy()`
removes the canvas and disables the seam before it returns, which fires
`viewport.unmounted` once, terminates the render worker and disconnects its
port. A second `destroy` does nothing, and every other call afterwards
throws `InvalidOptions`, except `show`, which resolves `refused`
`destroyed`.

A render worker trap during a `show` replaces the canvas and the worker
once: a new canvas is appended and bound, the caller's newest display is
posted, the stack is sent again, and the `show` retries. A second trap in
the same `show` after the replacement bound resolves `refused` `trap`. A
trap during the replacement's bind, like a refused bind, resolves `refused`
`render-worker-unavailable` and leaves the view unavailable. A trap with no
`show` in flight replaces nothing at once: the last frame stays drawn, a
display set meanwhile is held for the replay, and the next `show` replaces
the canvas and the worker. That recovery drops the stack's epoch, so
indices queued for `prefetch` before it are dropped and must be asked for
again. The render worker drains the
event ring once per animation frame and posts the copy as one `events`
message, D4, and the view dispatches each named event on the host.

The render worker messages this story adds, beside F-300's: `bind` takes an
optional `budget`. `display { id, seq, buffer, invert, window, fileLut }`,
with `buffer` the packed `Zoom` and `Pan`, answers `displayed { ok, seq,
state }` or `{ ok: false, code }`, `voi-lut-active` among the codes. `clear`
answers `cleared`. A port frame carrying `prefetch: true` is cached through
the session's `cache_frame` export, or `cache_frame_u16` for a u16 wire,
never committed, selected or published, and answered `cached { ok, index,
epoch, facts }`. A frame the session kept nothing of, under a zero budget
or charged above the budget, is answered `cached { ok: false, index, epoch,
code }` with code `cache`, and the view prefetches that index no more in
that epoch. A zero budget prefetches nothing. Every
`presented`, `shown`, `displayed` and `resized` reply for a frame on screen
carries `seq` and `state`, the readback copy.

F-302 adds the view's release calls. `releaseFrame(index)` releases the
cached frame of the entry at `index` in the current stack and resolves true
when the render worker's cache held it, false otherwise. The view sends the
key it installed for that entry, so every index whose entry is the same
frame of the same URL is released with it. `release()` releases every frame
the render worker caches, of every stack the view gave it, through
`releaseSeries` per series, and resolves the frame count. Neither blanks the
canvas. The frame on screen stays drawn, since the session keeps its
committed samples outside the cache, so `index`, `facts`, `pixelMap()` and
the readback stay, a resize redraws it, and a `show` of that index with no
other `show` in flight still resolves at once. Every other released index is
fetched by its next `show`, with no resident show asked first, and is
prefetched again by `prefetch`. An index outside the stack throws
`InvalidValue`, and either call on a destroyed view throws
`InvalidOptions`, each with nothing posted. Both resolve and never reject:
false or 0 without `OffscreenCanvas`, after a failed mount, when the
worker refused the message, when the worker has trapped, which is sent
nothing, and when a trap, a recovery or `destroy` ends the worker before
it answers. A release made while the canvas binds, or while a recovery
binds a replacement, is posted once the bind is accepted. The view forgets
its kept facts for what it released at the call and again at the reply,
unless `setStack` or `clear` replaced the stack meanwhile, so a frame the
worker cached before it ran the release is not taken as kept. A release in
flight across `setStack` reaches the worker before the new stack's frames,
so it releases what the old stack cached and leaves the new stack's frames
cached. The pool closing does not touch the render worker's cache.

The render worker messages F-302 adds: `release-frame { id, series,
instance, frame }` calls `releaseFrame` with that key and forgets every kept
index of the current stack keyed the same, and `release { id }` calls
`releaseSeries` for every series of every stack the worker installed and
forgets every kept frame. Both answer `released { ok, count }`. A
malformed `release-frame` is refused before any export call, an unknown
field `UnknownOption` and a series that is not a `bigint` in `u64`
`InvalidValue`.

`StackDecodePool.releaseBodies()`, F-302, is the page-level purge of the
decode workers. It posts an untagged `release` to every decode worker of
the pool, which drops its staged body whichever views' ports it served and
aborts every fetch in flight, for every view, so a `show` waiting on one
resolves `refused` `aborted`. It resolves the number of workers that held a
body. A `release-refused` answer, a decode worker's trap and the pool's
close count nothing, and a closed pool resolves 0 with nothing posted.

### Purge pattern

The library holds no registry of views, so a page-wide purge is the app's:
it keeps its own set of views, as it keeps their `onClear` handlers, and
calls each. The migration target's cache calls map as follows.

| Incumbent | Ocelli |
|-----------|--------|
| `imageCache.purgeCache()` on a study change | `view.release()` on each view the app holds, then `pool.releaseBodies()`, then `view.setStack(newEntries)` |
| `dataSetCacheManager.purge()` | `pool.releaseBodies()` |
| a purge on sign-out, 401, permission change or another tab's clear | `view.destroy()` from each view's `onClear` handler, then `pool.close()` |
| a load landing after a purge is dropped (`purgeEpoch`) | `setStack` and `clear` install a new epoch, and the render worker refuses an older epoch's frame before it is cached, so the app keeps no epoch of its own |
| `removeImageLoadObject(imageId)` | `view.releaseFrame(index)` |
| `dataSetCacheManager.unload(uri)` | nothing per file: a decode worker holds one staged body, replaced by its next fetch, and a read buffer sized to the largest body it read since its last release, at most 64 MiB, both dropped by `releaseBodies()` |

`releaseBodies()` aborts every view's fetch in flight, so a study change
calls it before the new study's first `show`, not after.

`@ocelli/react` adds `useStackView(host, options)`, one view per mount
destroyed on unmount, and `OcelliStackView`, which calls `setStack` when
`entries` changes by value, `show` when `index` changes, and `setDisplay`
when `display` changes by value. `viewRef` receives the view, and null when
it is destroyed.

The React bindings forward `petInterpolation` to the Core stack view.
Changing it replaces the view, as with the other worker creation options.

F-305. `OcelliStackView` renders an outer `<div>` that takes `className`
and no inline style, so the caller's class positions and sizes it,
`absolute inset-0` inside a positioned parent included. Inside it a box
with `position: relative`, width and height 100% holds the view's host
`<div>`, in flow at width and height 100%, and after it, when the
`overlay` prop is given, an overlay `<div>` with `position: absolute` and
`inset: 0`. The host has no border or padding, and the overlay sets
`pointer-events: none`, so an app opts each child in with `pointer-events:
auto`. `overlay(map)` is called with the view's `pixelMap()` and again at
every `onView`, null before the first frame and after `clear()`.
`useStackPixelMap(view)` is that subscription alone, through
`useSyncExternalStore`, for a port that keeps its own component around
`useStackView`.

## Browser matrix

`certifyRow` recomputes one matrix row. A caller-supplied status is
ignored. A missing observation is `not-run`. A row is `certified` only
when the exit code is 0, the resolved tier equals the expected tier, and
the renderer string is non-empty. Tier B is certified only when that
string does not contain `SwiftShader`. Tier C is certified only when the
resolved tier is C and the string does contain `SwiftShader`. A
`SwiftShader` string with expected tier B returns null. Any other
finished run is `observed`. Tier A is observed and is not certified.
The committed matrix has no observation, so every named row is
`not-run`. The function does not launch a browser.

## Cold start

`startupArtifact` returns `pkg/ocelli_wasm_bg.wasm` for `render` and
`pkg-decode/ocelli_wasm_bg.wasm` for `decode`. Any other role returns
null. `summariseColdStart` adds `glue`, `fetch`, `compile`,
`instantiate` and `firstCall` only when the profile is `release` and
every phase is finite and at least 0. `summariseFirstFrame` returns the
caller interval on that same rule. A dev profile returns null. The
functions do not read the 2.3 ms baseline and do not close gate A4.
Tiers A, B and C are not applicable.

## Keyboard actions

`keyAction` returns a pan name for `ArrowLeft`, `ArrowRight`, `ArrowUp`
and `ArrowDown`. Shift changes `ArrowUp` to `scroll-previous` and
`ArrowDown` to `scroll-next`. A shifted horizontal arrow stays a pan.
`+` and `=` zoom in. `-` zooms out. Any other key returns null. The
match is case-sensitive. The function does not listen and does not move
a camera. Tiers A, B and C are not applicable. The key map is the
approved local plan.

## Migration order

`nextMigrationKind` returns `stack`, then `mpr`, then `volume`, and only
when the done list is a prefix of that order. An empty list returns
`stack`. The finished list returns null. A skip, a duplicate or an
unknown name returns null. The function does not rewrite the list and
does not flip a flag. Tiers A, B and C are not applicable. The page is
`docs/lld/playbook.md`.

## Stable claim

`mayClaimStable` returns true only when D-22 is closed, the matrix row
count is an integer of at least 1, and the certified count is that same
integer. Every other input returns false. `removalMinorsRemaining`
returns null for `0.x` and for `patch`, 1 for `minor`, and 0 for
`major`. Any other channel returns null. The functions do not publish
and do not change the workspace version. Tiers A, B and C are not
applicable. The page is `docs/lld/release-policy.md`.

## Provenance class

`classifyProvenance` returns `recorded` when the message has one
`Ocelli-Verify` line and one `Ocelli-Generated-By` line, and that verify
line has the fields `profile`, `gates`, `corpus` and `tree`. A field
starts after whitespace or the colon. A longer token does not count.
It returns `missing` when neither trailer line is present and there is
no agent co-author line. It returns `forged` when an agent co-author line is
present, when only one trailer line is present, when a trailer line is
duplicated, or when the verify line lacks one of those four fields. The
agent tokens are Claude, Codex, GPT and Copilot, matched without regard
to case, after `Co-Authored-By:`. A `Co-Authored-By` line that names
none of those tokens does not by itself forge the message. The function
does not write a trailer. `recorded` does not prove the named tree
matches a commit. `missing` is not success. Comparison fields are not
required. Tiers A, B and C are not applicable.

## Example layout

The example page layout section calls `overlayGrid`, `stackDrag`,
`referenceLines` and `referenceCursor`. The grid count is the returned
line count. The drag line is the stack step. The two reference lines are
labelled horizontal and vertical. The cursor is the caller point. Full
screen reads unavailable when `document.fullscreenEnabled` is not true.
Prior studies, linked scroll, synced window, MPR, slab, volume rendering
and fusion read unavailable. Those controls are F-203. The section does
not draw and it does not add a formula. Tiers A, B and C are not
applicable.

## Example manipulation

The example page manipulation section calls `windowDrag`, `windowRegion`,
`rotationDrag`, `orientationQuadrant`, `orientationMarker`,
`magnifyCircle`, `scaleLength`, `cropPlanes`, `packCommands` and
`describeError`. Preset, flip and colour map are packed for viewport 1
and the page shows the packed length. The packed bytes are the command
evidence. Window centre follows the horizontal drag and width follows
the upward drag. The page can change the rotation drag, the magnify
scale and the crop count. The default button uses rotation x 512, a
null magnify scale and one plane. The crop line is crop planes. It is
not a display shutter. One to one, histogram and four corners read unavailable. Those
controls are F-204. The section does not draw and it does not add a
window formula. Tiers A, B and C are not applicable.

## Example measurement

The example page measurement section calls `persistMeasurements`,
`loadMeasurements`, `putAnnotation`, `annotationsForFrame`,
`undoAnnotation`, `writeTid1500`, `readTid1500`, `keyImageMark`,
`keyAction` and `createPointerDispatch`. The page passes 12.5 mm for
the stored document and for the TID item. The TID line is the number
`readTid1500` returns. Each button run starts a new annotation state, and undo of
that one put is empty. A touch pointer down is `touch.start`. A mouse
down is `pointer.down`. The metadata browser and preferences read
unavailable in this demo. F-249 delivered the metadata browser page-local to
the folder viewer, the Headers sheet over the displayed instance with its
search, VM column, depth indentation and remote branch, and this demo panel
has none. Preferences are not built here:
F-205 keeps them page-local to the folder viewer in one versioned, validated
schema, and this panel's preferences are retired by name. Secondary capture stays on the
document panel. The section does not parse DICOM tags and it does not
add a writer. Tiers A, B and C are not applicable.

## Rust frame admission and ICC metadata

`ocelli_cache::DecodedFrame::new(description, plane, samples)` returns
`Result<DecodedFrame, ShapeRejection>`. The rejection exposes its `ShapeError`
and returns the original `samples: Vec<u8>`. Description validity and byte
count precede exact sample length and plane dimensions, so refusal reasons are
stable when more than one property disagrees. The description is the decoded
output layout, including an interleaved RGB decoder output.

`ocelli_dicom::icc_profile_element(&MetadataSet)` returns
`Option<&MetadataElement>` for the top-level ICC Profile element. It allows a
caller to distinguish absence from every present value through one lookup.
The existing `has_icc_profile` and `icc_profile` helpers remain available.

`ocelli_wasm::SessionError::Shape` reports a committed buffer whose byte count
is neither four nor twelve times its extent's pixel count. A rejection occurs
before storing or caching samples. The current bulk slot is consumed once,
and a valid prior display remains intact. JavaScript commit exports retain
their existing numeric refusal result.
