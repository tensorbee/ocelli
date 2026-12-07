# F-203, Orthographic and oblique MPR in the single showcase viewer

**Status**: approved
**Epic ref**: E38.13
**Sprint**: S49
**Estimate**: 6w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate, not measured capacity
or a calendar promise. This draft is intake for the normal pre-implementation
design round, not authorization to skip its API and numerical review.

## Normative source, transcribed

`docs/hld/05-rendering.md:20`, section 7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders,
storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's
downlevel profile: fragment shaders only, no compute, no storage buffers, a
conservative 3D-texture floor of 256. Every feature declares the tier it
needs; the tier resolves once at startup.
```

`docs/hld/16-volume-representation.md:19-27`, section 19, the normative
volume struct this story consumes:

```rust
pub struct Volume {
    pub dims: [u32; 3],
    pub spacing: [f64; 3], // mm
    pub origin: Pt<World>, // IPP of the first slice
    pub direction: glam::DMat3, // derived from ImageOrientationPatient
    pub voxel: VoxelKind, // U8 | I16 | U16 | F32
    pub data: VoxelStore, // one contiguous allocation, x fastest
    pub levels: Vec<Level>, // multiscale; level 0 is full resolution
    pub present: bitvec::BitVec, // per-slice, for progressive assembly
}
```

`docs/hld/23-performance-rules.md:20-28`, section 26:

```text
- No allocation in the render loop.
- One queue.submit() per frame.
- Prefer a uniform update to a texture update. Window/level is thirty-two
  bytes, not a re-upload.
- Batch pointer events into one command buffer per animation frame. Never
  cross the boundary per event.
- Measure with the benchmark harness before optimising anything. The
  intuitions that work in JavaScript do not transfer.
```

`docs/hld/14-the-boundary-in-code.md:39-58`, section 17.2, the bulk channel
the instance bytes ride, in the one order that is correct:

```typescript
#[wasm_bindgen]
impl Session {
    /// Reserve `len` bytes and return a pointer into linear memory.
    pub fn alloc(&mut self, len: usize) -> *mut u8 { /* ... */ }
    /// Hand ownership back; `ptr` must be the value returned by `alloc`.
    pub fn commit_frame(&mut self, ptr: *mut u8, len: usize, meta: &FrameMeta) { /* ... */ }
}
// packages/core/src/bulk.ts -- the ONLY correct order
const ptr = session.alloc(bytes.byteLength);
// Build the view AFTER the allocation. Use it immediately. Let it go.
new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
session.commit_frame(ptr, bytes.byteLength, meta);
```

with the trap the same section states at line 58: "NEVER CACHE THE VIEW A
module-level const HEAP = new Uint8Array(wasm.memory.buffer) is the classic
failure. Any wasm memory growth relocates the ArrayBuffer and detaches every
outstanding view".

`docs/hld/14-the-boundary-in-code.md:60-81`, section 17.3, the event ring
the worker's answers ride:

```rust
// ocelli-wasm/src/ring.rs -- single producer (Rust), single consumer (JS)
#[repr(C)]
pub struct RingHeader {
    pub head: u32, // producer writes
    pub tail: u32, // consumer writes
    pub cap: u32, // power of two
    pub dropped: u32, // overflow count; nonzero means JS is not draining
}
#[repr(C)]
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

`docs/hld/21-worker-protocol.md:20-29`, section 24, the protocol the two
existing workers already follow and the volume worker joins:

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
// Always transfer, never copy:
// worker.postMessage(msg, [msg.buffer]);
```

with the role rule the same section states:

```text
Three roles: the main thread, N decode workers each with its own
WebAssembly instance, and one render worker owning the GPUDevice and every
OffscreenCanvas. Decode workers never touch the GPU; the render worker
never decodes.
```

`docs/hld/16-volume-representation.md:33-37`, section 19, the layout rule
and the brick decomposition the volume carries:

```text
- **Layout.** One contiguous allocation, x fastest then y then z. Slice n
  starts at n \* dims\[0\] \* dims\[1\] \* bytes_per_voxel. Do not introduce
  a per-slice Vec; the whole point is a single upload region.

- **Bricks and a level axis, from the start.** The volume carries a
  multiscale level axis and 128³ brick decomposition even when a series fits
  comfortably. Phase 1 uploads every brick; §30 makes residency selective.
  Retrofitting a level axis into a volume model that never had one is the
  rewrite cornerstone3D cannot afford.
```

Decision D11 (`docs/hld/11-decision-log.md:32`) is the residency rule the
worker applies host-side under `VOLUME_RESIDENCY_BYTES`, quoted as one row
of the decision log: "Chunked
residency is the default path", the rejected alternative "Brick only above
a size threshold", the consequence "Bounded GPU memory becomes a claim, not
a fallback". Decision D5 (`docs/hld/11-decision-log.md:26`) is the
concurrency rule the volume worker inherits: "Single-threaded, one instance
per worker", so three cells' requests serialize inside one worker and no
volume for one key is constructed twice.

`docs/hld/B-parity-surface.md:24`, Appendix B, the row this story touches:

```text
| Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR,
VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
```

D-11 (`docs/hld/DEVIATIONS.md:28`) pins the parity reference to
cornerstone3D 5.8.2, because v5.8.9 does not exist. D-07
(`docs/hld/DEVIATIONS.md:24`) requires every tier-gated feature to declare
its CPU answer.

DICOM PS3.3 C.7.6.2, Image Plane Module, transcribed from the current
standard text at dicom.nema.org:

```text
Pixel Spacing (0028,0030), Type 1: "Physical distance in the patient between
the center of each pixel, specified by a numeric pair - adjacent row spacing
(delimiter) adjacent column spacing in mm. See Section 10.7.1.3 for further
explanation."

Spacing Between Slices (0018,0088), Type 3: "Spacing between adjacent slices,
in mm. The spacing is measured from the center-to-center of each slice."

C.7.6.2.1.1: "Image Position (Patient) (0020,0032) specifies the x, y, and z
coordinates of the upper left hand corner of the image; it is the center of
the first voxel transmitted. Image Orientation (Patient) (0020,0037)
specifies the direction cosines of the first row and the first column with
respect to the patient."

Equation C.7.6.2.1-1 maps an integer pixel location (i,j) to the patient
coordinate system as Pxyz = Sxyz + Xxyz * (delta-i) * i + Yxyz * (delta-j) * j,
where, in the standard's own words:
  Sxyz  "The three Values of Image Position (Patient) (0020,0032)."
  Xxyz  "The Values from the row (X) direction cosine of Image Orientation
         (Patient) (0020,0037)."
  Yxyz  "The Values from the column (Y) direction cosine of Image
         Orientation (Patient) (0020,0037)."
  i     "Column integer index to the image plane. The first (entire) column
         is index zero."
  delta-i  "Column pixel resolution of Pixel Spacing (0028,0030) in units of
            mm."
  j     "Row integer index to the image plane. The first (entire) row index
         is zero."
  delta-j  "Row pixel resolution of Pixel Spacing (0028,0030) in units of mm."

"Additional constraints apply: The row and column direction cosine vectors
shall be orthogonal, i.e., their dot product shall be zero. The row and
column direction cosine vectors shall be normal, i.e., the dot product of
each direction cosine vector with itself shall be unity."
```

So the first PixelSpacing value is the distance between adjacent rows and
rides the column cosine. The second value is the distance between adjacent
columns and rides the row cosine. This ordering is the exact place where the
sprint's non-square-pixel defect lives.

The sprint's defect class, `docs/sprints/CURRENT_SPRINT.md:61`, quoted as two
separate sentences of one paragraph (the ellipsis joins them, and the second
sentence names F-252 and F-254's cases, not F-203's):

```text
F-203's MPR, F-253's slabs and F-254's fusion resample a source volume, and
the quietly wrong case is sampling it in voxel index order while calling the
result patient space, which shows a shifted or sheared copy of the anatomy.
...
the quietly wrong cases are scaling the column direction with
PixelSpacing[1] instead of PixelSpacing[0], which stretches positions along
the column direction by the ratio of the two spacings on non-square pixels,
and is invisible on square ones, and taking slice spacing from a
SpacingBetweenSlices tag instead of from consecutive projected IPPs, which
misplaces every slice when frames overlap or gap.
```

The refusal rule this plan's refusals follow, `CURRENT_SPRINT.md:61`, quoting
F-242's plan there: "A corrupt slice refuses the frame by name and keeps the
last good frame. No error concealment is applied".

## What the specification does not cover

The HLD specifies the boundary (section 17), the worker protocol (section
24), the `Volume` struct with its layout and brick rule (section 19) and the
tier rule (section 7), but says nothing about MPR controls, the volume
worker's message contract, the per-cell mode vocabulary or the plane request
and reply fields. Grep over `docs/hld/` for MPR, reslice, orthographic,
sagittal and coronal returns only the tier paragraph, the migration order
("stack viewports first ... then MPR, then 3D",
`docs/hld/09-migration.md:24`) and the Phase 1 scope line
(`docs/hld/01-purpose-and-scope.md:24`). This plan therefore decides, and a
reviewer should challenge, the following:

1. The volume worker's message contract and its request and reply fields.
   The reply's fact vocabulary follows the plane facts the native design
   already named (width, height, column and row spacing, edge letters, the
   `Absent` count), carried as worker messages rather than route JSON.
   Exact keys are implementation detail.
2. Control placement in `page.html`. An orientation mode per viewport cell
   (stack, acquired, axial, sagittal, coronal, oblique), a slice or index
   control per cell and an oblique angle input join the existing viewport
   controls next to the tile-mode vocabulary
   (`examples/folder-viewer/src/page.html:1266`). Stack is the way back out
   of MPR: it returns the cell to the acquired frame, where the per-frame
   tools work again. The named planes are patient-space planes resolved in
   Rust inside the worker (the lead architecture's item 3, and the earlier
   ruling for D2, which stands).
3. Per the earlier ruling 2, which stands, MPR is an orientation mode of
   each viewport cell, chosen per cell, and the page's layout picker already
   offers 1 by 1 up to 3 by 3 cells (`page.html:898-908`, help text
   `page.html:1265`). An MPR preset sets the 3 by 1 arrangement, one row of
   three cells, `data-columns` 3 and `data-rows` 1 (`page.html:901`, where
   the picker's "1 by 3" button at `page.html:905` is one column of three
   rows and is not the preset), whose three cells show the patient-space
   axial, sagittal and coronal planes of the outlined cell's series, sharing
   one volume resident in the worker. A separate MPR-only layout is still
   not built. Tile mode stays out of scope.
4. A folder holding slices of more than one frame of reference or more than
   one orientation group refuses MPR by name instead of picking a candidate,
   because `group_volumes` returns one candidate per group
   (`crates/ocelli-volume/src/lib.rs:148-164`, `docs/lld/volumes.md:30-34`)
   and choosing one silently would draw a partial volume.
5. Where the page gets the instance bytes on each route. Measured, not
   assumed. On the local route the page posts the `File` object itself to
   `/file` (`countedFilePost`, `page.html:4677-4684`, `body: file`) and
   reads no full body today. Its one full read is the marks document reader
   (`bytes = new Uint8Array(await file.arrayBuffer())`, `page.html:11249`)
   and its liveness probe reads one byte
   (`file.slice(0, 1).arrayBuffer()`, `page.html:6855`), so the volume
   route adds one named read, stated in Scope. On the remote route only
   the selected instance's body exists in the page today:
   `fetchSelectedInstance` starts a new intent and `#beginIntent` aborts
   every live job and releases the staged one
   (`dicomweb-viewer.ts:1030`, `dicomweb-viewer.ts:495-509`), so every
   other slice of the series needs a fetch the one-instance provider
   cannot run concurrently. That body is a `multipart/related` payload
   with a boundary (`#collectInstance` returns `{ raw, boundary }`,
   `dicomweb-viewer.ts:1068-1123`, `maxResponseBytes` 32 MiB at line 1090)
   and `#postInstance` posts it to `/dicweb/instance`
   (`dicomweb-viewer.ts:1125-1144`). The selected instance is not fetched
   twice, and the series retrieval the other slices need is phase 2 of the
   bytes route, designed in Scope.
6. No tolerance, error bound or deviation is changed by this plan.

## Problem and reproducer

At the current source tree, open the folder viewer, open a local folder of
axial CT slices, and look for a way to view the series as sagittal or
coronal or an oblique plane. There is none. `more.html` records the gap:
"Orthographic and oblique MPR are built in the library"
(`examples/folder-viewer/src/more.html:356`) and the F-203 row reads
"No MPR viewport on Images" (`more.html:166`). The library capability exists
and is tested in the crates. The showcase viewer cannot reach it.

The reproducer is concrete. `Volume::reslice`,
`Volume::reslice_oblique`, `present_plane` and `present_cpu_plane` all exist
and pass their crate tests. The viewer's local route draws a stack by
posting each file to `POST /file` (`examples/folder-viewer/src/page.html:4680`)
and painting per-frame grey replies from `POST /preview` into a 2D canvas
(`page.html:7302-7330`). Nothing server-side ever assembles a `Volume` for
the viewer, and nothing page-side offers a plane. Nothing wasm-side offers
one either: the crate sources under `crates/ocelli-wasm/src` are
`canvas.rs`, `cpu_resize.rs`, `lib.rs`, `panic.rs`, `remote.rs`,
`remote_waveform.rs`, `session.rs`, `tier_label.rs`, `video.rs` and a
`video/` directory, and grep finds no reslice or volume export there. That
boundary gap is what the lead architecture's new exports close.

This is a story because the capability is split across the boundary between
the library and the user-facing application, which is exactly what the
backlog row and the More audit record.

## Scope, API and compatibility

In scope, both routes end to end in two phases, the browser worker route the operator's
GPU route ruling fixes:

- The Cargo feature. A `volume-worker` feature in
  `crates/ocelli-wasm/Cargo.toml`'s `[features]` block
  (`Cargo.toml:88-163`), in the pattern of `video-worker`
  (`Cargo.toml:121-145`), which implies `render-worker`, so the module is
  the render surface beside the decoder. Its edges are the `decode-worker`
  set plus the volume surface: `dep:ocelli-volume`, `dep:ocelli-dicom`,
  `dep:ocelli-pixel`, `dep:ocelli-codec` with `ocelli-codec/image` (the
  decode-worker's exact codec edge, `Cargo.toml:158-163`). No
  `dep:ocelli-cache` edge exists, because `ocelli-cache` is a non-optional
  dependency of the crate (`Cargo.toml:192-193`) and `dep:` names an
  optional dependency, so naming it in a feature list is a cargo manifest
  error. `ocelli-volume` is not a dependency of `ocelli-wasm` today, so the
  write set adds the optional declaration
  `ocelli-volume = { path = "../ocelli-volume", optional = true }` beside
  the other optional edges, with a comment naming the volume-worker feature
  as its only user. The named user is `bin/ocelli.sh wasm-volume`,
  satisfying the no-flag-without-a-named-user rule the manifest records at
  `Cargo.toml:169-173`. The default and the shipping render module are
  unchanged (`Cargo.toml:115`): its dependency set and its size budget stay
  what F-110 and F-241 recorded (`Cargo.toml:89-100`). The shared
  `ocelli-codec` declaration stays `default-features = false` with `video`
  and is not duplicated (`Cargo.toml:107-112`), so the volume module also
  links the demuxer the `video` feature carries, its size budget records
  that cost, and this is accepted rather than a second declaration.
- The graph check. `scripts/decode_graph_check.py`'s manifest loop refuses
  any feature other than `video-worker`, `decode-worker` or `mpeg2-worker`
  that names `dep:ocelli-codec`, `ocelli-codec/...`, `dep:ocelli-dicom` or
  `ocelli-dicom/...` (`scripts/decode_graph_check.py:237-258`), so the write
  set adds `volume-worker` to that loop's accepted names with an exact-set
  assertion in the decode-worker's pattern, and a `cargo tree` graph check
  in the `graphs()` pattern (`scripts/decode_graph_check.py:427-440`) that
  pins what the volume build links.
- The build command. A new `wasm-volume` case in `bin/ocelli.sh` beside
  `wasm-decode` (`bin/ocelli.sh:815-825`) and `wasm-video`
  (`bin/ocelli.sh:827-855`): `wasm_remap_config`, then `wasm-pack build
  crates/ocelli-wasm --target web --out-dir pkg-volume --
  --no-default-features --features volume-worker --config "$WASM_REMAP"`.
  Release, same profile.
- The pack directory and the size record. The artefact lands in
  `crates/ocelli-wasm/pkg-volume` as `pkg-volume/ocelli_wasm_bg.wasm` (the
  decode record names its sibling at `ci/wasm-decode-size.json:4`). A new
  `ci/wasm-volume-size.json` records the measured bytes, the tolerance and
  the note, in the shape of `ci/wasm-decode-size.json:1-5`. A new
  `check_volume_size()` beside `check_decode_size()`
  (`scripts/pin_and_size_check.py:605`) carries `VOLUME_BUDGET` and
  `VOLUME_PKG` beside `DECODE_BUDGET` and `DECODE_PKG`
  (`scripts/pin_and_size_check.py:93-94`) and joins both return points of
  `check_size` (`scripts/pin_and_size_check.py:778`), the composed return at
  `:801` and the extend at `:815`. An `--accept-volume` flag beside
  `--accept-video` (`scripts/pin_and_size_check.py:1186`) has an
  `accept_volume_budget()` following `accept_video_budget()`
  (`scripts/pin_and_size_check.py:906`), and joins the pre-write path scan
  that gates every accept flag: the scan condition at
  `scripts/pin_and_size_check.py:1223` gains `args.accept_volume` and the
  guarded accept call at `scripts/pin_and_size_check.py:1227` gains its
  `--accept-volume` arm in the `if ... and not path_problems` shape. An
  export check beside `check_decode_exports`
  (`scripts/pin_and_size_check.py:587`) pins the volume bindings' surface:
  the volume exports plus the canvas and CPU canvas exports the
  render-worker feature implies, and no pixel getter. It also asserts the
  `cpu_resize` render-only export is absent, which requires
  `not(feature = "volume-worker")` added to that cfg in
  `crates/ocelli-wasm/src/lib.rs:45-52`, because `volume-worker` implies
  `render-worker` and not `video-worker`, so the cfg as it stands would
  silently acquire the F-265 export into the volume module. The unit suite
  the `wasm` arm runs (`bin/ocelli.sh:461-462`) patches every package and
  record constant by name in `setUp` and `main()`
  (`scripts/tests/test_pin_and_size_check.py:538-563`), so the write set
  patches `VOLUME_PKG`, `VOLUME_BUDGET` and `VOLUME_EXPORTS` there, plants
  the volume record and package, and adds the volume accept tests in the
  video tests' shape (`:842`, `:887`). An unpatched `VOLUME_PKG` would point
  at the real tree, and the missing-build message's `relative_to(ROOT)`
  (`scripts/pin_and_size_check.py:613`) would raise against the patched
  `ROOT`. `pkg-volume` joins the shipped-pack presence rule at
  `scripts/pin_and_size_check.py:732-733`, and a `volume-worker` exact-set
  test joins `scripts/tests/test_decode_graph_check.py`.
- Serving and the gate arms. `serve.rs`'s `library_reply` serves fixed
  `/lib/` assets and 404s any other path under `/lib/`
  (`examples/folder-viewer/src/serve.rs:935-943`), so the write set adds the
  routes `/lib/ocelli-volume/ocelli_wasm.js` and
  `/lib/ocelli-volume/ocelli_wasm_bg.wasm` beside the video module's fixed
  paths (`serve.rs:975-980`), with the missing-build error carrying
  `X-Ocelli-Error: wasm` so the lazy load can name what is absent
  (`serve.rs:942-943`). The worker script itself is not a file on disk to
  the server: the existing worker scripts are `include_str!` constants
  (`serve.rs:60-61`) served by fixed routes (`serve.rs:823-828`) through
  `worker_script_reply` (`serve.rs:841-853`), which sets
  `reply.worker_policy`, whose policy carries `'wasm-unsafe-eval'` because
  the worker's wasm compile obeys the worker response's policy and not the
  page's (`csp.rs:58-68`). With only the `/lib/ocelli-volume/` routes,
  `/volume-worker.js` returns 404 and the worker cannot compile the module,
  so the write set adds a `VOLUME_WORKER` `include_str!` constant, a
  `/volume-worker.js` route through `worker_script_reply`, the `csp.rs` doc
  line naming three worker responses, and the route test beside
  `serve.rs:6250-6270` listing the three routes. The gate's `wasm` arm builds `wasm`, `wasm-decode`,
  `wasm-video` and `wasm-mpeg2` before the size check
  (`bin/ocelli.sh:448-452`) and lints the video-worker feature
  (`bin/ocelli.sh:453-457`), so the write set adds `wasm-volume` to that
  build list with a clippy line beside the video one, adds `wasm-volume` to
  the browser arm's build list (`bin/ocelli.sh:331-332`) and adds `mpr.mjs`
  to the browser arm's case list. The `test` arm's feature-gated lines gain
  `cargo test -p ocelli-wasm --no-default-features --features volume-worker`
  beside the video-worker and mpeg2-worker lines (`bin/ocelli.sh:178-186`,
  whose comment records the pass 2 S5 gap this pattern closes), and a host
  clippy line for the feature joins them, because a feature-gated module
  compiles in no gate run otherwise. `.gitignore` gains
  `crates/ocelli-wasm/pkg-volume/` beside the pkg and pkg-decode entries
  (`.gitignore:28-29`) and `eslint.config.js` gains the `**/pkg-volume/**`
  ignore beside the pkg-video one (`eslint.config.js:212-215`).
- One new lazily loaded wasm module and one worker script. The page loads
  the volume module only when a cell enters an MPR mode, the rule the video
  module states ("loaded only when a video is opened",
  `Cargo.toml:96-98`). The worker script is a new
  `examples/folder-viewer/src/volume-worker.js` beside `decode-worker.js`
  and `render-worker.js`, served by `serve.rs`'s fixed `/volume-worker.js`
  route like the other two worker scripts. Each MPR cell creates a dedicated canvas element
  on its first entry to an MPR mode and transfers it to the volume worker
  once (`element.transferControlToOffscreen()`,
  `packages/core/offscreen-canvas.mjs:147`), bound through the existing
  attach path `attachOffscreenCanvas(viewport, canvas, css_width,
  css_height, dpr)` (`crates/ocelli-wasm/src/canvas.rs:75-92`), whose table
  serves up to `CAPACITY` 8 viewports on one context and one `RenderGraph`
  (`canvas.rs:25-42`), a module compiled only on wasm32 (`lib.rs:42-43`).
  The worker's own per-cell table in the host-compiled part of volume.rs
  holds the same `CAPACITY` 8 and refuses a ninth cell by name before any
  bind, on every tier, so the host test can drive the guard, and the canvas
  table's `row_index` refusal (`canvas.rs:152-156`) stays as the second
  line of defence on tiers A and B. The element is kept hidden while the cell is in
  stack mode and reused when the cell re-enters MPR, because a transferred
  element cannot get a 2D context again and the stack route paints its
  canvas with a main-thread 2D context (`paintGrey`,
  `page.html:7302-7330`), so the stack canvas stays main-thread owned, or
  render-worker owned where the cell already shows a transferred canvas
  (`render-worker.js:56-57`'s once-per-spawn bind), and the MPR element is
  always a separate element. On tier C the module keeps its own
  per-viewport CPU canvas table in `crates/ocelli-wasm/src/volume.rs`, one
  slot per MPR cell, storing each cell's `OffscreenCanvas` in its viewport
  row, blitting the `present_cpu_plane` output into it and publishing the
  presented kind 6 (`crates/ocelli-viewport/src/boundary.rs:216`). Each
  slot also holds its last plane and its presence mask, so a `window`
  message re-presents the held plane without a re-reslice.
  `bindCpuCanvas` (`canvas.rs:817-835`) and `publishCpuCanvas`
  (`canvas.rs:873-876`) are not used: `bindCpuCanvas` takes no viewport and
  stores one thread-local canvas whose slot a second bind replaces
  (`canvas.rs:761-768`, `canvas.rs:970-976`), and `publishCpuCanvas`
  publishes the session's committed frame (`canvas.rs:873-876`, through
  `stage_committed` at `canvas.rs:1069-1074`), which is not the plane the
  worker drew.
- The new wasm exports, in a new `crates/ocelli-wasm/src/volume.rs` declared
  by `crates/ocelli-wasm/src/lib.rs` under
  `#[cfg(all(feature = "volume-worker", any(test, target_arch = "wasm32")))]`,
  the video module's pattern (`lib.rs:60-65`), with the canvas-accessor,
  `OffscreenCanvas` and `recover` calls in a wasm32-only submodule and the
  parse, assemble, residency, probe, facts, tier C raster-into-bytes and
  recovery decision in the host-compiled part, so the module's host tests
  compile in the `test` arm. `wasm-bindgen` stays in `ocelli-wasm`
  only. Every identity and ticket parameter is `u32`, and the plane index
  and angles are `f64`: wasm-bindgen maps a `u64` to a JS
  `BigInt` and throws on a `Number` argument, the pattern `bulk.ts` shows in
  `StackFrameKey.series: bigint` (`bulk.ts:136-140`), and the message
  contract's `series` is a page number, so no export needs a
  `u64`. The existing ticketed bulk exports are the pattern
  (`session.rs:1680-1688`, `session.rs:1749-1756`), and the new surface is:
  `volume_alloc(len: u32) -> u32`, in the shape of `alloc`
  (`session.rs:1680-1683`). `volume_bulk_ticket() -> u32` and
  `volume_release_bulk(ticket: u32) -> u32`, in the shape of `bulk_ticket`
  and `release_bulk` (`session.rs:1685-1688`, `session.rs:1749-1756`,
  where a foreign ticket returns 0 and leaves the slot).
  `volume_stage(ticket: u32, len: u32, series: u32, instance: u32, kind:
  u32, boundary: &str) -> u32`, the bulk hand-off of HLD 17.2 committed by
  ticket in the shape of `configure_stack` and `writeStack`
  (`bulk.ts:150-173`), not by address, which a session adapter refuses
  (`bulk.ts:70-74`). `kind` is 0 for raw local file bytes and 1 for a
  multipart WADO-RS instance body, and `boundary` is the multipart
  boundary, in the shape of the existing ticketed `stage_body` taking
  `boundary` (`crates/ocelli-wasm/src/remote.rs:630-639`) and the decode
  stage's `boundary` field (`decode-worker.js:219`), parsed in Rust. No
  `study` parameter exists, because the staged set is keyed by the page's
  series key and no message carries a study.
  `volume_construct(series: u32, viewport: u32) -> u32`, which parses, decodes, converts,
  groups and constructs, adds the calling viewport's hold there, and returns
  the residency handle, a second construct from the same viewport not
  counting twice. `volume_window(handle: u32, viewport: u32, centre: f64,
  width: f64, invert: u32, function: u32) -> u32`, which on tiers A and B
  updates the window uniform through `set_voi` (`graph.rs:2734`) with the
  chain the function names and redraws on the next tick without a
  re-reslice, the call never changing the rescale pair, so it never marks
  the content stale (`graph.rs:2825-2834`), and on tier C rebuilds the slot's `Presentation` and re-runs
  `present_cpu_plane` (`ortho.rs:108-136`) over the slot's held plane and
  presence mask, also without a re-reslice. `volume_plane(
  handle: u32, viewport: u32, mode: u32, index: f64, horizontal: f64,
  vertical: f64) -> u32`, where `mode` is 0 acquired, 1 axial, 2 sagittal,
  3 coronal, 4 oblique and the two angles are the oblique degrees.
  `volume_probe(handle: u32, viewport: u32, column: u32, row: u32) ->
  Vec<u8>`, a small fixed record copied out, in the `copy_state` pattern
  (`session.rs:1758-1760`). `volume_release(series: u32, viewport: u32) ->
  u32`, a per-viewport release of that cell's hold on the series'
  reference-counted residency, and `volume_drain_events() -> Vec<u8>`, in
  the shape of `drain_events` (`session.rs:1886-1894`). The JS caller's
  argument shape for the bytes is one new `writeVolumeInstance(wasm, sink,
  bytes, identity, kind, boundary)` in `packages/core/src/bulk.ts`, in the
  shape of `writeStack` (`bulk.ts:150-173`), over a `SessionVolumeExports`
  interface in `SessionStackExports`'s shape (`bulk.ts:142-147`):
  `volume_alloc(bytes.byteLength)`,
  `volume_bulk_ticket()`, the view built after the allocation and used immediately
  (`bulk.ts:227`), the ticketed `volume_stage`, and `volume_release_bulk(ticket)` on
  error, with the response kind carried as the `DicomwebResponseKind`
  subset `bulk.ts` already defines (`bulk.ts:176-182`) and the multipart
  caller passing the boundary.
- Bytes in, never pixels out, in two phases. The page posts each instance's
  encoded bytes into the worker's linear memory through the bulk channel,
  in the one order section 17.2 states. Phase 1 is the local route: the
  page reads each file with `file.arrayBuffer()` (the pattern at
  `page.html:11249`, a read the page does not do today, so the route adds
  it, named) and hands the bytes to the worker as kind 0, while `/file`
  keeps receiving the `File` object itself for the stack route
  (`page.html:4680`). Phase 2 is the remote route: a series retrieval that
  fetches every instance of the series under one intent with bounded
  concurrency through the existing DICOMweb provider, because
  `fetchSelectedInstance` starts a new intent and `#beginIntent` aborts
  every live job and releases the staged instance
  (`dicomweb-viewer.ts:1030`, `dicomweb-viewer.ts:495-509`), so only the
  selected instance's body exists today and no other slice can be staged
  from it. Each fetched body is a `multipart/related` payload with a
  boundary (`#collectInstance` returns `{ raw, boundary }`,
  `dicomweb-viewer.ts:1068-1123`, `maxResponseBytes` 32 MiB at
  `dicomweb-viewer.ts:1090`), so the retrieval stages each body as kind 1
  with its boundary, the framing `volume_stage` carries. The selected
  instance is not fetched twice. The retrieval stops with the named
  `ResidencyExceeded` refusal when the series' header-computed size passes
  the budget. A view over wasm linear memory is built in exactly two files
  today, `bulk.ts` and `panic.ts`
  (`examples/folder-viewer/src/decode-worker.js:14-15`), and the volume
  route adds no third file.
- The worker parses, decodes and constructs the `Volume` with
  `ocelli-volume`, so slice spacing comes from projected IPPs and Pixel
  Spacing is applied as PS3.3 C.7.6.2.1.1 states, in Rust only. The
  conversion is a new `frame_plane` in a new
  `crates/ocelli-volume/src/frames.rs` declared by
  `crates/ocelli-volume/src/lib.rs`. `frame_plane` parses no DICOM: its
  signature takes the already-extracted values, the three Image Position
  (Patient) numbers, the six Image Orientation (Patient) numbers, the two
  PixelSpacing numbers, Rows, Columns, the Frame of Reference UID string and
  the `StoredPixelDescription`, and it returns
  `Result<ImagePlane, VolumeError>`, building `ImagePlane::new`
  through `PixelSpacing::new(row_mm, column_mm)`
  (`crates/ocelli-pixel/src/image_plane.rs:82-87`, whose parameter order is
  DICOM's row-then-column), in the style of
  `crates/ocelli-volume/tests/construct.rs:48-66`. No `DecodedFrame` is
  built on the worker path, because before grouping no slice has decoded and
  there are no samples, and `Volume::place` takes the decoded bytes
  (`lib.rs:638`). The attribute read from
  each accepted instance happens in `crates/ocelli-wasm/src/volume.rs`
  through ocelli-dicom, because ocelli-volume links no ocelli-dicom edge and
  the graph check refuses a render-graph module that links it
  (`scripts/decode_graph_check.py:422-423`). Its refusals are named:
  missing or non-finite IPP, IOP or PixelSpacing, a zero spacing on a
  non-singleton dimension, and a missing Frame of Reference UID. The
  conversion is the only place in F-203 where the two values of `0.8\1.6`
  can be swapped, and it is pinned by a test over real DICOM bytes in the
  worker's Rust path.
- Assembly and refusals in the worker: the worker extracts each accepted
  instance's `ImagePlane` and `StoredPixelDescription` from the parsed
  headers alone, so the geometry, the modality transform attributes and the
  duplicate-index check run on headers alone. Grouping and the size check
  run there too, through a new `group_planes` in
  `crates/ocelli-volume/src/lib.rs` beside `group_volumes`, with the stated
  signature `group_planes(inputs: Vec<PlaneRecord>, budget_bytes: u64) ->
  Result<PlaneCandidate, VolumeError>`, where `PlaneRecord` carries the
  `FrameOfReferenceUid`, the `ImagePlane`, the `StoredPixelDescription` and
  the instance's Rescale Slope, Rescale Intercept and modality LUT type, the
  attributes the modality-agreement check reads, because `group_volumes`
  itself takes `Vec<(FrameOfReferenceUid, DecodedFrame)>`
  (`lib.rs:148`) and `DecodedFrame::new` refuses any buffer that is not the
  description's exact byte length (`crates/ocelli-cache/src/image.rs:300-319`),
  so a header-only candidate cannot exist through the decoded path.
  `group_planes` checks the group's records agree on the modality transform,
  computes the assembled byte
  size `Rows * Columns * slice count * VoxelKind::bytes_per_voxel()`
  (`lib.rs:63`) from the plane-only records and refuses
  `VolumeError::ResidencyExceeded { bytes, budget }`, a new variant, there,
  before any decode runs. It returns a plane-only candidate that assembles
  through a new public `Volume::assemble_planes(candidate: PlaneCandidate) ->
  Result<Volume, VolumeError>` over a `prepare` (`lib.rs:896`) generalised to
  read the plane and the pixel description it reads today
  (`lib.rs:900-935`), so the named refusals `Volume::assemble`
  (`lib.rs:569`) runs run unchanged and `VolumeCandidate` and
  `Volume::assemble` stay unchanged, then slices decode one at a time and
  are placed through `Volume::place`
  (`lib.rs:638`) in the public `order` (`lib.rs:475`), the assemble-then-place
  shape `Volume::construct` uses over already-decoded frames
  (`lib.rs:605-612`), so the decoded series is never held whole
  and the resident volumes stay within `VOLUME_RESIDENCY_BYTES`, pinned by
  the budget test. The peak during one construct can reach about twice that
  budget, because eviction runs after the new volume decodes. `Volume::construct` over already-decoded frames stays the
  fixture tests' surface. A series
  whose slices disagree on Rescale Slope, Rescale Intercept or the modality
  LUT type refuses by name before construction, because `construct` applies
  no modality or VOI LUT (`docs/lld/volumes.md:99`) and interpolating stored
  units through one slice's slope would be a quietly wrong value. A series
  whose slices carry a Modality LUT Sequence refuses by name before
  construction too, because `ModalityTransform::apply` then reads the
  sequence's table (`crates/ocelli-pixel/src/lut.rs:251-254`) and
  `LutDescriptor::lookup`'s index is the last table input at or below the
  sample (`lut.rs:185-188`), which floors a fractional sample onto a table
  step, and interpolating stored values before a non-linear table is not
  the table of the interpolated anatomy. A multiframe source refuses by
  name. A later stage of an instance index already staged replaces that
  slot, the ownership row for staged instance bytes. Two staged instances of one file's bytes hold two
  slices at one position and `Volume::assemble` refuses `DuplicatePosition`
  (`lib.rs:951-952`). A sheared stack refuses `ShearedVolume`
  (`lib.rs:960-966`), a tilted stack is refused by name because
  `TiltedVolume` has no reslice, and a series with fewer than two slices
  refuses `TooFewSlices` (`lib.rs:897-899`).
- The residency budget. The worker's own budget replaces the native
  `VolumeCache` config budget: a named constant `VOLUME_RESIDENCY_BYTES` in
  `crates/ocelli-wasm/src/volume.rs`, its value chosen by the implementer
  from the largest corpus series it must hold and pinned by a test (the
  disposition ruling 4 gave the native budget, which stands). A volume that
  does not fit refuses `ResidencyExceeded` by name from the header-computed
  size before any decode and keeps the last drawn plane. A residency is
  reference-counted by the set of viewports holding it and drops only when
  the last holding viewport releases. Resident volumes evict
  least-recently-used, and eviction and release land on the ring. Three
  cells asking for one series key serialize in the
  single-threaded worker (decision D5, `docs/hld/11-decision-log.md:26`),
  so one construction runs and the later requests for a resident or
  in-flight key adopt its handle and add their viewports to the count, the
  hold added by `volume_construct(series, viewport)` and a second construct
  from the same viewport not counting twice.
- Named planes are patient-space planes, resolved in Rust by `named_plane`,
  a new function in `crates/ocelli-volume/src/ortho.rs` beside `reslice`,
  with the stated signature `named_plane(volume: &Volume, name: PlaneName,
  index) -> Result<NamedPlane, VolumeError>` (lead ruling on the still index), where `PlaneName` is `Acquired`,
  `Axial`, `Sagittal` or `Coronal`. The geometry is the earlier ruling's,
  which stands. "Acquired" is the volume's own slice index,
  served by `Volume::reslice` with `OrthoPlane::Axial` (`ortho.rs:43-46`),
  which is the acquired plane whatever the acquisition. Axial, sagittal and
  coronal name the patient axis: the still axis is the volume axis whose
  unit direction is nearest that patient axis, so on an obliquely acquired
  volume the named plane is the nearest volume plane, not the exact patient
  plane cornerstone draws, and the two display axes take
  their directions from cornerstone3D 5.8.2's `MPR_CAMERA_VALUES`
  (`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/constants/mprCameraValues.js:3-17`:
  axial `viewUp` `[0,-1,0]` and `viewRight` `[1,0,0]`, sagittal `viewUp`
  `[0,0,1]` and `viewRight` `[0,1,0]`, coronal `viewUp`
  `[0,0,1]` and `viewRight` `[1,0,0]`), so superior is at the top of a
  sagittal or coronal plane and a coronally acquired series shows its
  axial plane correctly under "axial". Each named plane is produced from
  `Volume::reslice` (`ortho.rs:120`) on the resolved still axis plus an
  exact integer index mapping, never through `reslice_oblique`
  (`ortho.rs:165`), which stays for the user oblique only: `fill_oblique`
  recomputes every index as `dot(direction, patient - origin) / spacing`
  (`ortho.rs:188-192`) and `sample_at` floors it and reads the `+1` corner
  whenever the fraction is not exactly zero, with `container_at` returning
  `None` past `dims` (`ortho.rs:236-284`, `ortho.rs:287-289`), so one
  multiply and divide in floating point can put a far edge past `dims` and
  every pixel beyond it comes back `Absent` (on the AC1 coronal plane,
  column 3 sits at `3 * 1.6` = `4.800000000000001` and the recomputed index
  is `3.0000000000000004`, so corner i = 4 leaves `dims[0]` = 4). The
  display row direction is `viewRight` and the display column direction is
  `-viewUp`: each display axis runs along the volume axis its direction is
  nearest, the output index for that display axis is the exact index along
  that volume axis, reversed where the volume axis opposes the display
  direction, and the extent and spacing along each display axis are the
  extent and spacing of the volume axis it runs along. No index is
  recomputed in floating point. `Volume::reslice` does not have this
  failure, because `voxel_of` (`ortho.rs:356-364`) passes integer indices
  straight to `sample_at`.
- A user oblique is built by `oblique_plane`, a new function beside
  `named_plane` in `crates/ocelli-volume/src/ortho.rs`, with the stated
  signature `oblique_plane(volume: &Volume, base: PlaneName,
  horizontal_degrees: f64, vertical_degrees: f64) -> Result<ObliquePlane,
  VolumeError>`, from two angles in degrees: a first
  rotation of the base plane's `viewUp` about the base plane's horizontal
  axis, then a second rotation of the display row direction about that
  rotated `viewUp`, both right-handed. The vertical axis is `viewUp`, screen
  up, so the display column direction is the negated rotated `viewUp`. The
  base plane is the cell's current named plane, axial by default, and the
  centre is the volume centre whatever the base plane, so the centre pixel
  is the volume centre. The output spacing is the smallest of the volume's
  three spacings and the extent is the projection of the volume's bounding
  box: the sample count along each display axis is that extent in
  millimetres divided by the output spacing, plus one, rounded up to an odd
  count. The grid keeps the projected bounding box, so samples outside the
  volume are `PlaneSample::Absent` (at zero degrees the z count is
  `20 / 0.8 + 1` = 26, rounded to 27, a half extent of 10.4 mm against a
  10 mm volume, and on the 30 and 30 fixture every grid corner is outside).
  An `Absent` sample draws as the named background, display byte 0, on
  every tier, and the mechanism is per tier. On tiers A and B the plane
  carries a per-texel presence mask beside its texture, applied by the plane
  shader after the LUT, so an absent sample draws display byte 0 under any
  window and under invert. The surface is named: `show_ortho`
  (`graph.rs:4140-4146`), which today takes no mask and no background mode,
  gains a `background: Background` parameter, `Background::Refuse` for
  named planes and `Background::Mask` for obliques, and `present_plane`
  (`ortho.rs:49-64`) in mask mode passes `width * height` samples with the
  placeholder value 0.0 written at each absent texel, stated so the exact
  length check `upload.accepts(samples)` runs (`graph.rs:3164`), plus the
  `&[u8]` presence mask, written to the new group 1 binding beside the
  stored texture and colour LUT (`graph.rs:700-701`) in the same upload.
  Substituting a stored value for an `Absent`
  sample would not give display byte 0: `present_plane` hands stored `f32`
  samples to the upload closure (`crates/ocelli-render/src/ortho.rs:49-64`),
  the texture holds stored values and the shader windows them afterwards, so
  a substituted value's display byte would change on every window step, and
  an inverted window maps a low value to 255. This is a change to
  `crates/ocelli-render/src/ortho.rs` and to `GRAPH_WGSL`'s `fs_main` and
  its group 1 layout in `crates/ocelli-render/src/graph.rs` (`fs_main` at
  `graph.rs:788`, the one stack fragment `tier_b_fragment_module` composes
  for both tiers at `graph.rs:895-896` and every stack viewport draws), both
  in the write set, the shader change checked against the pinned wgpu
  version's documentation, a non-orthographic stack upload binding an
  all-present mask, and the existing `gate gpu` suites the regression for
  it. On tier C
  the background is applied after `raster_into`, from the raster's own
  source-to-device mapping (`ortho.rs:108-136`), not by substituting a
  sample at copy time. A named plane passes `Background::Refuse` and still
  refuses `OrthoError::PlaneIncomplete` on an absent sample (`ortho.rs:61`),
  which is
  the named-plane guard, because `named_plane` never produces one.
- Upload and draw. On tiers A and B the GPU never holds the volume. The
  worker reslices in Rust on the host and the plane is drawn with
  `RenderGraph::show_ortho` (`crates/ocelli-render/src/graph.rs:4140-4158`),
  which refuses a linear interpolant as `OrthoError::SecondInterpolant`
  before the image is read (`graph.rs:4147-4149`) and uploads the one
  host-resliced 2D plane through `upload_stored`, recording the texture as
  an orthographic plane (`graph.rs:4130-4131`). `show_ortho`'s own doc
  states the shape: "`image` is the host reslice. This method does not
  sample the volume" (`graph.rs:4124-4125`). The upload's only extent limit
  is the adapter's `max_texture_dimension_2d` through `Upload::from_extent`
  (`graph.rs:3159-3163`), an oversize plane refuses `OrthoError::Upload` by
  name (`UploadError::ExtentUnavailable` at `graph.rs:511-512`, documented at `:457-458`, wrapped as
  `OrthoError::Upload` at `ortho.rs:64`) and the last plane stays. Decision
  D11's residency on this path is host-side under `VOLUME_RESIDENCY_BYTES`,
  so D11's bounded-GPU-memory claim is met by the one-plane texture. The
  call order on tiers A and B is fixed: the worker calls `set_voi`
  (`graph.rs:2734`) with the series' `LutChain` before the first
  `show_ortho` of a viewport and again before the first `show_ortho` after
  a series replace, so `pre_apply` reads the series' slope and intercept
  (`graph.rs:3265-3268`) and not the identity pair `stack_pass()` records
  (slope 1.0 and intercept 0.0, `canvas.rs:346-347`), which the canvas
  table registers with every viewport on `StoredRoute::PreApplied`
  (`canvas.rs:277-283`). A later `set_voi` changes only the window and
  function, never the pair, so it never marks the content stale
  (`graph.rs:2825-2834`). Then the per-frame draw sequence is:
  `show_ortho` when a new plane is uploaded, `set_voi` on a window change,
  which updates the uniform without a re-reslice, then one
  `RenderGraph::tick` (`graph.rs:4663`) per animation frame, with the
  presented event pushed after a successful tick. The graph, context and adapter live in
  `canvas.rs`'s private table (`canvas.rs:32-42`) with no crate-visible
  accessor today, so the write set adds a named `pub(crate)` accessor on
  `crates/ocelli-wasm/src/canvas.rs` through which volume.rs reaches them.
  Nothing in `ocelli-wasm` calls `show_ortho`, `set_voi` or `tick` today.
  Each call is checked against the pinned wgpu version's documentation, not
  from memory. On
  tier C the plane is drawn with F-X004's `present_cpu_plane(raster, view,
  presentation, image, quality, out)`
  (`crates/ocelli-render/src/ortho.rs:108-136`) into the per-viewport CPU
  canvas table's slot for that cell,
  whose linear-raster refusal `OrthoError::SecondInterpolant` fires before
  the image is read (`ortho.rs:116-118`).
- The tier B draw. The tier resolves once at startup
  (`docs/hld/05-rendering.md:20`). Tier B draws the same host-resliced
  plane through `show_ortho` on the downlevel adapter, with the same
  `max_texture_dimension_2d` extent limit through `Upload::from_extent`
  (`graph.rs:3159-3163`) and the same named oversize refusal that keeps the
  last plane. A plane that cannot fit one texture extent is refused by
  name, never quietly downsampled. There is no bricking and no volume
  residency on the GPU on this path, so no `upload_brick` brick upload and
  no `sampled_texture_limit` binding count applies.
- Windowing and modality: the window selection and invert flag ride the
  `window` message, not the plane request. The message carries a numeric
  centre, a width, the invert flag and the VOI LUT Function, one of LINEAR,
  LINEAR_EXACT or SIGMOID, the values `function_label` spells
  (`preview.rs:2576-2580`), the page resolving a named preset to its centre,
  width and function before it sends, the three functions the page already
  offers (`page.html:3500`). A `window` message that names a file
  window index instead is refused by name, because the file's window
  pairs are per frame (`preview.rs:178-184`) and a plane is not one frame.
  The plane's initial window is the series' sorted slice 0's file window
  (the volume origin slice, `lib.rs:1039-1042`) when present, carrying that
  file's VOI LUT Function (0028,1056) exactly as the stack route keeps it
  (`preview.rs:1687-1690`), LINEAR when that element is absent
  (`crates/ocelli-dicom/src/frame_presentation.rs:305-316`, PS3.3
  C.11.2.1.3), otherwise the automatic window the
  stack route already uses, which is checked under LINEAR_EXACT
  (`preview.rs:2110-2112`, `page.html:13599-13601`), and a numeric window the
  page names with no function defaults to LINEAR (`preview.rs:2088`).
  The volume holds stored values, because `construct` applies no modality LUT
  (`docs/lld/volumes.md:99`). The `LutChain` the worker builds owns the
  series' agreed `ModalityTransform` on every tier, and the host never
  applies the transform itself: on tiers A and B the chain reaches the graph
  through `set_voi` (`graph.rs:2734`), and the `StoredRoute::PreApplied`
  upload applies the chain's slope and intercept to the stored samples once,
  through `route_upload_decision` returning `UploadContent::PreApplied` and
  `pre_apply` running `ocelli_pixel::modality` per sample
  (`graph.rs:3263-3268`, `graph.rs:588-593`), so a second application in the
  worker would draw byte 0 where byte 170 is required and is refused. On
  tier C the same chain rides the slot's `Presentation`
  (`presentation.rs:46-51`, whose `chain` field is a `LutChain`). The probe
  applies the series' `ModalityTransform` once in the worker's Rust to the
  sample it reads. Plane samples stay `f32`
  through the render path. No sample is rounded to a stored integer to choose a
  table entry, so the flooring defect of `LutDescriptor::lookup`
  (`lut.rs:185-188`) cannot enter, and the integer table
  `stored_sample_table` (`lut.rs:662-679`) is not used on a plane. Where a
  byte is produced in Rust, the tier C raster's output, the byte rule is
  `display_index` (`crates/ocelli-render/src/colour.rs:554`), the nearest
  byte with an exact tie sent up. The same PS3.3 C.11 rules as the stack
  route.
- The plane's facts reply gets its own Rust post-pass in the worker, not
  the acquired frame's facts. The post-pass supplies width and height and
  the spacing facts from the `OrthoImage` itself (`ortho.rs:70-80`), so a
  sagittal plane of the AC1 fixture reports `column_mm` 0.8 and `row_mm`
  10.0 and not the acquired slice's 0.8 and 1.6, and the page's existing
  aspect path (`page.html:5521-5525`, applied at `page.html:6463-6466`)
  sizes the plane at its own aspect from those facts. Edge letters come
  from the plane's own display row and column cosines, re-derived in the
  worker's Rust with the same direction-to-letter rule and left, right,
  top, bottom order the native preview implements (`orientation_letters`,
  `preview.rs:3187-3210`, `direction_letter`, `preview.rs:3218-3232`),
  which is native-only and therefore not reused across the boundary. On the
  AC1 fixture the sagittal facts read left A, right P, top H, bottom F and
  the coronal facts read left R, right L, top H, bottom F, and the
  sagittal reply's aspect through `greyAspect` (`page.html:5521-5525`) is
  `aspectX` 1 and `aspectY` 12.5. Overlays and
  display shutters are named not applied on a resliced plane: PS3.3 C.9.2
  and C.7.6.11 describe the acquired image. Pixel arithmetic exists once,
  in Rust. No formula is re-created in JavaScript and no pixel crosses a
  boundary.
- Readout. In an MPR cell the value and the patient position under the
  pointer come from `volume_probe`, computed in Rust from the plane
  geometry: the patient point of plane pixel `(c, r)` from the
  `ObliquePlane` equation (`ortho.rs:15-20`), one request per batched move
  like the drag probe (`page.html:1246`), with the pointer fixture row in
  Tests as its hand-computed values. The reply is a copied fixed record,
  never a JS object graph, per section 17.4's rule
  (`docs/hld/14-the-boundary-in-code.md:83-99`).
- Refusals keep the last plane. Every refusal above is answered by name in
  a status reply and lands on the ring as a refused event, and the cell
  keeps its last drawn plane, matching the sprint rule that a refusal keeps
  the last good frame (`docs/sprints/CURRENT_SPRINT.md:61`).
- Per-frame tools refuse by name in an MPR cell: measure, region,
  histogram, marks, display shutters, overlays and F-209 links, each
  keeping the cell's plane, with a test each. F-209's link refuses when
  either cell is in MPR mode and is not extended
  (`docs/sprints/BACKLOG.md:358`, `crates/ocelli-viewport/src/link.rs:51,113`),
  because its reference lines read per-frame plane tokens and an MPR cell
  shows no acquired frame. The synced window is reused unchanged.
- Page controls per cell: the orientation mode (stack, acquired, axial,
  sagittal, coronal or oblique), the still index or angles,
  and the MPR preset that sets the 3 by 1 layout (`data-columns` 3,
  `data-rows` 1) with the three orthogonal
  planes of the outlined cell's series, three cells sharing one volume
  resident in the worker. Stack returns the cell to the acquired-frame
  stack view, where the per-frame tools work again, the cell's dedicated
  MPR canvas element is kept hidden, and a pending plane
  reply at the moment of the switch is discarded by generation. Plane
  requests ride the same one batched request per animation
  frame discipline the preview uses (`page.html:1133-1136`), and
  the worker draws into the cell's dedicated canvas while the page learns
  of the draw
  through the facts reply and the ring's presented event, never through a
  pixel readback.
- Series identity in the worker. `series` in the message contract is the
  page's own key for one staged set, an arbitrary correlation in the way
  decode's `id` is (`decode-worker.js:32-35`), not a DICOM UID and not a
  native `SeriesId`, whose doc assigns ownership to a study owner
  (`crates/ocelli-cache/src/image.rs:49-55`). The construct request
  operates on the staged set of that key. A later stage of an index
  replaces its slot, so the set holds one instance per index.
  A series replace on a cell stages the new set, constructs and releases
  that cell's hold on the old residency, and the cell's generation bumps,
  so no stale reply can paint over the new source. The old residency is
  reference-counted by the viewports holding it and drops only when the
  last holding viewport releases, so replacing the series in one preset
  cell never pulls the volume out from under the other two.

The worker's message contract, page to worker on the Worker postMessage
channel. Every message is an options object whose own keys must be exactly
the kind's list, refused the F-230 way otherwise, the allowlist pattern of
`decode-worker.js:217-226` and `render-worker.js:366-375`:

- page -> worker: `stage` { kind, id, canvas, viewport, width, height, dpr,
  generation }, the one canvas bind per cell. `bytes` { kind, id,
  generation, series, viewport, index, responseKind, boundary?, buffer }
  [transfer], one per instance, the buffer transferred, `responseKind` 0
  raw file bytes and 1 multipart WADO-RS with the body's `boundary`.
  `construct` { kind, id, generation, series, viewport }. `plane` { kind,
  id, generation, series, viewport, mode, index?, horizontal?, vertical? }.
  `window` { kind, id, generation, series, viewport, centre, width, invert,
  function }, the numeric window, the invert flag and the VOI LUT Function
  (LINEAR, LINEAR_EXACT or SIGMOID), updating the uniform through `set_voi`
  and redrawing on the next tick on tiers A and B, the call never changing
  the rescale pair (`graph.rs:2825-2834`), and rebuilding the tier C
  slot's `Presentation` and re-presenting its held plane, both without a
  re-reslice, with an optional `fileWindowIndex` key
  that is refused by name whenever it is present. `resize` { kind, id,
  generation, viewport, width, height, dpr }, routed to
  `resizeOffscreenCanvas` (`canvas.rs:98-114`) on tiers A and B and to the
  CPU canvas table's resize for that cell on tier C.
  `probe` { kind, id, generation, series, viewport, column, row }.
  `release` { kind, id, generation, series, viewport }, that cell's release
  of its hold on the series' residency. `status` { kind, id }.
- worker -> page: `status` { kind, id, ok, code?, generation, residencyId? },
  the refusal and lifecycle reply. `facts` { kind, id, viewport, generation,
  residencyId, width, height, columnMm, rowMm, absent, letters }, the plane
  post-pass facts the page's aspect path consumes. `probe` { kind, id,
  generation, residencyId, value, patientX, patientY, patientZ }. `trap` {
  kind, code }, the trap reply both existing workers send
  (`decode-worker.js:77`, `render-worker.js:221`). Ring events ride the
  drained ring copy, forwarded as the contract's `events` { kind, events }
  reply, not a postMessage per event, the lead ruling after slice D review
  pass 3 S2.
- Every `status`, `facts` and `probe` reply and every ring event carries
  the residency id of the volume it describes (rewrite ruling 5). The ring
  payload is the volume worker's own 32-byte layout, defined per kind and
  not the cache key layout (`crates/ocelli-cache/src/image.rs:576-581`):
  the residency id is a `u64` at bytes 0..8 on every kind, and the refused
  kind 3 adds the refusal code as a `u32` at bytes 8..12, with the refusal
  name carried in the `status` reply.

`id` is the page's correlation id, echoed on every correlatable reply, and
`generation` is the page's captured cell generation, validated before any
native call, the ownership rule both existing workers state
(`decode-worker.js:35-39`, `render-worker.js:34-41`). Every per-series
message (`bytes`, `construct`, `release`) also carries the sending cell's
`viewport`, and its `generation` is that sending cell's generation,
validated for that cell before the call and never for the series' other
cells. A stale generation is
refused and the newer source keeps its state, so a cell switch or a series
replace discards stale replies, and a reply whose residency id no longer
matches the cell's resident volume is discarded the same way.

The event codes on the ring are the existing seven, and the volume worker
adds no new kind. The kinds are evicted 1, displaced 2, refused 3, pressure
4 and budget_changed 5 (`crates/ocelli-cache/src/image.rs:506-517`),
presented 6 (`crates/ocelli-viewport/src/boundary.rs:216`) and released 7
(`crates/ocelli-cache/src/image.rs:520`), catalogued as
`RING_EVENT_KINDS` (`crates/ocelli-viewport/src/boundary.rs:219-227`). The
worker pushes presented with the residency id in the payload on a drawn
plane, refused with the residency id at 0..8 and the refusal code at
8..12 in the 32-byte payload, the name in the `status` reply, released on
a residency release and evicted on a
residency eviction. The ring's shape is section 17.3's: capacity 256
(`crates/ocelli-viewport/src/ring.rs:12`), the four-field header
(`boundary.rs:205-213`) and the 48-byte stride (`boundary.rs:240-241`),
drained once per animation frame and read with `readEvent` and `drainRing`
(`packages/core/src/ring.ts:56-78`).

Explicit non-goals:

- Linked cursor, slab modes, volume rendering and fusion slices. They move
  to F-252 cursor, F-253 slabs, F-254 fusion, F-255 and F-256 volume
  rendering, and F-257 prior-study reading, per the allocation note
  (`docs/sprints/allocation.json:2693`) and the backlog rows
  (`docs/sprints/BACKLOG.md:440-445`). The slab, fusion and segmentation
  passes are their own stories' exports on the same module (the lead
  architecture's item 7).
- Tilted stacks as MPR sources. `TiltedVolume` has no reslice. Grep shows
  `reslice`, `reslice_oblique` and `reslice_nearest` exist only on `Volume`
  (`ortho.rs:83 impl Volume`). A sheared stack is refused by name. Drawing
  its samples straightened would be the defect this sprint exists to catch.
- A page-side plane computation. No plane arithmetic, no windowing and no
  pixel formula moves into JavaScript. The page receives facts and paints
  what the worker drew.
- A volume surface inside the shipping render module. The render module's
  dependency set and budget stay what F-110 and F-241 recorded
  (`Cargo.toml:89-100`), so the volume passes live in their own lazy
  module, the video-worker precedent.

Compatibility: existing S46 to S48 viewer workflows remain reachable and
unchanged. The stack route, window presets, links, marks and conformance
controls are not modified. A series that refuses MPR keeps its stack view.
The per-frame tools keep their stack behaviour everywhere. In an MPR cell
they refuse by name and the cell keeps its plane. The render module's
artefact, its dependency set and its size record are unchanged: the volume
module is a separate build and a separate load.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Page orientation controls per cell, `page.html` | `volume-worker.js` messages `stage`, `bytes`, `construct`, `plane`, `window`, `resize`, `probe`, `release` | One batched request per animation frame, generation checked on reply, mode chosen per cell | The worker draws into the cell's dedicated OffscreenCanvas, the `facts` reply names spacing and refusals, every reply and ring event carries the residency id |
| Instance bytes, local route | `file.arrayBuffer()` in the page (the pattern at `page.html:11249`) through `writeVolumeInstance` in `packages/core/src/bulk.ts` (`bulk.ts:150-173` shape) into `volume_alloc`, `volume_bulk_ticket` and the ticketed `volume_stage` | The bulk channel order of HLD 17.2, the view built after the allocation and never cached, the commit by ticket | Bytes in the worker's linear memory, one staged instance per index |
| Instance bytes, remote route | The phase 2 series retrieval through the existing DICOMweb provider, one intent per series, each `multipart/related` body (`dicomweb-viewer.ts:1068-1123`) through the same ticketed `writeVolumeInstance` with kind 1 and its boundary | The selected instance is not fetched twice, the fetch count is the instance count (AC15), the retrieval stops at the named `ResidencyExceeded` | The same staged instance surface as the local route |
| DICOM-to-frame conversion | `frame_plane` in `crates/ocelli-volume/src/frames.rs`, returning `Result<ImagePlane, VolumeError>` through `PixelSpacing::new(row_mm, column_mm)` (`image_plane.rs:82-87`) | Runs per accepted instance on the parsed headers alone, before grouping. Refusals named in Scope | `ImagePlane` per instance, or a named refusal |
| Assembly in the worker | The modality agreement check, the Modality LUT Sequence refusal, the header-computed residency budget check and the grouping in the new plane-only `group_planes` beside `group_volumes` (`lib.rs:148`), then `Volume::assemble_planes` with one `Volume::place` per decoded slice (`lib.rs:569`'s refusals unchanged, `:638`) in the public `order` (`lib.rs:475`) | Refuses a folder that is not one volume, a modality disagreement, a Modality LUT Sequence, an over-residency volume refused as `VolumeError::ResidencyExceeded` from the plane-only records before any decode, a multiframe source, a sheared stack and a tilted stack, by name, before reslicing | Grey plane drawn or a named refusal, last usable plane kept |
| Named-plane resolution | `named_plane` in `crates/ocelli-volume/src/ortho.rs`, Rust resolution against the volume's direction cosines and `MPR_CAMERA_VALUES` (`mprCameraValues.js:3-17`) | "Acquired" is `Volume::reslice` with `OrthoPlane::Axial` (`ortho.rs:43-46`, `ortho.rs:120`). Named planes are `Volume::reslice` on the nearest still axis plus an exact integer index mapping against `viewRight` and `-viewUp`, superior at the top, never `reslice_oblique` | `OrthoImage` with the plane's own `column_mm` and `row_mm` (`ortho.rs:70-80`) and zero `Absent` samples (AC6) |
| Oblique plane | `oblique_plane` beside `named_plane`, drawn through `reslice_oblique` (`ortho.rs:165`) | Two angles in degrees, base plane the cell's current named plane, centre the volume centre, output spacing the smallest of the three, the background rule on: `Background::Mask` on `show_ortho` (`graph.rs:4140-4146`) and the tiers A and B presence mask beside the plane texture, applied after the LUT in `GRAPH_WGSL`'s
`fs_main`, and the tier C background applied after `raster_into` from the raster's own mapping | `ObliquePlane` drawn with out-of-volume samples at the named background byte 0 on every tier, or the named `ObliquePlane` refusal (`ortho.rs:180`) |
| Upload and draw, tiers A and B | `RenderGraph::show_ortho` (`graph.rs:4140-4158`) of one host-resliced plane, the extent limit `max_texture_dimension_2d` through `Upload::from_extent` (`graph.rs:3159-3163`), reached through the new `pub(crate)` canvas-table accessor on `canvas.rs` | The call order: `set_voi` (`graph.rs:2734`) with the series' `LutChain` before the first `show_ortho` of a viewport and again before the first after a series replace, so `pre_apply` reads the series pair (`graph.rs:3265-3268`) and not the identity pair `stack_pass()` records (`canvas.rs:346-347`), then `show_ortho` on a new plane, `set_voi` on a window change without a re-reslice and without a pair change, one `RenderGraph::tick` (`graph.rs:4663`) per animation frame, the presented event pushed after a successful tick. The chain `set_voi` carries applies the series' `ModalityTransform` once in the `StoredRoute::PreApplied` upload (`graph.rs:3263-3268`), the host applying it never. The GPU holds only the plane texture with its presence mask, residency is host-side under `VOLUME_RESIDENCY_BYTES`, an oversize plane refuses `OrthoError::Upload` by name and keeps the last plane, never quietly downsampled | A presented event on the ring and a `facts` reply |
| Draw, tier C | `present_cpu_plane` (`ortho.rs:108-136`) into the per-viewport CPU canvas table's slot for that cell in `crates/ocelli-wasm/src/volume.rs`, each slot holding its last plane and presence mask, a `window` message rebuilding the slot's `Presentation` and re-running `present_cpu_plane` over the held plane, the background applied after `raster_into` from the raster's own source-to-device mapping, published as presented kind 6 (`boundary.rs:216`), `bindCpuCanvas` and `publishCpuCanvas` unused | Linear raster refused as `SecondInterpolant` before the image is read (`ortho.rs:116-118`) | The cell's own CPU canvas shows the plane |
| Plane facts | The worker's own post-pass, never the acquired frame's facts | Width, height and spacing facts from the `OrthoImage` (`ortho.rs:70-80`), edge letters from the plane's cosines | `facts` reply the page's aspect path consumes (`page.html:5521-5525`, `page.html:6463-6466`) |
| Pointer value and patient position in an MPR cell | `volume_probe`, the Rust plane provider in the worker, from the `ObliquePlane` equation (`ortho.rs:15-20`) | Served for the plane's cell, one request per batched move like the drag probe (`page.html:1246`) | Modality value and patient point of plane pixel `(c, r)`, copied as a fixed record |
| Measure, region, histogram, marks, shutters, overlays, F-209 link in an MPR cell | Refused by name in the page and named in the worker's status reply | Stack cells unaffected, the MPR cell keeps its plane | Named refusal per tool, each with a test |
| More matrix and user docs | `more.html:166,232,354-356`, `use.html:957` | Status moves from not-yet to the actual reachable workflow | Single-viewer inventory names local-route availability in phase 1 with the remote route named as phase 2, tilted stacks refused, and names each per-frame tool as not yet available on MPR planes |

The owner of units is the provider. Millimetres are f64 end to end in
`ocelli-volume` and `ocelli-pixel`. The page receives facts and a drawn
canvas, and never rescales a spacing, reprojects a point or reads a pixel
back.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Stack view of a series in one cell | User selects an orientation mode in that cell | The volume module loads lazily on the page's first MPR mode, the cell's dedicated canvas element is created and transferred to the worker, the series' bytes are staged, one plane drawn, plane facts shown. Other cells unchanged | Series with fewer than two slices refuses `TooFewSlices` (`lib.rs:897-899`), stack view stays |
| MPR cell, plane requested | Mode or still-index change | Next plane drawn from the resident volume, one request per frame batch | Out-of-range index refuses `PlaneOutOfRange` (`crates/ocelli-volume/src/ortho.rs:225-231`), current plane stays |
| MPR cell, oblique requested | Two angles in degrees | Plane built by `oblique_plane`, base plane the cell's current named plane, axial by default, centred at the volume centre, drawn through `reslice_oblique` with the background rule on, out-of-volume samples at the named background byte 0 on every tier (the tiers A and B presence mask, the tier C post-`raster_into` background) | Non-finite or unsampleable plane refuses `ObliquePlane` (`ortho.rs:180`), last plane stays |
| MPR cell, per-frame tool used (measure, region, histogram, marks, link, shutter or overlay toggle) | Tool activation in the MPR cell | Named refusal, the cell's plane and the stack cells stay as they were | No tool reads the acquired slice at the plane's pixel position |
| MPR preset chosen | Preset activation | The 3 by 1 layout (`data-columns` 3, `data-rows` 1), three cells show the patient axial, sagittal and coronal planes of the outlined cell's series from one resident volume | Any cell's refusal keeps that cell's last view |
| Layout or window resize changes an MPR cell's box | A layout picker change or a window resize while the cell is in MPR | The page sends `resize` { kind, id, generation, viewport, width, height, dpr }, the worker calls `resizeOffscreenCanvas` (`canvas.rs:98-114`) on tiers A and B and the CPU canvas table's resize on tier C, and the plane redraws at the new device extent | No resize leaves the bitmap at its first extent, which CSS would stretch to the wrong plane aspect after the `facts` reply gave the right `aspectX` and `aspectY` |
| Folder is not one volume | MPR requested | Refusal names the reason (frame of reference or orientation split, shear) | Stack view stays, no partial volume is drawn |
| Candidate slices disagree on rescale slope, intercept or type, or carry a Modality LUT Sequence | MPR requested | Refused by name before construction | Stack view stays, no volume assembled |
| Assembled byte size over `VOLUME_RESIDENCY_BYTES` | MPR requested | Refuses `ResidencyExceeded` by name from the size computed on the parsed headers, before any decode runs | Last drawn plane stays |
| Source is a multiframe object | MPR requested | Refused by name | Stack view stays |
| A later stage names an instance index already staged | Stage | The new bytes replace that slot, so the staged set holds one instance per index | No refusal, the construct reads the replacement |
| Two staged instances of one file's bytes | MPR requested | The staged set holds two slices at one position, `Volume::assemble` refuses `DuplicatePosition` (`lib.rs:951-952`) | Stack view stays. The page stages each instance once |
| Sheared or tilted stack | MPR requested | `Volume::assemble` refuses `ShearedVolume` (`lib.rs:960-966`), a tilted stack refuses by name because `TiltedVolume` has no reslice | Stack view stays, no straightened drawing |
| Series replace on an MPR cell | A new series chosen in the cell | The new set is staged, the new volume constructed, the cell's hold on the old residency released, the cell's generation bumps. The old residency drops only when the last holding viewport releases, so preset cells 2 and 3 keep stepping on it | No stale plane paints over the new source, no release pulls the volume from the other cells |
| Cell switched back to stack mode | Stack mode chosen in that cell while its plane request is pending | The cell returns to the acquired-frame stack view, where the per-frame tools work again, the late reply is discarded by generation, and the cell's dedicated MPR canvas element is kept hidden | No stale plane paints after the switch |
| MPR cell leaves and re-enters MPR mode | Stack chosen, then an MPR mode chosen again in the same cell | The cell reuses its dedicated canvas element, kept hidden in stack mode, because a transferred element cannot take a 2D context again (`offscreen-canvas.mjs:147`) and the stack view paints the cell's stack canvas (`page.html:7302-7330`) | Not a second `transferControlToOffscreen` on the same element |
| A layout change destroys a cell's dedicated canvas element | Layout picker change while the cell is in MPR | The element is gone with the cell, the page releases the cell's hold on the residency through `release`, and the next MPR entry in a cell of the new layout creates and transfers a fresh element | A stale canvas bind refuses and the worker keeps the old viewport rows untouched |
| MPR preset chosen, then cell 1's series replaced | Series replace in cell 1 while cells 2 and 3 hold the same residency | Cell 1 stages, constructs and switches to the new volume, cells 2 and 3 keep stepping on the old residency, whose reference count drops from three to two | Not a release that evicts the volume cells 2 and 3 are drawing |
| GPU device lost while a cell is in MPR | Device loss event in the volume worker | The worker refuses plane draws by name and keeps each cell's last plane. The recovery decision is a pure `recovery_action(state: &DeviceState) -> RecoveryAction` in `crates/ocelli-wasm/src/volume.rs`, returning `Live`, `Rebuild` or `Unavailable` through `caps::recovers_from` (`caps.rs:152-157`, `Unknown` recovers and `Destroyed` does not), beside a host-testable re-show list of the cells and their held planes, each with a bumped generation, computed from the residency table alone. A wasm32-only driver then calls `GpuContext::recover` (`gpu.rs:437`), re-attaches the cell surfaces through the canvas-table accessor and re-shows the list's planes from the still-resident host volume | A deliberate destroy falls to `RecoveryAction::Unavailable`. The decision and the re-show list are host-tested with a fabricated `DeviceLoss` (`gpu.rs:124-129`, public fields), one fabricated `Unknown` loss expecting `Rebuild` and one fabricated `Destroyed` loss expecting `Unavailable`, because `inject_loss` is `#[cfg(test)] pub(crate)` in ocelli-render (`gpu.rs:567-570`) and unreachable from ocelli-wasm's tests, and the canvas module holding the real graph compiles only on wasm32 (`lib.rs:42-43`), so no host test reaches the table or the adapter-bound `recover`. The wasm32 driver's path is open evidence on a real device |
| A ninth MPR cell | MPR mode chosen in the ninth cell of a 3 by 3 layout (`page.html:898-908`) | The ninth cell refuses by name before any bind, on every tier: the worker's own per-cell table in the host-compiled part of `crates/ocelli-wasm/src/volume.rs` holds `CAPACITY` 8 and refuses the ninth, and on tiers A and B the canvas table's refusal (`canvas.rs:25-42`, `row_index` refuses 8 and above at `canvas.rs:152-156`, wasm32-only per `lib.rs:42-43`) is the second line of defence | The ninth cell keeps its stack view, no canvas transferred |
| Three cells' first construct requests race on one series key | Preset activation on a cold worker | One construction, the other two serialize behind it in the single-threaded worker and adopt the resident handle (decision D5, `docs/hld/11-decision-log.md:26`) | Not three constructions with two displaced at insert |
| Remote source cell enters MPR mode in phase 1 | Mode selection on a DICOMweb cell while phase 2 is open | The page refuses MPR by name before the volume module loads, the cell keeps its stack view, and no `bytes` message is sent (AC25) | No remote cell stages nothing and hangs, and none posts the one selected instance and refuses `TooFewSlices` |
| Remote source cell enters MPR mode | Mode selection on a DICOMweb cell | Phase 2, the same worker and messages, the series retrieval fetches every instance under one intent and stages each multipart body as kind 1 with its boundary through the same bulk channel | The route difference is invisible to the worker's Rust path, the fetch count is the instance count |
| Residency evicted under pressure | A later series constructs over the budget | Least-recently-used volume evicted, an evicted event on the ring, the evicted cell's next plane request re-stages and re-constructs. On the remote route the re-stage refetches the series under a new intent, which is what eviction costs on that route | The evicted cell keeps its last drawn plane until then |
| Worker trap | A native panic in the volume module, permanent in both existing workers (`decode-worker.js:77`, `render-worker.js:221`) | The `trap` reply reaches the page, then the page terminates and respawns the volume worker, replaces every MPR cell's dedicated canvas element, re-stages the bytes and re-constructs, and bumps every MPR cell's generation | The page names the failure. Retry re-requests on the new worker, because a transferred canvas cannot be transferred again (`offscreen-canvas.mjs:147`) |

Invariants spanning consumers: a plane's samples are patient-space samples of
the one resident volume, and a named plane's display axes follow
`MPR_CAMERA_VALUES` (`mprCameraValues.js:3-17`), so superior is at the top of
sagittal and coronal. In an MPR cell the only position and value consumer is
the worker's probe. F-209's reference lines refuse in an MPR
cell rather than reading the acquired frame's geometry, and F-252's later
cursor is to read positions from the worker's volume geometry, never from a
page-side copy. Pixels never leave the worker: bytes go in through the bulk
channel, planes go out onto canvases, and no export returns pixels.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Staged instance bytes | The page through `volume_alloc`, `volume_bulk_ticket` and the ticketed `volume_stage`, the bulk channel order of HLD 17.2, the caller `writeVolumeInstance` in `bulk.ts` (`bulk.ts:150-173`) | The staged instance slot keyed by the page's series key and index | The ticketed `volume_stage` returned nonzero, the bytes owned by the worker | A stale or foreign ticket returns 0 and leaves the slot (`session.rs:1749-1756`'s rule). A later stage of the same index replaces the slot, the legitimate-replacement rule of decode's stage (`decode-worker.js:56-60`). Nothing de-duplicates by content, so two instances of one file's bytes are two slices and `Volume::assemble` refuses `DuplicatePosition` (`lib.rs:951-952`). The staged slots drop after a successful construct of their series |
| Residency of a constructed volume | `volume_construct` under `VOLUME_RESIDENCY_BYTES`, the named constant in `crates/ocelli-wasm/src/volume.rs` pinned by a test | The residency handle keyed by the page's series key, reference-counted by the viewports holding it | The header-computed residency budget check passed before any decode, then the last slice placed through `Volume::place` (`lib.rs:638`) | Over budget refuses `ResidencyExceeded` from the parsed headers before any decode. A per-viewport `release` drops one hold, the residency drops when the last hold releases. Eviction is least-recently-used and lands an evicted event on the ring, the evicted cell re-stages and re-constructs on its next plane request. Wrong-length placement refuses `SliceSizeMismatch` (`lib.rs:638-653`) |
| One cell's dedicated canvas element | Created on the cell's first MPR entry and transferred once (`offscreen-canvas.mjs:147`), bound by `attachOffscreenCanvas` (`canvas.rs:75-92`) on tiers A and B or held in the per-viewport CPU canvas table on tier C | The element per cell, replaced wholesale by the trap respawn and recreated on the next MPR entry after a layout change destroys it | The bind returned, the first successful plane draw shows in the cell | A transferred element is never transferred again, and a stack-mode cell paints its stack canvas, not this element (`page.html:7302-7330`). A ninth cell refuses the bind by name before it happens (AC23). A resize arrives as the `resize` message and goes through `resizeOffscreenCanvas` (`canvas.rs:98-114`) on tiers A and B, and through the CPU canvas table's resize on tier C |
| One plane reply | The worker's facts post-pass, staged facts plus the ring's presented event | Request generation held by the page, the residency id echoed on every reply and event | The page consumes the `facts` reply and the presented event arrives | Stale generation or a residency id that no longer matches the cell's resident volume discards before use, retry re-requests |
| Viewport cell mode | Page state, per cell of the layout picker (`page.html:898-908`) | Cell, series key and mode pair | First successful plane draw in that cell | Refusal preserves that cell's stack mode and its last frame |

Inputs that determine a resident volume's validity: the exact set of staged
instances under the page's series key, their decoded geometry and the
assemble refusals. Any change to the set, through a repeated stage of one
index or the last per-viewport `release`, invalidates the residency for the
next construct.
Construction serializes in the single-threaded worker (decision D5,
`docs/hld/11-decision-log.md:26`), so three cells' first requests share one
construction and one residency insert, each cell adding its
viewport to the residency's reference count through its `volume_construct`
call, a second construct from the same viewport not counting twice. The worker keeps no decoded
frame cache of its own beyond the resident volume: slices decode one at a
time into the volume's allocation and the staged bytes are released after
a successful construct, so the residency budget, not the staged bytes, is
the standing cost. A refused MPR request never replaces
the last usable plane or the stack view, matching the sprint rule that a
refusal keeps the last good frame (`docs/sprints/CURRENT_SPRINT.md:61`).

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Non-square pixel stack, axial reslice. Fixture N below. `voxel_world([2,1,1])` is exactly `(3.2, 0.8, 10.0)` and the axial image reports `column_mm` 1.6 and `row_mm` 0.8 | New crate test in `crates/ocelli-volume/tests/`, built through `group_volumes` and `Volume::construct` from frames made with `PixelSpacing::new(0.8, 1.6)` in the style of `crates/ocelli-volume/tests/construct.rs:48-66`, so `prepare`'s spacing write (`lib.rs:1034-1037`) is under test, citing PS3.3 C.7.6.2.1-1 | PixelSpacing[0] and PixelSpacing[1] swapped, which reports `(1.6, 1.6, 10.0)`, `column_mm` 0.8 and stretches the plane along the column direction, invisible on a square-pixel fixture | implementation, ocelli-volume |
| AC2 | Patient-space oblique sampling over the AC1 volume, and the oblique constructor's control rules. Fixture O below. Output pixel (2,1) carries voxel (2,0,1) value 102, the fractional row's origin `(0.8, 0, 10)` expects 100.5 at pixel (0,0), and the grid's out-of-volume corners draw the named background byte 0 through the background rule on every tier (the tiers A and B presence mask, the tier C post-`raster_into` background). The 30 and 30 degree constructor fixture in Tests pins rotation sign, order, the volume centre and the output spacing | Same crate test for the sampling table, the worker-path test in the `crates/ocelli-wasm/src/volume.rs` test module over `oblique_plane` for the 30 degree table, hand-computed tables in the file headers, the corner background bytes asserted in the crate test and in the volume.rs host test on tier C, and on tiers A and B in the ocelli-render `gate gpu` fixture row of Tests | Treats output pixel `(c, r)` as voxel `(c, r, 0)` and reads voxel (2,1,0) = 12 at pixel (2,1). The 100.5 second plane rejects a sampler that snaps to the nearest ortho plane, which pixel (2,1) alone cannot, since it coincides with coronal row `j = 0`. The shifted copy named in `CURRENT_SPRINT.md:61`. Degrees passed as radians, a reversed rotation sign, the vertical axis read downward, a centre following the base plane, or a plane refused whole because a corner sample is outside the volume | implementation, ocelli-volume and ocelli-wasm |
| AC3 | Slice spacing from consecutive projected IPPs. Fixture S below. `spacing[2]` is 10.0 with a SpacingBetweenSlices tag of 5.0 in the bytes | Worker-path test in the `crates/ocelli-wasm/src/volume.rs` test module (the session test precedent, `session.rs:3449-3526`, the same Rust the wasm module compiles): the fixture files are written as DICOM bytes with PixelSpacing text `0.8\1.6`, IPP gaps of 10.0 and a SpacingBetweenSlices element of 5.0, staged through `volume_alloc` and `volume_stage`, and the construct and plane results assert axial `column_mm` 1.6 and `row_mm` 0.8 and coronal `row_mm` 10.0. The AC1 crate row stays as a regression row pinning the crate's spacing order, and the crate spacing row is a regression row pinning `spacing[2]` 10.0 from IPP gaps alone | Reading (0018,0088), which the crate must never do (`docs/lld/volumes.md:5-8`, `lib.rs:6-7`), producing 5.0 and sampling every off-plane row from the wrong slice. The crate test alone cannot catch this, because `ImagePlane` holds only position, orientation, spacing and dimensions (`image_plane.rs:131-141`) and has nowhere to put the 5.0, so the conversion in the worker's Rust path is where the wrong value would enter | implementation, ocelli-volume and ocelli-wasm |
| AC4 | Reversed stack. Fixture N's files arrive in order slice 2, 1, 0. The assembled volume has origin `(0.0, 0.0, 0.0)` and axial 0 shows slice 0's values | Same crate test over a candidate built in reversed arrival order. Worker-path twin in the volume.rs test module: slices 0 and 2 carry different window pairs and the plane request's default window is sorted slice 0's file window, which rejects reading the first slice in arrival order | Appending in arrival order, which puts the origin at `(0.0, 0.0, 20.0)` and draws the stack flipped. The sort is `lib.rs:937-941`, the origin the lowest projected slice `lib.rs:1039-1042`, placement through `order` `lib.rs:1043` and `lib.rs:609-623` | implementation, ocelli-volume |
| AC5 | Gantry-tilted stack. Fixture T below. `Volume::assemble` refuses `ShearedVolume` with cosine approximately 0.99955, and `TiltedVolume::assemble` keeps it with lateral `(0.3, 0.0, 0.0)` | Crate test in `crates/ocelli-volume/tests/tilted.rs` style | Ignoring the lateral step and drawing a straightened or sheared plane, or consulting the gantry tilt tag, which is not read anywhere in the crate (`docs/lld/volumes.md:6-8`). The bound is `LATERAL_BOUND_MM` 1e-6 (`lib.rs:878`, refusal `lib.rs:960-966`), and `lateral_length()` returns the kept step (`lib.rs:510-512`) | implementation, ocelli-volume |
| AC6 | Named planes are patient-space planes with no floating-point edge. On the AC1 axial fixture the sagittal and coronal planes show superior at the top (row 0 is the largest patient z of the two ends), with the display axes of `MPR_CAMERA_VALUES` (`mprCameraValues.js:8-17`), the sagittal edge letters left A, right P, top H, bottom F and the coronal letters left R, right L, top H, bottom F (the direction-to-letter rule of `preview.rs:3187-3232`, re-derived in the worker's Rust), and the sagittal reply's aspect is `aspectX` 1 and `aspectY` 12.5 through `greyAspect` (`page.html:5521-5525`). On a coronally acquired fixture (IOP `1\0\0\0\0\-1`, Fixture P below) the "acquired" mode shows that acquisition's plane, reading voxel (2,0,1) = 102 at pixel (2,0) of slice k = 1, and the patient-space sagittal plane reads pixel (2,1) = voxel (2,1,2) = 212 per the Fixture P table. Every named plane of both fixtures has zero `Absent` samples, and the AC1 coronal plane at j = 1 pixel (3,0) holds voxel (3,1,2) = 213 | Worker-path test in the volume.rs test module over staged DICOM bytes of both fixtures, asserting each named plane's `Absent` count is zero, the far-corner value and the letters, plus one browser row in `mpr.mjs` asserting the page's `aspectX` 1 and `aspectY` 12.5 for the sagittal reply | A volume-axis plane served under a patient name, which reads 122 where the patient plane reads 212, a sagittal or coronal plane drawn feet up because row 0 was inferior, or producing the named planes through `reslice_oblique`, where the AC1 coronal plane's column 3 recomputes `3 * 1.6 / 1.6` to `3.0000000000000004`, corner i = 4 leaves `dims[0]` = 4 (`ortho.rs:287-289`) and every pixel of the last column paints as background | implementation, ocelli-volume and ocelli-wasm |
| AC7 | Window and Modality LUT rules on a plane: the `LutChain` the worker builds applies the fixture's `ModalityTransform`, slope 2 and intercept -1024, exactly once on every tier, the volume holding stored values, so the AC2 fractional sample 100.5 stored arrives as the modality value `100.5 * 2 - 1024` = -823, on tiers A and B through the chain `volume_window` passes to `set_voi` and the `StoredRoute::PreApplied` upload (`graph.rs:3263-3268`, `pre_apply` at `graph.rs:588-593`), that `set_voi` call preceding the first `show_ortho` of the viewport and the first after a series replace, so `pre_apply` reads the series pair and not the identity pair `stack_pass()` records (`canvas.rs:346-347`), a `show_ortho` first leaving the first plane blank until the next upload (`graph.rs:2825-2834`) and on tier C through the `Presentation`'s chain, the host applying the transform never. The numeric window centre -823, width 4, LINEAR, PS3.3 C.11.2.1.2.1's `c' = c - 0.5` = -823.5 and `w' = w - 1` = 3, `y = ((x + 823.5)/3 + 0.5) * 255`, puts x = -823 at `y` 170.0 and the byte through `display_index` is 170, a floor to the stored integer 100 gives -824, `y` 85.0 and byte 85, a round to 101 gives -822, `y` 255.0 and byte 255, the same window under LINEAR_EXACT, PS3.3 C.11.2.1.3.2's `y = ((x - c) / w + 0.5) * 255`, puts x = -823 at `y` 127.5 and byte 128, the fixture plane's out-of-volume samples (its column 3 sits at x = 5.6 and its row 2 at z = 30, both outside the volume) draw the named background byte 0 under the normal window and under an inverted window on every tier, where the present sample reads 170 normal and 85 inverted (the tiers A and B presence mask applied after the LUT, the tier C background applied after `raster_into`), a series carrying a Modality LUT Sequence refuses by name before construction, a series whose slices disagree on slope, intercept or type refuses by name, a `window` message naming a file window index refuses by name, and the plane's initial window is sorted slice 0's file window with its VOI LUT Function when present, LINEAR when that element is absent, otherwise the automatic window under LINEAR_EXACT | Tier C only in the volume.rs host test: the tier C raster bytes under the normal, inverted and LINEAR_EXACT windows, the background corner bytes and the background choice the worker makes, `Background::Refuse` for every named plane and `Background::Mask` for an oblique, plus the refusals. Tiers A and B in the ocelli-render `gate gpu` fixture row of Tests, `#[ignore]`d adapter tests asserting byte 170 under the normal window and byte 85 under the inverted one through `set_voi`, `show_ortho` and `tick` in that order, and one row calling `show_ortho` before a pair-changing `set_voi` and asserting the viewport draws nothing until the next `show_ortho` (`graph.rs:2825-2834`), where a second transform application reads byte 0. On a window message with no reslice call the tier C byte changes. Browser rows in `mpr.mjs` for the visible window behaviour | A sample rounded to a stored integer before the transform or the table (`LutDescriptor::lookup`'s floor, `lut.rs:185-188`), a Modality LUT Sequence accepted and floored (`lut.rs:251-254`), a host application on top of the graph's `PreApplied` upload, which reads byte 0, a window function hard-coded to LINEAR, which draws the LINEAR_EXACT row at 170 instead of 128, a stored sample substituted for an absent one, a file window index silently applied to a plane, a tier C window change that does nothing or re-reslices, or out-of-volume samples painted as stored zero or refused whole | implementation, ocelli-render and ocelli-wasm |
| AC8 | Readout position: the worker's probe returns the modality value, the stored sample through the same applied `ModalityTransform` (in the fixture slope 2 and intercept -1024, so stored 112 reads -800), and the patient point of plane pixel `(c, r)` from the `ObliquePlane` equation (`ortho.rs:15-20`), matching the pointer fixture row in Tests for one named pixel of each plane | Worker-path test over `volume_probe`, plus browser rows in `mpr.mjs` | The PixelSpacing swap, which reads `(1.6, 1.6, 10.0)` on the axial plane, a feet-up sagittal, a probe that reads the acquired slice instead of the volume, or a probe that replies the stored number, missing the transform or applying it twice | implementation, ocelli-wasm |
| AC9 | The module loads lazily and the render module's size record is byte-identical: no volume-module byte is fetched until a cell enters an MPR mode, and the render module's recorded bytes in `ci/wasm-size-budget.json` (`scripts/pin_and_size_check.py:91`) are unchanged by this story, which holds only while the mask shader's growth to the render module stays inside its recorded tolerance (`TOLERANCE` 0.05, `scripts/pin_and_size_check.py:270`), reported by the size check | Browser observation in `mpr.mjs` that the volume module's fetch begins on the first MPR mode and not before, plus the gate's render size check over `pkg` (`check_size`, `scripts/pin_and_size_check.py:778`) | A module loaded at page open, or a render-module growth absorbed into the volume module's budget. The render budget is never touched (`scripts/pin_and_size_check.py:1189,1194` name that rule for the other budgets) | integrated browser and the size gate |
| AC10 | The new size record's accept path: `ci/wasm-volume-size.json` is written only by the accept path from a measured `pkg-volume` build, carrying bytes, tolerance and note in the shape of `ci/wasm-decode-size.json:1-5`, and the check refuses a drift beyond the tolerance | `check_volume_size()` beside `check_decode_size()` (`scripts/pin_and_size_check.py:605`) and `accept_volume_budget()` beside `accept_video_budget()` (`scripts/pin_and_size_check.py:906`), exercised as the decode and video paths are, with `VOLUME_PKG`, `VOLUME_BUDGET` and `VOLUME_EXPORTS` patched in the unit suite's `setUp` and `main()` and the volume record and package planted (`test_pin_and_size_check.py:538-563`'s pattern) | An invented byte count, a tolerance change, an accept that writes anything but the record, or an unpatched `VOLUME_PKG` left pointing at the real tree | the size gate |
| AC11 | Tier A draw on a real adapter: a volume constructed and a plane drawn through `show_ortho` (`graph.rs:4140-4158`) on a tier A adapter, with the presented event on the ring and the plane visible in the cell | Browser row in `mpr.mjs` recording the resolved tier and the presented event, on a real adapter where the host provides one. When the resolved tier on the run is not A, the software adapter's run typically resolves B or C (`offscreen-canvas.mjs:28-35`), so the row is recorded as open evidence and never as passed, matching the host-dependent evidence rule (`docs/sprints/CURRENT_SPRINT.md:65`) | A plane that never publishes, a tier A cell silently served by the CPU raster without the tier recorded, an adapter requested per frame, or a software-adapter run recorded as tier A evidence | integrated browser |
| AC12 | Oversize-plane refusal on any adapter: a plane whose width or height exceeds the adapter's `max_texture_dimension_2d` through `Upload::from_extent` (`graph.rs:3159-3163`) refuses `OrthoError::Upload` by name (`UploadError::ExtentUnavailable`, `graph.rs:511-512`, wrapped at `ortho.rs:64`) and keeps the last plane, never quietly downsampled | The oversize assertion rides the ocelli-render `gate gpu` fixture as an `#[ignore]`d adapter test: an `OrthoImage` one texel wider than the device's `max_texture_dimension_2d` returns `OrthoError::Upload` and leaves the previous texture and the upload count unchanged (the `show_ortho` doc at `graph.rs:4124-4135`), open evidence where the run has no adapter, like AC11 and AC2 and AC7's rows. No host test asserts `show_ortho` itself, because the graph lives in the wasm32-only canvas module (`lib.rs:42-43`) and the limit needs a device. The volume.rs host test covers the worker's own part only: given that refusal value, the status reply names it, a refused ring event is pushed, and the cell's held plane is unchanged. Plus a browser row on the software adapter | A silent downsample, a texture larger than the device limit accepted, a host test asked to drive `show_ortho` it cannot reach, or a refusal that discards the last plane | implementation, ocelli-render and integrated browser |
| AC13 | Tier C through `present_cpu_plane`: a plane drawn into the per-viewport CPU canvas table's slot for the cell in `crates/ocelli-wasm/src/volume.rs` and published as presented kind 6 (`boundary.rs:216`), with a linear raster refused as `SecondInterpolant` before the image is read (`ortho.rs:116-118`), and the preset's three cells each draw on a CPU adapter from the one worker | Worker-path test asserting the table's per-viewport blit of `present_cpu_plane`'s output bytes and the refusal, plus a browser row on a CPU cell showing the preset's three cells | A tier C plane drawn through a GPU path, a linear raster silently accepted, or three CPU cells sharing one thread-local canvas slot (`canvas.rs:761-768`) so only the last bound cell shows | implementation and integrated browser |
| AC14 | Pixels never leave the worker: the volume module's bindings expose no pixel readback, the page receives facts and ring events only, and views over linear memory stay in `bulk.ts` and `panic.ts` (`decode-worker.js:14-15`) plus the new `writeVolumeInstance` in `bulk.ts` | The export check beside `check_decode_exports` (`scripts/pin_and_size_check.py:587`) asserting the volume bindings export the volume surface, name no pixel getter and do not carry the `cpu_resize` render-only export, whose cfg gains `not(feature = "volume-worker")` (`lib.rs:45-52`), plus grep over the emitted `.d.ts` | A `getImageData`-like export, a pixel-returning export, or a page-side canvas readback of the worker's canvas | the size gate |
| AC15 | The remote route through the same worker, phase 2: a series retrieval fetches every instance of the series under one intent with bounded concurrency through the existing DICOMweb provider, stages each `multipart/related` body as kind 1 with its boundary (`dicomweb-viewer.ts:1068-1123`), and the same plane draws from the same module | Browser row in `mpr.mjs` over the DICOMweb panel (`page.html:826`, `page.html:835-836`) asserting one module load serves both routes, the fetch count equals the instance count, and the selected instance is not fetched twice. The remote browser section stays out of the gate arm until phase 2 lands. If phase 2 carries to S50 as the operator anticipated, its rows stay open evidence then | A second worker script, a fetch count above the instance count, a body staged without its boundary so the parse fails, or a native route for remote bytes | integrated browser |
| AC16 | Refusal and retry keeping the last plane: every named refusal (too few slices, shear, tilt, modality disagreement, Modality LUT Sequence, multiframe, duplicate position, `ResidencyExceeded`, out-of-range index, oblique refusal, `PlaneIncomplete` on a named plane that somehow carries an `Absent` sample, `OrthoError::Upload` on an oversize plane) answers by name, lands a refused event on the ring and keeps the last drawn plane, and a retry after a transient refusal draws | Worker-path test per refusal in the volume.rs test module, the oversize `OrthoError::Upload` row there asserting the worker's answer to the refusal value only, its adapter half riding AC12's `gate gpu` row, plus the browser negative section in `mpr.mjs` | A partial commit, a silent substitution with another plane, a sheared stack drawn straightened, or a refusal that clears the canvas | implementation and integrated browser |
| AC17 | Cell switch and series replace discarding stale replies, shared residency, trap and residency id: switching a cell back to stack mode mid-request, replacing the series mid-request, and a pending probe at the moment of the switch all discard the stale reply by generation (`decode-worker.js:35-39`, `render-worker.js:34-41`'s ownership rule), a reply whose residency id no longer matches the cell's resident volume is discarded, in the preset replacing cell 1's series leaves cells 2 and 3 stepping, and an injected trap respawns the worker, replaces the cell canvases, re-stages and bumps every generation | Worker-path test over the generation rule, the residency-id discard and the per-viewport release reference count, plus browser lifecycle rows in `mpr.mjs` with an injected reply delay, an injected trap and the preset series replace | A settled reply bypassing generation validation, a stale plane painting over the new source, a series replace in one cell that evicts the volume the other preset cells draw, or a reply accepted after a residency replace | implementation and integrated browser |
| AC18 | Viewer workflow: open a local folder of the fixture slices, choose the MPR preset (`data-columns` 3, `data-rows` 1, `page.html:901`, asserted in `mpr.mjs`), see the three orthogonal planes of the outlined cell's series from one resident volume, change one cell's orientation mode per cell, and read the value and patient position under the pointer from the probe, matching the pointer fixture row for one named pixel of each plane | New permanent browser case `examples/folder-viewer/tests/browser/mpr.mjs`, fixture files built with `shortEl` and `longEl` (`tools/bench/src/viewer_work.mjs:185,198`) as `tests/browser/window.mjs:78,229-232` builds its fixtures, opened through the folder input (`page.html:1064`) | A text panel, a library-only demo, a preset that sets `data-columns` 1 and `data-rows` 3 (one column of three rows, `page.html:905`), a preset that sets three volumes instead of three cells over one, or a readout disconnected from the probe counted as MPR. The planes must come from the volume worker and draw into the cell's canvas | integrated browser |
| AC19 | Per-frame tools refuse by name in an MPR cell: the value and patient-position readout are served by the probe, while measure, region, histogram, marks, the display shutter toggle, the overlay toggle and F-209 link each refuse, each keeping the cell's plane and the stack cells untouched | One worker-path or browser row each in `mpr.mjs`, including one each for the display shutter toggle and the overlay toggle | A tool that reads the acquired slice at the plane's pixel position, a shutter or overlay mask applied from the acquired frame, or a link that compares an MPR cell as if it showed an acquired frame (`link.rs:51,113`'s inputs are per-frame planes) | implementation, folder-viewer |
| AC20 | Existing workflows still work and the bench rows are registered: window presets, links, marks, conformance, colour, video and the S46 to S48 suites pass unchanged, and the two subjects `viewer.mpr_first_plane` and `viewer.mpr_plane_step` exist in `tools/bench/subjects.json` with their definition fields before any runner exists | Existing permanent suites, `tests/browser/window.mjs`, `marks-tools.mjs`, `link.mjs`, `conformance.mjs` and the Rust `tests/*.rs`, plus the registry row | A new control breaking another source kind or viewport mode, or a timing claim with no registered subject | integration |
| AC21 | More matrix and docs name the actual state: phase 1's claim is MPR available on the local route with its limits and the remote route named as phase 2 and refused per AC25 until then, tilted stacks refused, each per-frame tool named as not yet available on MPR planes, and the More row and the LLD stating that an MPR series is held twice on the local route (rewrite ruling 4). When phase 2 lands, AC26 moves the remote wording to available | `more.html:166`, `more.html:232`, `more.html:354-356`, `use.html:957` updated, plus a browser observation in `mpr.mjs` | Library-only status passed off as viewer availability, a both-routes claim while phase 2 is open, a documentation-only check with no viewer observation, or an MPR series' double hold left unstated | integration |
| AC22 | GPU device loss while a cell is in MPR: the worker refuses plane draws by name and keeps each cell's last plane, the pure `recovery_action` over `DeviceState` in volume.rs returns `Rebuild` for a recoverable loss and `Unavailable` for a deliberate destroy through `caps::recovers_from` (`caps.rs:152-157`), and the re-show list it computes from the residency table alone names each cell's held plane with a bumped generation. The wasm32-only driver calls `GpuContext::recover` (`gpu.rs:437`), re-attaches the surfaces and re-shows the list's planes | Host test over the pure parts only: one fabricated `DeviceLoss` with reason `Unknown` (`gpu.rs:124-129`) asserting `recovery_action` returns `Rebuild` and the re-show list names the cells and their planes, and one fabricated `Destroyed` loss asserting `Unavailable`. `inject_loss` is not the seam, because it is `#[cfg(test)] pub(crate)` in ocelli-render (`gpu.rs:567-570`) and unreachable from ocelli-wasm's tests, so no host assertion covers the adapter-bound `recover` call or a re-shown pixel. The real-device path is open evidence in `mpr.mjs` | A device loss surfacing as an unnamed upload or surface error, a loss that clears the cells, a host test asked to assert the adapter-bound recovery itself, a recovery that redraws from a re-staged series instead of the resident volume, or a test seam added to ocelli-render against that file's stated rule | implementation, ocelli-wasm |
| AC23 | Cell capacity: the ninth MPR cell of a 3 by 3 layout (`page.html:898-908`) refuses by name and keeps its stack view, because the worker keeps its own per-cell table with `CAPACITY` 8 in the host-compiled part of volume.rs, refusing the ninth cell before any bind on every tier, and on tiers A and B the canvas table's `row_index` refusal (`canvas.rs:25-42`, refusing 8 and above at `canvas.rs:152-156`, wasm32-only per `lib.rs:42-43`) stands as the second line of defence | Host test over the worker's own capacity guard in the volume.rs test module, plus a browser row placing nine cells in MPR | A ninth bind that silently replaces an earlier cell's viewport row, a ninth cell left with no answer, or a capacity guard living only in the wasm32-only canvas table, unreachable from the host test | implementation and integrated browser |
| AC24 | Resize: a layout change or a window resize while a cell is in MPR sends the `resize` message (`render-worker.js:373`'s precedent), the worker calls `resizeOffscreenCanvas` (`canvas.rs:98-114`) on tiers A and B and the CPU canvas table's resize on tier C, and the plane redraws at the new device extent with its facts aspect preserved | Worker-path test over the `resize` message resizing the tier C table's cell, plus a browser row in `mpr.mjs` that changes the layout and asserts the plane's drawn aspect against the `facts` reply's `aspectX` and `aspectY` | A bitmap left at its first extent and stretched by CSS, drawing the plane at the wrong aspect after the `facts` reply gave the right `aspectX` and `aspectY` | implementation and integrated browser |
| AC25 | Phase 1 remote refusal: on a DICOMweb-sourced cell an MPR mode refuses by name in the page before the volume module loads, the cell keeps its stack view, and no `bytes` message is sent | Browser row in `mpr.mjs` inside the gate arm, over the DICOMweb panel (`page.html:826`, `page.html:835-836`), asserting the named refusal, the unchanged stack view and no volume-module fetch. The row is removed from the gate arm when phase 2 lands | A remote cell that stages nothing and hangs, a remote cell that posts the one selected instance and refuses `TooFewSlices`, or a remote cell entering MPR with no specified answer | integrated browser |
| AC26 | Phase 2 docs move: when the phase 2 series retrieval lands, `more.html` and `use.html` move the remote route from named as phase 2 to named as available, and the phase 2 browser section of `mpr.mjs` joins the gate arm | `more.html:166`, `more.html:232`, `more.html:354-356` and `use.html:957` re-checked when AC15 records its evidence, and the AC25 gate row removed | A both-routes claim left standing while the retrieval is still missing, or docs updated with no recorded remote evidence | integration |

## Approach

The smallest implementation in terms of the transcribed source, in order:

1. Write the AC1 to AC5 fixture tests first against the existing
   `ocelli-volume` API. If any hand-computed row fails, the defect is in the
   plan or the crate, and the plan stops for review before any worker code.
   No tolerance changes and no new numeric rule is introduced.
2. Implement `frame_plane` in the new `crates/ocelli-volume/src/frames.rs`,
   and `named_plane` and `oblique_plane` in
   `crates/ocelli-volume/src/ortho.rs`, each with its fixture, and
   `group_planes`, `Volume::assemble_planes`, the
   `VolumeError::ResidencyExceeded` variant and the generalised `prepare` in
   `crates/ocelli-volume/src/lib.rs`, with the plane-only fixture row of
   Tests.
3. Add the `volume-worker` feature and the optional `ocelli-volume`
   declaration to `crates/ocelli-wasm/Cargo.toml`, the exact-set and graph
   checks to `scripts/decode_graph_check.py` with the volume-worker
   exact-set test in `scripts/tests/test_decode_graph_check.py`, the
   `wasm-volume` case to
   `bin/ocelli.sh` and its `wasm` and browser gate arms, the `test` arm's
   volume-worker line and the feature's host clippy line, the `pkg-volume`
   pack directory with its `.gitignore` and eslint ignore entries, the
   `serve.rs` `/lib/ocelli-volume/` routes and the `VOLUME_WORKER` constant
   with its `/volume-worker.js` route and route test, the `csp.rs` worker
   policy doc line, `ci/wasm-volume-size.json` and
   its check and accept path in `scripts/pin_and_size_check.py` with the
   volume patches and accept tests in `scripts/tests/test_pin_and_size_check.py`.
4. Implement `crates/ocelli-wasm/src/volume.rs` under the module cfg stated
   in Scope: the volume session
   and its
   ticketed exports, `VOLUME_RESIDENCY_BYTES` with its pin test, the
   header-computed size check over the plane-only records and slice-at-a-time placement, the
   reference-counted per-viewport residency, the ring events with the
   residency id payload, the per-viewport CPU canvas table, the
   device-loss refusal and the pure `recovery_action` over
   `DeviceState` with its fabricated-`DeviceLoss` host test, the `LutChain`
   built for `set_voi` and for the tier C `Presentation`, the facts post-pass
   and the probe, with the fixture assertions of AC3, AC4, AC6, AC7, AC8,
   AC12's worker-side answer to the oversize refusal value, AC13, AC16,
   AC22, AC23 and AC24 in the module's test code, the oversize
   `show_ortho` assertion itself riding the ocelli-render `gate gpu`
   fixture of AC12, which no host test can reach (`lib.rs:42-43`).
5. Write `examples/folder-viewer/src/volume-worker.js` with the message
   contract and the per-kind allowlists, and add `writeVolumeInstance` to
   `packages/core/src/bulk.ts` in `writeStack`'s ticketed shape
   (`bulk.ts:150-173`).
6. Add the per-cell page controls, the MPR preset with each cell's
   dedicated canvas element, the lazy module load, the `window` and
   `resize` senders and
   the generation discipline in `page.html`.
7. Add the browser case `mpr.mjs` with its lazy-load, tier, negative,
   lifecycle and per-cell sections, and the remote section under phase 2,
   which stays out of the gate arm until phase 2 lands.
8. Define the two bench subjects in `tools/bench/subjects.json` with their
   runners, before any timing claim: `viewer.mpr_first_plane` and
   `viewer.mpr_plane_step`. Each definition names the workload (the corpus
   series the other viewer subjects use), the start event (the page posts
   the `construct` or `plane` message to the volume worker, so the lazy
   module load is inside the measured span), the end event (the page
   consumes the matching `facts` reply), the clock (`performance.now()` in
   the page, named in each definition, the pattern `subjects.json:26` uses
   for the page-timed wasm subject), the release build requirement and no
   threshold, measured in the end-of-sprint batch, per
   `.claude/commands/design.md:293-295`'s timing requirements. Each row
   carries the registry's `$fields` (`tools/bench/subjects.json:9-20`):
   `unit` in milliseconds, `dimensions` `["host", "profile", "series"]`,
   `tiers` `["A", "B", "C"]`, because the plane answer now differs per tier
   (GPU on A and B, the CPU raster on C), `subject_story` `F-203` and
   `feeds` `["F-203"]`, with the sample validity the timing requirement asks
   for stated in each definition.
9. Phase 2: implement the series retrieval in
   `packages/core/src/dicomweb-viewer.ts` and its page wiring, marked
   phase 2, fetching every instance of the series under one intent with
   bounded concurrency and staging each multipart body as kind 1 with its
   boundary (AC15), then move the docs from naming the remote route as
   phase 2 to naming it available and join the phase 2 browser section to
   the gate arm (AC26).
10. Update `more.html`, `use.html` and the LLD files listed below.

Rejected alternatives:

- The native `/mpr` route of the previous draft. Superseded by the
  operator's GPU route ruling of 2026-11-24. The route, the native
  `VolumeCache` and its config budget, the round permit, `/forget`
  invalidation and the 410 repost all fall with it.
- A page-side plane computation with the F-202 render worker's CPU raster.
  This would re-implement plane arithmetic in JavaScript, which the pixel
  arithmetic rule forbids.
- Reusing `finish_preview` for the plane reply. Rejected because it stamps
  the acquired frame's width, height, facts, calibration, overlay and
  shutter onto a plane whose geometry differs, the sprint's defect class
  (`preview.rs:1790-1794` reads them from `HeldFrame`).
- A volume surface inside the shipping render module. It would grow the
  render module against its own budget and load the volume cost for every
  stack viewer. The separate lazy module is the video-worker precedent
  (`Cargo.toml:94-100`).
- A separate demo page. Refused by the operator's one-viewer ruling.

## Dependencies, write ownership and resources

Declared dependencies, from `docs/sprints/BACKLOG.md:430`: F-202, F-245,
F-197, F-052, F-053, F-X004. Status at planning: F-202 and F-245 are
in-progress in S49 (`BACKLOG.md:429,433`), F-052 done (`BACKLOG.md:205`),
F-053 done (`BACKLOG.md:206`), F-X004 done (`BACKLOG.md:216`), F-197 done
(`BACKLOG.md:339`). Same-sprint dependencies must be done before the
consumer starts, as `/start-feature` requires. The volume worker builds on
F-202's worker pattern (the message contract, the generation discipline and
the canvas bind) and F-X004's `present_cpu_plane` is the tier C draw.

Source-level dependencies: the worker's Rust path uses the volume assembly
and reslice in `crates/ocelli-volume`, the frames and LUT chain in
`crates/ocelli-cache` and `crates/ocelli-pixel`, the parse and codec image
edges in `crates/ocelli-dicom` and `crates/ocelli-codec` (the
`decode-worker` set, `Cargo.toml:158-163`), and the graph, ortho and colour
surfaces in `crates/ocelli-render` through the implied `render-worker`
edge (`Cargo.toml:116-120`).

Licence posture: `packages/wasm/scripts/stage.mjs` ships only `pkg` and
`pkg-decode` (`stage.mjs:32-33`), so the volume module is not an npm
artefact and `stage.mjs` does not ship `pkg-volume`. The module is still
served to users by the showcase, but the shipped licence closure
`scripts/licence_check.py`'s `_rust_shipped` walks
(`licence_check.py:1302-1304`) covers shipped modules under F-202's extended
rule, and a
showcase-only module is outside it until a shipping decision makes it an
npm artefact, which would add the volume resolve to those queries.

Files that cannot have concurrent writers: `crates/ocelli-wasm/Cargo.toml`
(the feature and the optional `ocelli-volume` declaration),
`crates/ocelli-wasm/src/lib.rs` (the module declaration and the
`not(feature = "volume-worker")` arm on the `cpu_resize` cfg, `lib.rs:45-52`),
the new `crates/ocelli-wasm/src/volume.rs` (the volume session, exports,
residency budget, the pure `recovery_action` and tests),
`crates/ocelli-wasm/src/canvas.rs` (a named `pub(crate)` accessor for the
table's graph, context and adapter, `canvas.rs:32-42`),
`bin/ocelli.sh` (the `wasm-volume` case, the `wasm` and browser gate arms,
the `test` arm's volume-worker line and the feature's host clippy line),
`scripts/decode_graph_check.py` (the
`volume-worker` exact-set and graph checks),
`scripts/tests/test_decode_graph_check.py` (the volume-worker exact-set
test),
`examples/folder-viewer/src/serve.rs` (the `/lib/ocelli-volume/` routes, the
`VOLUME_WORKER` `include_str!` constant, the `/volume-worker.js` route and
its route test), `examples/folder-viewer/src/csp.rs` (the worker-policy doc
line naming three worker responses),
`.gitignore` and `eslint.config.js` (the `pkg-volume` entries),
`scripts/pin_and_size_check.py` (the volume size check, export check,
accept path and the `pkg-volume` presence rule),
`scripts/tests/test_pin_and_size_check.py` (the patched `VOLUME_PKG`,
`VOLUME_BUDGET` and `VOLUME_EXPORTS`, the planted volume record and package
and the volume accept tests), `ci/wasm-volume-size.json` (the record),
`packages/core/src/bulk.ts` (`writeVolumeInstance` and
`SessionVolumeExports`), the new
`examples/folder-viewer/src/volume-worker.js`, `page.html` (per-cell
controls, preset, dedicated canvas elements, lazy load, generation, the
`window` and `resize` senders),
`crates/ocelli-volume/src/lib.rs`
(the frames module declaration, the plane-only `group_planes` and
`Volume::assemble_planes`, the `VolumeError::ResidencyExceeded` variant and
the generalised `prepare`), the new
`crates/ocelli-volume/src/frames.rs`, `crates/ocelli-volume/src/ortho.rs`
(`named_plane`, `oblique_plane`), `crates/ocelli-render/src/ortho.rs` (the
`background` mode on `present_plane`, mask mode passing the
placeholder-padded samples and the `&[u8]` presence mask, and the
post-`raster_into` background on `present_cpu_plane`),
`crates/ocelli-render/src/graph.rs` (the `background: Background`
parameter on `show_ortho` (`graph.rs:4140-4146`), the mask written to the
new group 1 binding in the same upload, the presence mask in `GRAPH_WGSL`'s
`fs_main` and its group 1 layout, a non-orthographic stack upload binding an
all-present mask, checked against the pinned wgpu version's documentation),
`more.html`, `use.html`,
`tools/bench/subjects.json` (two new subject rows with runners),
`docs/lld/viewport.md`, `docs/lld/feature-availability.md`, `docs/lld/cache.md`
(the worker's residency budget joins the budgets that section records and
states that an MPR series is held twice on the local route,
`docs/lld/cache.md:182-187`), `docs/lld/benchmarks.md` (the two new viewer
subjects join the folder viewer list, `docs/lld/benchmarks.md:691-698`),
`docs/lld/volumes.md` (the five new functions beside the reslice
section), the new crate test files, the new ocelli-render fixture and the
new browser case. Phase 2 adds
`packages/core/src/dicomweb-viewer.ts` and
`packages/core/src/dicomweb-viewer.test.ts` (the series retrieval), marked
phase 2. F-202 and
F-245 both touch `page.html` in this sprint, so the implementation order
and the shared-page rule of the sprint plan apply. The remote half shares
the worker: both routes stage bytes into the same worker script and the
same module, so the remote half adds page wiring and no second worker. The
one GPU-resource write beyond the graph calls the story already owns is the
presence mask in `GRAPH_WGSL`'s `fs_main` and its group 1 layout, and no new
`unsafe` is introduced.


### Pass 7 and pass 8 write-set additions

- `crates/ocelli-render/tests/ortho.rs`, `crates/ocelli-render/tests/oblique.rs` and `crates/ocelli-render/tests/cpu_plane.rs`: the existing `show_ortho`, `present_plane` and `present_cpu_plane` calls gain the `Background::Refuse` argument, with no assertion changed, so `oblique.rs`'s and `cpu_plane.rs`'s refusals of an absent oblique sample still hold under `Refuse`.
- `examples/folder-viewer/src/more.html` around lines 384 to 387: the snippet's `present_plane` and `present_cpu_plane` calls gain the mode, and its sentence "An absent sample or a raster refusal writes nothing" becomes true only under `Background::Refuse`, with the `Background::Mask` behaviour stated beside it.

## Verification and evidence reuse

Focused checks while implementing: `bin/ocelli.sh check` and
`bin/ocelli.sh test` for `ocelli-volume`, `ocelli-wasm` and
`ocelli-render`, `cargo test -p ocelli-wasm --no-default-features
--features volume-worker` for the worker path, which a default-featured
`bin/ocelli.sh test` for `ocelli-wasm` does not compile (`bin/ocelli.sh:178-186`
runs default features first and the feature-gated lines beside it), and
`node examples/folder-viewer/tests/browser/mpr.mjs`
for the viewer, and `bin/ocelli.sh gate gpu` (`bin/ocelli.sh:651`) for the
ocelli-render fixture's `#[ignore]`d adapter tests, which carry the tiers A
and B bytes of AC2 and AC7 and AC12's oversize refusal row. The size gate runs over both packs: the render record
(`bin/ocelli.sh wasm`) and the volume record (`bin/ocelli.sh wasm-volume`),
with `check_volume_size()` in both return points of `check_size`
(`scripts/pin_and_size_check.py:801,815`). Every exit code is read from
the command itself, never from the end of a pipe.

Final required profile: the sprint gate set on the final staged integration
tree, per `.claude/WORKFLOW.md`. Record exact source, selected tests, direct
exit codes and observations.

Evidence reuse: the AC1 to AC5 fixture tables are the permanent hand-computed
record, following the header style of `tests/browser/window.mjs:1-20`, which
states its fixtures and grey values in the file. The tier evidence splits by
harness: tier A on a real adapter where the host provides one, tiers B and C
on the software adapter the harness launches with swiftshader arguments
(`packages/core/offscreen-canvas.mjs:28-35`), the resolved tier recorded in
each observation. The tiers A and B byte assertions of AC2 and AC7 and
AC12's oversize refusal row ride the ocelli-render `gate gpu` fixture and
are open evidence where the run has no
adapter, like AC11. The library tier refusals reuse
`docs/lld/feature-availability.md:36`'s F-X004 contract, recorded as a
library note under Boundary and tier, not as a showcase tier row.

Performance: F-203 claims one new performance axis, the worker plane path,
measured by two new subjects per ruling 5, which stands. `viewer.mpr_first_plane` times
one series' first construct through its plane's consumed facts reply, and
`viewer.mpr_plane_step` times one still-index step of an MPR cell to the
same end event. Both runners are defined in Approach step 8, registered in
`tools/bench/subjects.json` with the definition fixed before the runner
exists, per the registry's own rule that the row exists when the measurement
is defined (`subjects.json` `$about`, third paragraph). Both are measured in
the end-of-sprint batch with no threshold, because a new axis needs its
instrument before any claim. The stack route's hot path is unchanged, so the
existing subjects `viewer.open`, `viewer.first_image`, `viewer.scroll_rate`,
`viewer.window_step` and `viewer.resident_memory`
(`tools/bench/subjects.json:164,176,188,200,212`) are re-run only if the
shared decode path changes. A measurement needing an idle host is recorded
as open evidence and is never passed on a busy machine, matching
`docs/sprints/CURRENT_SPRINT.md:65`.

What invalidates evidence: any later change to the message contract, the
fixture values, the page control vocabulary, the residency budget's inputs
or the module's export surface.

## Boundary and tier

- wasm-bindgen: in `ocelli-wasm` only, where it already lives. The new
  exports are in `crates/ocelli-wasm/src/volume.rs` and no other crate
  gains a binding.
- Pixels across the boundary: never out. Encoded bytes go in through the
  bulk channel, planes are drawn onto canvases the worker owns, and there
  is no readback export. Section 17.4's state readback is a copied struct,
  not a pixel surface (`docs/hld/14-the-boundary-in-code.md:83-99`). AC14
  holds this with an export check.
- Views over linear memory: `bulk.ts` and `panic.ts` only
  (`decode-worker.js:14-15`), plus the new `writeVolumeInstance` in
  `bulk.ts`, so the two-file rule keeps its home.
- Render-loop allocation: none. The plane draw is one batched request and
  one draw per animation frame, one `queue.submit()` per frame
  (`docs/hld/23-performance-rules.md:20-28`), and the ring is drained once
  per frame. Volume construction is not a render-loop call.
  `Volume::reslice` starts from `Vec::new()` (`ortho.rs:135`) and
  `fill_oblique` pre-sizes with `Vec::with_capacity` (`ortho.rs:182`), so a
  plane step allocates its output once, outside the loop.
- unsafe: none. No file in this story is one of the two permitted.
- Showcase tier rows, for the route this story ships:
  - Tier A (WebGPU): phase 1, MPR available on the local route, the remote
    route refused by name until phase 2 (AC25). The GPU holds the
    one plane texture with its presence mask. The plane draws through `show_ortho`
    (`graph.rs:4140-4158`) on the adapter the worker resolved, `set_voi`
    with the series' `LutChain` preceding the first `show_ortho` of a
    viewport and the first after a series replace, so `pre_apply` reads the
    series pair (`graph.rs:3265-3268`) and not the identity pair
    `stack_pass()` records (`canvas.rs:346-347`), with the
    extent limit `max_texture_dimension_2d` through `Upload::from_extent`
    (`graph.rs:3159-3163`) and residency host-side under
    `VOLUME_RESIDENCY_BYTES` per decision D11. Evidence on a real adapter
    (AC11), open evidence when the run resolves another tier.
  - Tier B (WebGL2): phase 1, MPR available on the local route, the remote
    route refused by name until phase 2 (AC25). The plane draws through
    `show_ortho` like tier A, with the same `max_texture_dimension_2d`
    extent limit (`graph.rs:3159-3163`) and the same presence mask. A plane wider or taller than the
    limit refuses `OrthoError::Upload` by name and keeps the last plane,
    never quietly downsampled (AC12). There is no bricking and no volume
    residency on the GPU on this path.
  - Tier C (CPU): phase 1, MPR available on the local route, the remote
    route refused by name until phase 2 (AC25), through `present_cpu_plane`
    (`ortho.rs:108-136`) into the per-viewport CPU canvas table's slot for
    the cell (AC13).
  - The tier resolves once at startup (`docs/hld/05-rendering.md:20`), and
    the worker keeps one tier label per table the way the canvas table
    does (`canvas.rs:38-40`).
- Library note, not a showcase row: `show_ortho` refuses a linear
  interpolant before the image is read (`graph.rs:4147-4149`),
  `present_cpu_plane` refuses a linear raster before reading the image
  (`ortho.rs:116-118`), F-X004 (`docs/lld/feature-availability.md:36`), and
  `present_plane` refuses tier C before the image is read
  (`crates/ocelli-render/src/ortho.rs:54-56`). The F-202 render worker
  binds no GPU device and never requests an adapter
  (`render-worker.js:7-11`), which is F-202's landed posture for the stack
  route and is unchanged by this story. No CPU ray and
  no slab on tier C (`docs/lld/viewport.md:306`).

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 non-square pixels. Four columns, three rows, three slices, IOP `1\0\0\0\1\0`, IPP of slice k `(0, 0, 10k)`, PixelSpacing `0.8\1.6` (adjacent row spacing 0.8, adjacent column spacing 1.6, PS3.3 Table C.7-10). Stored value of voxel (i,j,k) is `100k + 10j + i`. Frames built with `PixelSpacing::new(0.8, 1.6)`, through `group_volumes` and `Volume::construct`, as `crates/ocelli-volume/tests/construct.rs:48-66` builds frames. Expected volume `dims [4,3,3]`, `spacing [1.6, 0.8, 10.0]` (`lib.rs:1034-1037` orders it column, row, median gap). `voxel_world([2,1,1])` = `(1.6*2, 0.8*1, 10*1)` = `(3.2, 0.8, 10.0)`. `reslice(Axial { slice: 1.0 })` returns width 4, height 3, `column_mm` 1.6, `row_mm` 0.8 (`crates/ocelli-volume/src/ortho.rs:121-134`) and its pixel (column 2, row 1) holds 112. Cites PS3.3 C.7.6.2.1-1 | `crates/ocelli-volume/tests/`, new file |
| fixture | AC2 patient-space oblique sampling over the AC1 volume. `ObliquePlane { origin (0,0,0), row (1,0,0), column (0,0,1), columns 4, rows 3, column_mm 1.6, row_mm 10.0 }`. Output pixel (c,r) sits at `origin + c*1.6*row + r*10.0*column` = `(1.6c, 0, 10r)` (`crates/ocelli-volume/src/ortho.rs:15-20`). `reslice_oblique` inverts that point against the volume's own axes in `fill_oblique` (`ortho.rs:178-192`), giving index `(c, 0, r)`, so pixel (2,1) holds voxel (2,0,1) = 102. The transposed read, voxel (2,1,0), holds 12. Second plane: `origin (0.8, 0, 10)` puts pixel (0,0) at index `(0.5, 0, 1)`, whose trilinear value is `(100 + 101) / 2` = 100.5. Cites PS3.3 C.7.6.2.1-1 and the oblique equation in `ortho.rs:15-20` | same file |
| fixture | AC3 spacing from projected IPPs. The AC1 metadata carries SpacingBetweenSlices (0018,0088) = 5.0 while consecutive IPP projections are 10.0 apart. Expected `spacing[2]` = 10.0, the median gap (`lib.rs:988-996`, `lib.rs:1034-1037`), and `reslice(Coronal { row: 1.0 })` reports `row_mm` 10.0 (`ortho.rs:130-133`). Cites PS3.3 C.7.6.2 Table C.7-10 and `docs/lld/volumes.md:5-8`. The 5.0 is exercised where it can enter, through the worker-path test over real DICOM bytes (AC3), and the crate row is a regression row | same file, worker-path twin in the `crates/ocelli-wasm/src/volume.rs` test module |
| fixture | AC4 reversed arrival. The AC1 slices arrive in order k=2,1,0. Expected origin `(0.0, 0.0, 0.0)` (`lib.rs:1039-1042`), axial 0 pixel (column, row) holding `10*row + column` | same file |
| fixture | AC5 tilt. IPPs `(0,0,0)`, `(0.3,0,10)`, `(0.6,0,20)`, same IOP and PixelSpacing as AC1. `Volume::assemble` refuses `ShearedVolume` with cosine `10 / sqrt(10^2 + 0.3^2)` = approximately 0.99955 (`lib.rs:960-966`). `TiltedVolume::assemble` returns Ok with `lateral` `(0.3, 0.0, 0.0)` and `lateral_length()` 0.3 (`lib.rs:510-512, 526-528`). Cites `docs/lld/volumes.md:73-90` | `crates/ocelli-volume/tests/tilted.rs` or the new file |
| fixture | AC16's plane-only assembly path: the AC1 header records grouped through `group_planes` and assembled through `Volume::assemble_planes` give the same `dims` `[4,3,3]`, `spacing` `[1.6, 0.8, 10.0]`, origin `(0.0, 0.0, 0.0)` and `order` as `Volume::construct` over the same frames, a two-orientation input (the AC1 axial records plus one Fixture P coronal record) refuses `NotOneVolume` (`lib.rs:211`), a record set whose header-computed size is one byte over `budget_bytes` refuses `VolumeError::ResidencyExceeded { bytes, budget }`, and two records whose slopes disagree refuse the modality disagreement by name | `crates/ocelli-volume/tests/`, new file | A plane-only path that re-derives `prepare`'s ordering instead of reusing the generalised one, a budget check that only runs after decode, or a modality disagreement accepted because the records carry no slope | implementation, ocelli-volume |
| fixture | AC6 named planes. Fixture P: coronal acquisition, IOP `1\0\0\0\0\-1`, three slices with IPP `(0, 10k, 0)`, same PixelSpacing. The slice normal is row cross column, `(1,0,0) x (0,0,-1)` = `(0,1,0)`, so the IPP step lies along the normal and the positions are distinct. With IPP `(0, 0, 10k)` every slice would project to 0 on that normal and `Volume::assemble` would refuse `DuplicatePosition` (`lib.rs:951-952`). Voxel `(i,j,k)` sits at `(1.6i, 10k, -0.8j)` and holds `100k + 10j + i`, `spacing [1.6, 0.8, 10.0]`. Patient sagittal at i = 2: still axis 0, display row along the normal (`viewRight` `(0,1,0)`), display column along the column cosine (`-viewUp` `(0,0,-1)`), width 3, height 3, `column_mm` 10, `row_mm` 0.8, pixel (2,1) = voxel (2,1,2) = 212 at `(3.2, 20, -0.8)`. A volume-axis `OrthoPlane::Sagittal { column: 2 }` instead reads voxel (2,2,1) = 122, which rejects a volume-axis plane served under a patient name. Patient axial at j = 1: still axis 1, display row `(1,0,0)` on axis 0, display column `(0,1,0)` on axis 2, width 4, height 3, `column_mm` 1.6, `row_mm` 10, pixel (2,0) = voxel (2,1,0) = 12. "Acquired" at k = 1 reads voxel (2,0,1) = 102 at the same pixel. Cites PS3.3 C.7.6.2.1-1 | worker-path test in the `crates/ocelli-wasm/src/volume.rs` test module over staged DICOM bytes. The AC1 fixture's sagittal and coronal planes put superior (larger patient z) at the top |
| fixture | AC2's oblique constructor at 30 and 30 degrees. `oblique_plane` on the AC1 volume with base axial at k = 1: the first rotation turns axial `viewUp` `(0,-1,0)` about `viewRight` `(1,0,0)` by 30 degrees to `(0, -0.866025, -0.5)`, so the display column direction, the negated rotated `viewUp`, is `(0, 0.866025, 0.5)`, and the second rotation turns the display row `(1,0,0)` about that rotated `viewUp` by 30 degrees to `(0.866025, -0.25, 0.433013)`. Output spacing 0.8, half extents 6.6086 mm along the row and 5.6928 mm along the column, so 19 columns and 17 rows. Centre pixel (9,8) at the volume centre `(2.4, 0.8, 10.0)` value 111.5, pixel (10,8) at `(3.092820, 0.6, 10.346410)`, index `(1.933013, 0.75, 1.034641)`, value 112.8971, pixel (9,9) at `(2.4, 1.492820, 10.4)` value 124.1603. The stored value is linear in the index, `100k + 10j + i`, so the trilinear sample equals that expression exactly inside the volume. Cites `ortho.rs:15-20` and `mprCameraValues.js:3-7`. Wrong implementations rejected: the vertical axis read downward gives 110.9689 at pixel (10,8), degrees passed as radians give column `(0, 0.154251, -0.988032)`, a reversed first rotation gives column `(0, 0.866025, -0.5)`. The implementer verifies the table against a run, as exact geometry, not a tolerance | worker-path test in the `crates/ocelli-wasm/src/volume.rs` test module over `oblique_plane` |
| fixture | The background rule's ocelli-render fixture: a plane with out-of-volume corners draws display byte 0 at a corner through the tiers A and B presence mask, applied after the LUT, under a normal window and under an inverted window, and the present sample reads byte 170 under the normal window and byte 85 under the inverted one with the fixture's chain at slope 2 and intercept -1024, so a second transform application reads byte 0, driven through `set_voi` (`graph.rs:2734`), `show_ortho` (`graph.rs:4140-4158`) and `tick` (`graph.rs:4663`) in that order, so `pre_apply` reads the series pair (`graph.rs:3265-3268`) and not the identity pair `stack_pass()` records (`canvas.rs:346-347`), as `#[ignore]`d adapter tests run by `bin/ocelli.sh gate gpu` (`bin/ocelli.sh:651`), the pattern of `graph_voi.rs`'s rows (`graph_voi.rs:9-10`). One further row calls `show_ortho` before a pair-changing `set_voi` and asserts the viewport draws nothing until the next `show_ortho` (`graph.rs:2825-2834` marks the content stale, `graph.rs:4873-4879` and `viewport_is_stale` at `graph.rs:5101-5120` keep a stale viewport blank), so the stale rule is pinned rather than discovered. The mask change lands in `GRAPH_WGSL`'s `fs_main` and its group 1 layout (`graph.rs:681-863`, `fs_main` at `graph.rs:788`), the one stack fragment `tier_b_fragment_module` composes for both tiers (`graph.rs:895-896`) and every stack viewport draws, so a non-orthographic stack upload binds an all-present mask and the existing `gate gpu` suites are the regression for it. Tier C applies the background after `raster_into` from the raster's own source-to-device mapping with the same fixture values, and the default mode without the background still refuses `OrthoError::PlaneIncomplete` on an absent sample | `crates/ocelli-render` tests, new file | A stored sample substituted for an `Absent` sample, whose display byte changes on every window step and maps a low value to 255 under invert, a mask applied before the LUT, a copy-time substitution on tier C that ignores the raster's own mapping, or a mask binding that changes the bind group layout of the non-orthographic stack pipelines without the all-present bind. AC12's oversize case rides the same `gate gpu` fixture: an `OrthoImage` one texel wider than `max_texture_dimension_2d` returns `OrthoError::Upload(UploadError::ExtentUnavailable)`, with the previous texture and the upload count unchanged | implementation, ocelli-render |
| regression | Existing `ocelli-render` library regression, not F-203's code: tier refusals keep prior output: `present_plane` on tier C, `PlaneIncomplete` on an absent sample, `present_cpu_plane` on a linear raster | `crates/ocelli-render/tests/ortho.rs`, `tests/oblique.rs` and `tests/cpu_plane.rs`, updated mechanically: every existing `show_ortho`, `present_plane` and `present_cpu_plane` call passes `Background::Refuse` and every assertion stays unchanged, so `oblique.rs`'s refusal of an absent oblique sample still holds under `Refuse` |
| fixture | AC8 pointer readout. The probe computes the patient point of plane pixel `(c, r)` as `origin + c * column_mm * row + r * row_mm * column` (`ortho.rs:15-20`) and reads the volume there. On the AC1 volume the three planes meet at voxel (2,1,1), the cross-check: the axial plane at k = 1 has pixel (2,1) at `(3.2, 0.8, 10.0)` value 112, the sagittal plane at i = 2 has origin `voxel_world([2,0,2])` = `(3.2, 0, 20)`, display row `(0,1,0)`, display column `(0,0,-1)`, `column_mm` 0.8, `row_mm` 10.0, so pixel (1,1) is `(3.2, 0.8, 10.0)` value 112 and pixel (1,0) is `(3.2, 0.8, 20.0)` value 212, and the coronal plane at j = 1 has origin `voxel_world([0,1,2])` = `(0, 0.8, 20)`, display row `(1,0,0)`, display column `(0,0,-1)`, `column_mm` 1.6, `row_mm` 10.0, so pixel (2,1) is `(3.2, 0.8, 10.0)` value 112. The probe replies in modality values: with the fixture's `ModalityTransform` slope 2 and intercept -1024 the stored 112 replies `112 * 2 - 1024` = -800 and the stored 212 replies `212 * 2 - 1024` = -600. Wrong implementations rejected: the PixelSpacing swap reads `(1.6, 1.6, 10.0)` on the axial plane, a feet-up sagittal reads `(3.2, 0.8, 0.0)` and value 12 at pixel (1,0), a provider that reads the acquired slice instead of the volume reads the axial value at the plane's pixel, and a probe replying the stored number misses the transform or applies it twice | worker-path test in the `crates/ocelli-wasm/src/volume.rs` test module over `volume_probe` and browser rows in `mpr.mjs` |
| worker path | The facts reply's shape, the plane post-pass's own spacing facts (sagittal 0.8 and 10.0, coronal 1.6 and 10.0), edge letters from the plane's cosines with the expected values left A, right P, top H, bottom F on the sagittal facts and left R, right L, top H, bottom F on the coronal facts, the windowing fixture on the tier C raster bytes only: the `LutChain` applying the fixture's `ModalityTransform` slope 2 and intercept -1024 once through the `Presentation` on tier C, the host applying it never, the numeric window centre -823, width 4, LINEAR, PS3.3 C.11.2.1.2.1's `c' = c - 0.5` = -823.5 and `w' = w - 1` = 3, `y = ((x + 823.5)/3 + 0.5) * 255`, so at the AC2 fractional sample's modality value -823, `y` = 170.0 and the byte through `display_index` is 170, a floor to the stored 100 gives -824, `y` 85.0, byte 85, and a round to 101 gives -822, `y` 255.0, byte 255, the same window under LINEAR_EXACT, PS3.3 C.11.2.1.3.2's `y = ((x - c) / w + 0.5) * 255`, `y` = 127.5 and byte 128, the fixture plane's out-of-volume corners at background byte 0 under a normal and an inverted window on tier C, the present tier C sample at 170 normal and 85 inverted, the tiers A and B bytes asserted only by the ocelli-render `gate gpu` fixture row, the background choice the worker makes, `Background::Refuse` for every named plane and `Background::Mask` for an oblique, the plane's initial window taken from sorted slice 0's file window and its function when present, LINEAR when the element is absent, and from the automatic window under LINEAR_EXACT when not, with slices 0 and 2 carrying different window pairs per AC4's worker-path twin, the `window` message's tier C slot re-presenting its held plane with the byte changed and no reslice call, the tiers A and B uniform update without a re-reslice, and the file-window-index refusal, the `resize` message's table resize, the modality-disagreement refusal with one fixture whose two slices carry different slopes, the Modality LUT Sequence refusal by name, the refusal names including `ResidencyExceeded` refused from the plane-only records before any decode, the replacement of a restaged index and `DuplicatePosition`, the multiframe refusal, the worker's answer to an `OrthoError::Upload` refusal value, the status reply naming it, a refused ring event pushed and the cell's held plane unchanged, its adapter half riding AC12's `gate gpu` row, the residency budget pin test over the resident volumes, the stale-ticket refusal returning 0 and leaving the slot, generation discard for a cell switch and a series replace, the residency-id discard for a replaced volume, the per-viewport release reference count, the device-loss refusal and the pure `recovery_action` over `DeviceState` driven by a fabricated `DeviceLoss` (`gpu.rs:124-129`), one fabricated `Unknown` loss expecting `Rebuild` and one fabricated `Destroyed` loss expecting `Unavailable` through `caps::recovers_from` (`caps.rs:152-157`), plus the re-show list computed from the residency table alone, the host test asserting nothing the adapter-bound `recover` call does (`inject_loss` is `#[cfg(test)] pub(crate)` in ocelli-render, `gpu.rs:567-570`, unreachable from this module's tests), the ninth-cell capacity refusal, the probe's modality value and patient position per the pointer fixture row, residency reuse for a second construct of the same series key and per-viewport release on replace | `crates/ocelli-wasm/src/volume.rs` test module, new |
| browser | AC9, AC11, AC12, AC13, AC15, AC16, AC17, AC18, AC19, AC21, AC23, AC24 and the phase 1 refusal row AC25 inside the gate arm, the canonical viewer workflow over the same fixture values, including the per-cell preset, the tier rows, the resize aspect row and, under phase 2 and out of the gate arm until it lands, the remote observation and AC26 | `examples/folder-viewer/tests/browser/mpr.mjs`, new |
| size | The render record unchanged and the volume record written by its accept path, per AC9 and AC10 | the gate's size checks over `pkg` and `pkg-volume` |
| regression | AC20 suites | existing permanent suites |

## Parity surface covered

The Appendix B "Viewport types" row, `docs/hld/B-parity-surface.md:24`, the
ORTHOGRAPHIC entry. The reference pin is cornerstone3D 5.8.2, whose
`ViewportType.ORTHOGRAPHIC = "orthographic"` is
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/enums/ViewportType.d.ts:3`,
and whose current-slice extraction for volume viewports is
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/getCurrentVolumeViewportSlice.d.ts:2`.
This story establishes that an orthographic plane of a constructed volume
renders in the showcase viewer through the browser volume worker with
correct patient-space sampling, on the local route in phase 1 with the
remote route phase 2's claim, with the
named planes' display axes taken from `MPR_CAMERA_VALUES`
(`mprCameraValues.js:3-17`). A named plane's still axis is the volume axis
nearest the patient axis, so on a volume acquired off axis the named planes
are the nearest volume planes, departing from cornerstone's exact
patient-plane camera vectors by the acquisition's angular departure from
the axes (20 degrees on a volume acquired 20 degrees off axis). No
cornerstone pixel comparison is made in this
story: the acceptance inventory pins internal consistency against
hand-computed fixtures, which is not external parity against the reference.
It does not establish the PERSPECTIVE or VOLUME_3D entries, which are F-255.

## Deviations

none. D-07's tier C answer for MPR already exists as F-X004 and is declared
in the tier rows above. The GPU-route rewrite is the operator's scope
decision, recorded in the ruling section at the end of this plan, not a
deviation row.

## LLD impact

`docs/lld/viewport.md` gains the showcase consumer paragraph under its
orthographic planes section. `docs/lld/feature-availability.md` gains the
F-203 feature declaration row with its three tier states on the local
route in phase 1 and the remote wording owned by phase 2.
`docs/lld/cache.md` gains the worker's residency budget beside the other
budgets its external-consumer section records (`docs/lld/cache.md:182-187`),
and its budget paragraph states that an MPR series is held twice on the
local route, in the worker's linear memory and in the native held LRU
(rewrite ruling 4).
`docs/lld/benchmarks.md` gains the two new viewer subjects beside the folder
viewer list (`docs/lld/benchmarks.md:691-698`). `docs/lld/volumes.md` gains
the five new functions (`frame_plane`, `group_planes`,
`Volume::assemble_planes`, `named_plane`, `oblique_plane`) and the
`VolumeError::ResidencyExceeded` variant
beside its reslice section, with `prepare` generalised to read the plane and
the pixel description, while the `Volume` struct, `VolumeCandidate` and
`Volume::assemble` stay unchanged.

The rewrites of the LLD sentences F-203 makes false are part of this
impact: `docs/lld/volumes.md` around lines 226 to 228 ("adds no shader and
no second upload") and `docs/lld/viewport.md` around lines 281 to 283
(`PlaneIncomplete` stated unconditionally), 285 ("adds no pass variant")
and 291 to 292 ("does not add a second GPU upload"). The new text states
that the presence mask is applied after the LUT, is written in the same
upload, that a non-orthographic upload binds an all-present mask, and that
`PlaneIncomplete` holds only under `Background::Refuse` while
`Background::Mask` uploads the placeholder and draws byte 0 at absent texels. The tier C sentence at `docs/lld/volumes.md` around lines 232 to 233 ("An absent sample or a raster refusal writes nothing") is rewritten the same way, because mask mode applies the background after `raster_into`. The same sentence in `docs/lld/feature-availability.md` at line 36, the F-X004 row for `present_cpu_plane`, is rewritten with the same `Background::Refuse` and `Background::Mask` rule, and the F-X004 contract this plan reuses holds under `Background::Refuse`.

## User-facing documentation impact

`examples/folder-viewer/src/more.html`: the library snippet around lines 384 to 387 (the `present_plane` and `present_cpu_plane` calls and the absent-sample sentence, as the write set states), the F-203 row at line 166, the nav
mark at line 232 and the MPR section at lines 354-356 move from not-yet to
the actual state, naming local-route availability in phase 1 and the
remote route as phase 2, the refusal rules,
each per-frame tool as not yet available on MPR planes
(ruling for D5), and that an MPR series is held twice on the local route
(rewrite ruling 4). `examples/folder-viewer/src/use.html`: the tier C paragraph
at line 957 gains the MPR sentence the feature now justifies. `README.md`
only if its feature list names MPR, which is checked at implementation.

## Open questions

1. Settled, the remote route. The operator's GPU route ruling of
   2026-11-24 answers it: the showcase presents GPU render-graph features
   through browser WebGPU via `ocelli-wasm`'s existing canvas `RenderGraph`,
   and remote volumes follow the same path. The lead's pass 3 ruling puts
   the remote route in phase 2 of this plan, through a series retrieval into
   the same volume worker. A native route serving remote MPR from the
   bodies the page posts to `POST /dicweb/instance` was considered and is
   not taken, because it would reintroduce the native `/mpr` route the
   operator's ruling superseded.
2. Tier B's exact refusal boundary. Settled by the pass 3 tier ruling: the
   GPU holds only the one plane texture, the limit is the adapter's
   `max_texture_dimension_2d` through `Upload::from_extent`
   (`graph.rs:3159-3163`), an oversize plane refuses `OrthoError::Upload`
   by name (`UploadError::ExtentUnavailable`, `graph.rs:511-512`) and keeps
   the last plane, and residency per decision D11 is
   host-side under `VOLUME_RESIDENCY_BYTES`. Carried into Scope, the
   consumer map, AC12 and Boundary and tier.
3. The residency budget constant's value. Named in this plan
   (`VOLUME_RESIDENCY_BYTES`), chosen by the implementer from the largest
   corpus series it must hold, pinned by a test, reviewed with the code.
   The same disposition ruling 4 gave the native budget, which stands.
4. The bytes an MPR cell holds twice on the local route. While a cell is in
   MPR mode the series' bytes live in the worker's linear memory and, if
   the stack route still holds them, in the native held LRU as well. This
   plan keeps the native hold, because stack cells of the same series and
   the per-frame tools still need it, and accepts the duplication while any
   cell of the series is in MPR mode. If review wants the native hold
   released for a series whose every cell is in MPR mode, that is a
   follow-up story, not a change to this one.
5. Settled by rewrite ruling 5: the volume module carries an observable
   residency identity. Every `status`, `facts` and `probe` reply and every
   ring event carries the residency id of the volume it describes, in the
   worker's own 32-byte payload layout, and AC17 asserts a stale residency
   id is discarded. Carried into the message contract, the ring paragraph,
   the plane-reply ownership row and AC17.
6. Settled by ruling 2 and the pass 2 preset ruling: MPR is an orientation
   mode of each viewport cell, with the preset layout of one row by three
   columns, `data-columns` 3 and `data-rows` 1, asserted. Carried into the
   body.
7. Settled by ruling 3: oblique angles about the volume's own axes, one Rust
   constructor, two angles in degrees. Carried into Scope and the oblique
   fixture row.
8. Settled by ruling 4 and the pass 2 budget ruling, now applied to the
   worker: the residency budget is a named constant pinned by a test,
   over-budget refuses by name and keeps the last drawn plane. Carried into
   Scope, the state table, Ownership and AC16.
9. Settled by ruling 5: two bench subjects with runners are registered in
   `tools/bench/subjects.json` and measured in the end-of-sprint batch.
   Carried into Approach and Verification.

## Lead rulings on the open questions, 2026-11-23

Questions 2 to 5 are settled locally as routine design choices. Question 1
is a scope cut that other volume stories in this sprint share, so it is
held for one consolidated operator question once their drafts are in, and
the plan stays draft on that point alone.

2. **Mode and layout.** MPR is an orientation mode of each viewport cell:
   acquired, axial, sagittal, coronal or oblique, chosen per cell over the
   same volume. The page's existing layout picker already offers 1 by 1 up
   to 3 by 3 cells (`page.html:898` to `:908`, the help text at `:1265`).
   An MPR preset sets a 1 by 3 layout with the three orthogonal planes of
   the outlined cell's series. F-252 builds its cursor on these cells.
3. **Oblique control.** Angles about the volume's own axes, as proposed.
   Free rotation by dragging a crosshair is F-252's and F-283's, not this
   story's.
4. **Volume cache budget.** The route's `VolumeCache` budget is a named
   constant beside the route, with its value and the reason recorded in the
   source and pinned by a test. A volume over the budget refuses by name and
   keeps the last drawn plane. The value is chosen by the implementer from
   the largest corpus series it must hold, and is reviewed with the code.
5. **Bench subject.** Register one new subject for the first MPR plane of a
   series and one for a plane step, each with a runner, measured in the
   end-of-sprint batch by the operator's ruling of 2026-11-23 with no
   threshold, because a new axis needs its instrument before any claim.

## Lead rulings for design pass 1, 2026-11-23

`.claude/reviews/F-203-design-pass-1.md` found design gaps the fix round
closes. These rulings settle the choices it needs. Each is to be carried
into the body and the acceptance inventory, not left here alone.

- **Named planes (D2).** Axial, sagittal and coronal are patient-space
  planes, with view up and view right taken from cornerstone3D 5.8.2's
  `mprCameraValues.js`, cited by line. A plane is resolved against the
  volume's direction cosines in Rust, so a coronal acquisition shows its
  axial plane correctly. Superior is at the top of sagittal and coronal.
  No reference pixel comparison is claimed.
- **Readout and other consumers (D5).** In an MPR cell the value and the
  patient position under the pointer come from a Rust plane provider beside
  the new route, with a hand-computed position fixture. Measure, region,
  histogram, marks, display shutters, overlays and F-209 links refuse by name
  in an MPR cell, each with a test. The More row names each as not yet
  available on MPR planes.
- **Modality and window (D6).** Plane samples are windowed per sample
  through `LutChain` on the f32 value, with no rounding to a stored integer.
  A series whose slices disagree on rescale slope, intercept or type refuses
  by name before construction. The plane's initial window is the series'
  first-slice file window when present, otherwise the automatic window the
  stack route already uses. Each has a fixture.
- **Oblique (D7).** One Rust function builds the plane from two angles in
  degrees: a rotation about the base plane's horizontal axis, then about its
  rotated vertical axis, centred at the current plane centre, with the
  output spacing the smallest of the volume's three spacings. A 30 degree
  hand-computed fixture pins sign and order.
- **Plane presentation (D1).** A plane-specific Rust post-pass supplies the
  plane's width, height, spacing, edge letters from the plane's own cosines
  and no calibration from the acquired frame. Overlays and shutters are
  named not applied.
- **DICOM to frame conversion (D4).** The route's conversion from IPP, IOP,
  PixelSpacing and Frame of Reference to the volume input is designed in the
  plan, adds `ocelli-volume` to the viewer's dependencies in the write set,
  and is tested in a route test over real DICOM bytes with PixelSpacing
  `0.8\1.6`, an IPP gap of 10 and SpacingBetweenSlices 5.0.
- **Enhanced multi-frame (S4).** Refused by name in this story, with a test.
- **Cache key (S1).** Follow the `/series-window` precedent for ids,
  ownership, `/forget` and gone ids.

## Lead rulings for design pass 2, 2026-11-24

`.claude/reviews/F-203-design-pass-2.md` settles on these choices, each
carried into the body and the acceptance inventory. Where the review gives
hand-computed values that match the choice below, the fix round uses them
and re-derives each one in the plan's own fixture text.

- **Named planes (N-D1).** Axial, sagittal and coronal are built with
  `Volume::reslice` and an exact index flip, not through `reslice_oblique`.
  An acceptance row asserts that no named plane has an `Absent` sample.
- **Oblique (D7).** The rotation is centred at the volume centre. The base
  plane is the cell's current named plane, axial by default. The first
  rotation is about the base plane's horizontal axis, the second about its
  view up after the first rotation, right-handed, in degrees.
- **Modality LUT Sequence (N-D4).** Refused by name on a plane. The plane's
  byte rule is `display_index`, named, with a fractional-sample fixture.
- **Construction (N-D3).** Each volume is built once per key inside one
  round permit, the id set is re-checked before insert, the route keeps no
  decodes of its own, and the page reposts once on a 410, as the
  `/series-window` precedent does.
- **Repeated ids (N-S2).** A repeated id refuses by name. `DuplicatePosition`
  stays for two distinct ids holding the same position.
- **Budget (N-S3).** The volume budget is a config field, as `cache_bytes`
  is, with a test pinning its default.
- **Preset (N-S4).** One row by three columns, `data-columns` 3 and
  `data-rows` 1, asserted.
- **Back to the stack (N-S6).** Each cell has a stack mode, and switching
  mid-request discards the stale reply, with a state row and a test.
- **Window source (N-S7).** The first slice is sorted slice 0.

## Operator ruling on the GPU route, 2026-11-24, and the lead architecture

The operator ruled in the S49 second question round that the showcase
presents GPU render-graph features through browser WebGPU via
`ocelli-wasm`'s existing canvas `RenderGraph`, with new exports for the
volume passes, and that remote volumes follow the same path. The operator
accepted that this likely carries part of the volume stories to S50. This
SUPERSEDES the native `/mpr` route. Open question 1 is answered by it.

The lead architecture the rewrite follows:

1. **One new lazily loaded wasm module.** A `volume-worker` feature in
   `crates/ocelli-wasm/Cargo.toml`, in the pattern of `decode-worker` and
   `video-worker` described there, built by a new `bin/ocelli.sh` command
   into its own pack directory, loaded only when a cell enters an MPR mode,
   with its own size record through `scripts/pin_and_size_check.py`'s accept
   path in the shape of `ci/wasm-decode-size.json`. The render module, its
   dependency set and its budget are unchanged.
2. **One volume worker, one wasm instance** (decision D5). A new worker
   script beside `render-worker.js` and `decode-worker.js`. Each MPR cell
   transfers an OffscreenCanvas to it once, bound through the existing
   attach path in `crates/ocelli-wasm/src/canvas.rs`.
3. **Bytes in, never pixels out** (decisions D3 and D4). The page posts each
   instance's encoded bytes into the worker's linear memory through the bulk
   channel: on the local route the file bytes the page already reads before
   it posts `/file`, on the remote route the bodies it already fetched. The
   worker parses, decodes, and constructs the `Volume` with `ocelli-volume`,
   so slice spacing comes from projected IPPs and Pixel Spacing is applied as
   PS3.3 C.7.6.2.1.1 states, in Rust only. Readout, patient position and
   refusals return as events through the ring.
4. **Upload and draw.** The volume is uploaded through the `RenderGraph`'s
   existing upload path, bricked per decision D11 where the volume exceeds
   one texture, and each plane is drawn with `RenderGraph::show_ortho`
   (`crates/ocelli-render/src/graph.rs`, grep it). New exports in
   `ocelli-wasm` only (decision D2).
5. **Tiers.** A: full. B: full within the tier B 3D texture limit the
   adapter reports through `sampled_texture_limit`, otherwise bricked or
   refused by name, never quietly downsampled. C: the plane is drawn with
   F-X004's `present_cpu_plane` into the CPU canvas, so CPU MPR is full.
6. **What stays from the earlier rulings.** The patient-space named planes,
   the oblique construction, the Modality LUT Sequence refusal, the
   `display_index` byte rule, the per-sample `LutChain` windowing, repeated
   id refusal, the 1 by 3 preset, the per-cell stack mode with stale reply
   discard, the sorted slice 0 window source, the enhanced multi-frame
   refusal and the two bench subjects all stand, now inside the worker.
   Everything that named the native process falls: the `/mpr` route, the
   native `VolumeCache` and its config budget, the round permit, `/forget`
   and the 410 repost. The worker's own residency budget replaces them, a
   named constant pinned by a test, with an over-budget series refused by
   name.
7. **Scope.** F-203 delivers the volume worker module and orthographic and
   oblique MPR on both routes. The slab, fusion and segmentation passes are
   their own stories' exports on the same module.

## Lead rulings on the rewrite's open questions, 2026-11-24

2. **Tier B boundary.** Bricks first, per decision D11. A volume refuses by
   name on tier B only where the brick path cannot serve it, at the limit
   `graph.rs` states, cited by line.
3. **Residency constant.** Chosen by the implementer from the largest corpus
   series the worker must hold, recorded with its reason beside the constant
   and pinned by a test.
4. **Double-held bytes on the local route.** Accepted. The page reads a
   series' files into the worker only when a cell enters an MPR mode, the
   native held cache is unchanged, and the More row and the LLD state that
   an MPR series is held twice on the local route.
5. **Residency id.** Yes. Every worker event carries the residency id of the
   volume it describes, so a reply for a replaced or switched cell is
   discarded, and AC17 asserts it.

## Lead rulings for design pass 3, 2026-11-24

`.claude/reviews/F-203-design-pass-3.md` reviewed the rewritten worker
architecture. Its geometry fixtures all recompute. These rulings settle the
plumbing choices, each carried into the body and the acceptance inventory.

- **Phases (D8).** Phase 1 is the local route: the page reads a series'
  files and posts them to the volume worker. Phase 2 is the remote route: a
  series retrieval that fetches every instance of the series, bounded by the
  residency budget, through the existing DICOMweb provider, with the
  multipart boundary or response kind passed to the staging export. Both
  phases are in this plan with their own acceptance rows. Phase 2 may carry
  to S50, as the operator anticipated, and its rows stay open evidence then.
- **Absent samples (D1).** An oblique plane's grid stays the projected
  bounding box. An `Absent` sample draws as a named background, display
  byte 0, on every tier, through an explicit background mode the present
  functions gain, with a fixture. `PlaneIncomplete` stays the refusal for a
  named plane, which never has an `Absent` sample. AC16 gains it.
- **Tier A and B upload (D2).** The worker reslices in Rust on the host and
  uploads one 2D plane through `show_ortho`. The limit is the adapter's
  `max_texture_dimension_2d` through `Upload::from_extent`, an oversize
  plane refuses by name, and residency per decision D11 is host-side.
- **Tier C (D3).** A per-viewport CPU canvas table in the worker's module,
  publishing `present_cpu_plane`'s output, not the session's committed frame.
- **Canvas (D4).** Each cell gets a dedicated MPR canvas element, created on
  first entry to an MPR mode and kept across leaving and re-entering it.
- **Trap and device loss (D5, D6).** A trap respawns the worker, replaces the
  cell canvases, re-stages and bumps every generation. A device loss shows a
  named refusal that keeps the last plane, then recovers per the existing
  recovery policy and re-shows from the host volume. Each has a test.
- **Residency (D7, D13, D15).** Residency is reference-counted per viewport
  and released per viewport. Every reply and event carries the residency id
  in a defined volume payload layout. The size check runs from the parsed
  headers before any decode, and slices decode one at a time.
- **Bulk (D9, S1).** Staging takes a bulk ticket in `configure_stack`'s shape,
  with a release export for the error path. Export parameters are `u32`.
- **Cells (S2).** A ninth MPR cell refuses by name.
- **Licence (S3).** `stage.mjs` does not ship the volume module, so the
  shipped licence closure does not walk it. The plan states this, and a new
  shipping decision would add it.
- **Tier A evidence (S4).** AC11 is open evidence when the resolved tier on
  the run is not A.

## Lead rulings for design pass 4, 2026-11-24

From `.claude/reviews/F-203-design-pass-4.md`, carried into the body, the
write set and the acceptance inventory.

- **Absent samples (D1).** Tiers A and B carry a presence mask beside the
  plane texture, applied after the LUT, so an absent sample draws display
  byte 0 under any window and under invert. This is a change to
  `crates/ocelli-render` (`ortho.rs` and the plane shader in `graph.rs`),
  in the write set, with an ocelli-render fixture under a normal and an
  inverted window. Tier C applies the same rule after `raster_into`, with
  the same fixture values.
- **Modality (N-D1).** The worker applies the series' `ModalityTransform`
  once on the host before `show_ortho` and in the probe. The AC7 and AC8
  fixtures use a non-identity transform, slope 2 and intercept -1024.
- **Device loss (D6).** A host test drives a pure recovery-policy function.
  The real-device path is open evidence.
- **Header-only grouping (D15).** A new named `ocelli-volume` function
  groups and size-checks from each instance's plane and pixel description
  before any decode, with `lib.rs` in the write set. Slices then decode one
  at a time.
- **Phases (N-D6).** Every claim that says "both routes" is split by phase.
  The phase 2 browser section stays out of the gate arm until phase 2
  lands, and `dicomweb-viewer.ts` is in phase 2's write set.
- **The rest.** D2, D12, N-D2 to N-D5, N-D7, N-S1 to N-S4 and the nitpicks
  take the fixes the review states.

## Lead rulings for design pass 5, 2026-11-24

From `.claude/reviews/F-203-design-pass-5.md`, carried into the body and the
acceptance inventory. This supersedes the pass 4 modality ruling.

- **Modality, one owner (N-D1).** The `LutChain` the worker builds owns the
  series' `ModalityTransform` on every tier. On tiers A and B it reaches the
  graph through `set_voi`, and the `StoredRoute::PreApplied` upload applies
  it once (`graph.rs`, `upload_stored`). On tier C the `Presentation` carries
  the same chain. The host never applies the transform itself. Tiers A and B
  assert byte 170 at slope 2 and intercept -1024 in a `gate gpu` test, and
  tier C asserts the same byte in a host test.
- **VOI LUT Function (P5-D1).** The `window` message and `volume_window`
  carry the function. The initial function follows the stack route exactly:
  the file's (0028,1056) function, LINEAR when the tag is absent, and
  LINEAR_EXACT for the automatic window, citing `preview.rs`. A LINEAR_EXACT
  row is added at centre -823 and width 4, where x = -823 gives byte 128
  against 170 under LINEAR.
- **GPU assertions (P5-D2, P5-S1).** The tier A and B mask and window bytes
  are `gate gpu` tests in `ocelli-render`, and the host test covers tier C
  only. The mask change lands in the shared stack fragment shader, non-ortho
  uploads carry an all-present mask, and the existing `gate gpu` suites are
  the regression.
- **The rest.** R-D6, R-D15, N-D6, P5-S2 and P5-S3 take the fixes the review
  states.

## Lead rulings for design pass 6, 2026-11-24

From `.claude/reviews/F-203-design-pass-6.md`, carried into the body and the
acceptance inventory: `set_voi` with the series chain precedes the first
`show_ortho` and the first one after a series replace, with a row pinning the
stale rule. The oversize-plane refusal is a `gate gpu` adapter test in
`ocelli-render`. `show_ortho` gains a named background parameter, refuse for
a named plane and mask for an oblique, with the placeholder value at absent
texels and the mask upload named. The worker keeps its own capacity guard of
eight cells on every tier.

## Lead ruling on the named plane's still index, 2026-11-24

Slice A's review (S3) found that `named_plane(volume, name)` has no still
index, while the state table, AC16's out-of-range refusal and the
`viewer.mpr_plane_step` subject all step through a named plane's slices.
`named_plane` takes the still index along its resolved axis,
`named_plane(volume, name, index)`, and refuses an index outside the axis by
name. `oblique_plane` takes no index: stepping an oblique plane is not in
this story, and its rotation stays centred at the volume centre.

## Lead rulings after slice C2a review pass 2, 2026-11-25

- **Eviction never takes a volume another viewport is drawing.** The
  ownership rows disagreed: the series-replace rows (the state table's
  "cell 1's series replaced" row) keep cells 2 and 3 on their residency, and
  AC17 names that eviction a failure, while the pressure row has the evicted
  cell re-stage. Review pass 2 measured the pressure row's reading looping:
  two CT series of about 157 MB each beside each other exceed
  `VOLUME_RESIDENCY_BYTES`, and each re-stage evicts the other volume again.
  So a construct that needs room evicts, least recently used first, only
  residencies that no viewport holds or that only the constructing viewport
  holds. When that frees too little, the construct refuses
  `ResidencyExceeded` by name, lands the refused event, keeps the cell's last
  plane, and evicts nothing. The pressure row's re-stage applies to a cell
  whose own volume was evicted under that rule, which is a volume no other
  cell was drawing.
- **AC16's repeated-instance-index refusal is retired.** The ownership row
  for staged instance bytes makes a later stage of the same index replace the
  slot, so no repeated-index refusal exists to test. AC16's list and the
  scope sentences that named it read as replacement instead.
- **The residency budget bounds resident volumes, not the peak.** Eviction
  runs after the new volume decodes, so the worker's peak can reach about
  twice `VOLUME_RESIDENCY_BYTES` during one construct. The constant's doc
  says so, and no sentence claims a peak equal to the budget.

## Lead rulings after slice C2b review pass 1, 2026-11-26

- **The volume surface gains four exports.** `volume_facts(viewport)` copies
  the plane's facts reply out as a fixed record, the message contract's
  `facts` reply in the export list's shape. `attachVolumeCanvas`,
  `resizeVolumeCanvas` and `volumeRecover` are the wasm32 submodule's canvas
  bind, resize and recovery entry points. `VOLUME_EXPORTS` declares all four.
- **A probe refusal lands no ring event but is named in its reply.** A
  pointer's batched moves would flood the 256-event ring, so a refused probe
  does not put an event on it. It answers in the probe's own record instead,
  carrying the refusal's code, its name and the residency id, so the page
  can tell an absent sample from a stale residency. The plan's sentence that
  every refusal lands a ring event reads "every refusal except a probe's".
- **The volume route's automatic window reads the padding range.** Pixel
  Padding Value and Pixel Padding Range Limit, PS3.3 C.7.5.1.1.2, feed the
  automatic-window pool exactly as the local and remote routes feed theirs,
  through the remote route's padding reader shared with the volume module,
  so a padded series windows identically in MPR and in its stack view.

## Lead rulings after slice C2b review pass 2, 2026-11-26

- **S3, the sample set.** The MPR automatic window and the stack route's
  automatic window sample the same slices, so the two windows are equal by
  construction rather than by a fixture that avoids the question. The page
  orders a series by Instance Number, then file name, then frame, and that
  order is the stack order. Each slice staged into the volume route carries
  its position in that stack order, and the volume route chooses its sample
  slices with the stack route's own selection rule over those positions, not
  over its spatial order along the slice normal. The selection rule exists
  once: the volume route calls the function the stack route uses, moved to a
  crate both reach if it is not already in one. The page half of carrying the
  position is slice D's, and this slice takes it as a staging argument. The
  test is a series of more than 16 slices whose stack order is the reverse
  of its spatial order, where the two routes' sample sets and windows are
  asserted equal, and a second series whose stack order is a non-monotonic
  permutation of the spatial order.
- **D1 and D2, the GPU rows.** Rows register as stored textures, the recovery
  rebinds through `rebind_stored`, and a surface is configured before it is
  bound on every path that binds one, including a GPU cell that has no
  plane yet. Follow each call's documented contract in `ocelli-render`
  rather than the order the tests happen to exercise.
- **S1, the presented event.** A presented event is pushed only when the
  tick reports that a frame was drawn. A lost device or an undrawn tick
  pushes nothing, or pushes the refusal the tick returned.

## Lead rulings after slice C2b review pass 3, 2026-11-26

- **S4, a GPU row with no plane.** A bound row that holds no plane is never
  drawn through the LUT pass, so it never paints the neutral window over a
  zero texture. Its target is left untouched, so the cell shows the
  page's black cell background (`.cell` in page.html), until a plane is
  stored. Corrected after slice C2b review pass 5: no clear runs for that
  cell, so the earlier words "the render graph's black clear" were wrong
  about the mechanism and right about what the reader sees. That
  holds after register, after `rebind_stored` and after recovery. The test
  is the host-reachable decision that a plane-less row is not scheduled for
  the LUT pass, plus the GPU row reading black where a plane-less cell is.
- **S1, the ignored GPU rows.** The three ignored ocelli-wasm volume rows
  run in `bin/ocelli.sh gate gpu` beside ocelli-render's rows, with the
  same `--ignored --test-threads=1` shape that gate already uses. This adds
  coverage to the gate and removes none, and `python3
  scripts/guard_census.py` and the runbook record it.
- **D1, the shared attach path.** The volume registration is reachable only
  from the volume build. The render worker's stack path keeps plain
  `register`, and the default, video and mpeg2 modules compile for wasm32
  exactly as they did at the sprint tip.

## Lead rulings after slice D review pass 1, 2026-11-27

- **D8, the still index.** A named plane's still index runs over that
  plane's own axis, `0..` the volume's extent along the resolved axis, the
  2026-11-24 ruling on `named_plane`. It is never the stack index and never
  wrapped by the slice count. Entering a named plane starts at the centre
  index of its axis, `floor(extent / 2)`. The acquired plane is the one
  exception: it starts at the volume slice that holds the cell's current
  stack image, found through the staged stack positions, because the
  acquired axis is the slice order and the reader expects to stay on the
  image they were looking at. The page learns each axis's extent from the
  construct reply, not by computing it.
- **D9, the window a reader sees.** The worker's facts reply carries the
  window it applied to the plane, centre, width and function. The page
  holds that as the MPR cell's shown window, so the corner text, the
  highlighted window-list row and the start of a W/L drag all read the
  window actually drawn. The automatic window still rules the plane at
  entry, AC7 and cornerstone3D 5.8.2 as this plan describes it. A reader's
  window change sends `window` and the next facts reply confirms it.
- **S2, the message contract.** The code conforms to this plan's message
  contract section, its field names, its reply kinds and its fields on
  every kind, including `generation` and `viewport` on `bytes`, and the
  file window index refused by its own name. Where the plan's contract
  cannot work, stop and report it rather than departing silently.
- **S3, the ring.** The ring is drained once per animation frame, decision
  D4, in the same frame callback that flushes the batched requests, never
  after each message and never on a timer.
- **S4, the trap respawn.** After a volume worker trap the page respawns
  the worker on the next user action that needs it, the remote pair's
  precedent, never immediately and never in a loop. Every MPR cell,
  hidden or shown, learns of the trap and shows its named refusal.
- **S6, window presets.** A window preset works on an MPR cell exactly as
  on a stack cell, because a preset is a window and the volume worker
  takes a window. Only the file window index refuses, because a plane has
  no file window.
- **N1, video entries.** Stack positions are dense over the images that
  are staged. An image the volume route cannot stage, such as a video
  entry, is left out before positions are numbered, so construct never
  sees a gap.

## Lead rulings after slice D review pass 2, 2026-11-27

- **The browser suite moves into slice D.** Two fix rounds passed every
  gate while the reviewer found the defects only by driving the release
  viewer, because no gate exercises MPR. So `mpr.mjs`, Approach step 7,
  is written now, in slice D, and joins the viewer-browser arm now. Each
  slice D defect gets a browser row that reproduces it red before the fix.
  The fixtures are built in the test, in the shape the other browser
  suites build theirs, never corpus data in git. The remote section of
  step 7 stays under phase 2. Bench subjects and the LLD stay in slice E.
- **Tiers A and B are exercised.** With WebGPU enabled the reviewer's
  canvas bind gave no answer within 20 seconds. `mpr.mjs` runs one row
  with WebGPU enabled on this host, the way `gate gpu` resolves an
  adapter, and asserts a drawn plane, so a bind that never answers on
  tiers A and B is a red row and not an untested tier. A bind that cannot
  complete refuses by its own name, never as `decode`.
- **Series replace in an MPR cell.** Replacing the series leaves the new
  series' remembered stack position as the reader last left it, and the
  acquired plane opens on the volume slice that holds the new series'
  current image, found through its staged stack positions, the D8 ruling
  applied to the new series. The volume's slices are in spatial order, so
  the acquired index is always mapped from the stack position to the
  spatial slice, never sent as the stack position.
- **The trap.** Any MPR action after a trap, a plane change included,
  respawns the worker, and the trap's fault text clears on every cell
  whose plane is drawn again.
- **The three contract departures.** The `events` reply kind stands,
  because it is how the drained ring reaches the page once per frame, and
  the plan's contract gains it. `extents` crosses as a plain array of
  three numbers, the contract's shape. The `file-window-index` refusal
  carries its own nonzero code in the refusal table, never 0.

## Lead rulings after slice D review pass 3, 2026-11-28

- **The consumed adapter, fixed in ocelli-render.** Review pass 3 found the
  cause of tiers A and B never binding: `resolve_adapter`
  (`crates/ocelli-render/src/probe.rs`) keeps the winning adapter after
  `measure_candidates` has already opened and dropped a probe device on it,
  and `ResolvedAdapter::open` then asks that adapter for a second device.
  The pinned wgpu 30.0.1 documents that an adapter creates one device
  (`src/api/adapter.rs:44-47`), and the browser's WebGPU enforces it.
  `GpuContext::recover` reuses the same adapter, so recovery fails the same
  way. The fix is in `ocelli-render`, the only crate that may create a
  device: on wasm32 `ResolvedAdapter::open` requests a fresh adapter from
  the instance it kept, with the options the enumeration used, refuses by
  its own name unless the fresh adapter's facts match the resolved
  candidate, so the tier never changes silently, and opens the device on
  the fresh adapter. Native behaviour is unchanged. `recover` goes through
  the same path.
- **One detection per worker.** `canvas::resolved_tier` reuses the adapter
  the worker already resolved rather than running a second detection.
- **The detection's busy wait** of about 5 s per timed run, from `run`
  spinning on `device.poll`, is filed as its own story and is not this
  slice.
- **The tier row asserts a drawn plane.** With WebGPU enabled on this host
  the row asserts the bind answers a GPU tier, the facts arrive and the
  plane's pixels match the hand-computed values, fitted to the cell. A
  refusal is a red row. A host with no adapter still ends on tier C and
  says so.

## Lead rulings after slice D review pass 4, 2026-11-28

- **D3, the volume export list.** `VOLUME_EXPORTS` declares the three volume
  exports this slice added, `volume_extents`, `volume_residency` and
  `volume_refusal_code`, under the volume surface, and F-247's
  `accept_presentation_mask` under the session surface render-worker
  implies, beside its siblings. The volume size record is written once with
  `--accept-volume` at F-203's integration and never before.
- **S2, the facts match.** On browser WebGPU, wgpu 30.0.1 reports vendor and
  device as 0, so a match on those fields says little. The fresh adapter
  matches the resolved candidate on its whole `AdapterFacts` and also on its
  full limits and features, and the doc says exactly what is compared.
- **S1, the tier C branch.** The tier row chooses its tier C expectation by
  whether the worker resolved an adapter, not by whether `navigator.gpu`
  exists in the page.

## Lead rulings after slice D review pass 6

- **D1.** A typed angle commits. `typingTarget` admits `type="number"` inputs beside text and search, so a key typed into an angle input reaches the input and never the page shortcuts. The browser row types an angle with keyboard key events, not `fill`, then asserts that a new plane is drawn, that the window row, the still index, the zoom and the marks are unchanged, and that it goes red with `typingTarget` restored.
- **S1.** Each canvas-table rejection carries its own code and fixed name. Only ExtentUnavailable is `oversize-surface`. A busy table, an absent surface, tier C with no device, and a SurfaceError are each named for what they are. The Rust map test asserts each mapping on its own, and the JS vocabulary row lists every name.
- **S2.** The angle row reads the redrawn bitmap and asserts that it changed, beside the facts.
- **N1.** The tier C branch requires the worker's instrumentation marker, so an uninstrumented worker is red rather than read as an adapter that answered null.

## Lead rulings after slice D review pass 7

- **D1.** The angle row draws and selects a mark before it focuses the angle field, then types Backspace, Delete, a leading `-` and one ArrowUp as well as the digits, so each of its unchanged checks watches a key that would reach a shortcut. Restoring the old `typingTarget` turns each check red on its own.
- **D2.** The worker's draw tick reports the plane it drew, and the angle row asserts that the report names the committed angle. A resize redraws only the held plane and reports that plane, so a skipped `show_ortho` or a skipped tick goes red. The fingerprint check stays beside it.
- **S1.** The comments in `canvas_rejection.rs` and `lib.rs` say that the host pins the name map only, and that which variant each canvas-table site builds compiles for wasm32 alone and is watched by the browser rows.
- **N1.** Enter commits the angle and returns focus to the cell, so the arrows step slices again.
- **N2.** In an MPR cell, Backspace and Delete delete nothing the cell does not draw.

## Lead rulings after slice D review pass 8

- **D1, re-ruled.** The ruling after pass 7 combined with N2 made the angle row's unchanged checks unable to fail on an MPR cell. The row instead proves that each key reached the field and that no shortcut ran, by what each key does to the field and by the shortcut's own observable. Backspace and Delete edit the field's value and the N2 status line never appears. A leading `-` lands in the field, and no window message goes out. ArrowUp steps the field's value, and no plane message goes out before the commit. The unchanged checks that cannot fail on an MPR cell are removed, and the comments name only what each assertion watches.
- **D2.** The draw report is derived from what the graph uploaded, not from the request. `show_ortho` returns the plane it uploaded, and the tick reports that value, so skipping `show_ortho` with the tick kept leaves no report, or a report naming the old plane, and the row goes red. The comments say exactly that.
- **S1.** Every draw pushes a presented event. A draw with no matching record reports itself as unmatched, and the page's readout re-ask runs on that event too, so a draw path that forgets its record is reported, not silent.
- **N1.** The row compares the reported angles as `f32`, with `Math.fround` on the message's angle.

## Lead rulings after slice D review pass 9

- **D1.** The draw report reads the graph's state, never the request. `show_ortho` takes the plane's identity and the graph stores it with the texture it uploads. After the tick, the worker reads that identity back through a graph accessor and reports it. `OrthoUploaded` cannot be built outside the graph. The host test drives the real upload path. The comments say only what the code now does.
- **S1.** The push decision is one function that returns the event for every draw, matched or not, and a host test over it goes red when an unmatched draw pushes nothing.
- **S2.** The angle row asserts that the mark is still selected in the MPR mode before it presses the delete keys.

## Lead rulings after slice D review pass 10

- **D1.** The plane stamp lives in `CellPlane` beside the image it names, and every GPU redraw, the recovery, resize and window redraws among them, reports the graph's `held_plane` rather than `cell.drawn`. A reshow draws and reports the same plane.
- **D2.** `held_plane` is cleared wherever `stored_uploaded` is cleared, `install_recovered` and `rebind_stored` among them, so the accessor never names a plane the texture does not hold. A host test recovers the graph and asserts the accessor names nothing until the next upload.
- **S1.** `report_drawn` builds and pushes the event in one function and returns nothing the caller could filter. Gating the caller's single call goes red in a host test.

## Lead rulings after slice D review pass 11

- **S1.** A host test calls `rebind_stored` through `rebind_volume_row` on a live graph after an upload, with no `install_recovered`, and asserts the graph's held plane is cleared, so removing the rebind clear goes red.
- **S2.** The oblique angle row, after its committed angle, resizes the page and commits a window preset, and after each reads the plane report against the committed plane, not the last presented event, so a planeless resize or window redraw on the GPU tier goes red. The pass 10 limit sentences that said these arms cannot be reached are removed.
## Lead amendment to Approach step 8 after slice E review pass 1, 2026-11-28

Step 8 named a workload that can never produce a figure and events that do
not match the route. Review pass 1 measured both: the 1,693-file series
`viewer.open` uses carries no position, orientation, spacing or Frame of
Reference UID, so `frame_plane` refuses it, and at 887,619,584 bytes it is
far over `VOLUME_RESIDENCY_BYTES`. And the volume module loads at the stage
bind before construct, while the construct reply is a status, not facts.
Step 8 now reads as follows, replacing its workload, events, dimensions and
validity, with everything else it states unchanged.

- **Workload.** A synthetic CT series generated by the subject's own runner
  with full geometry, Image Position, Image Orientation, Pixel Spacing and
  one Frame of Reference UID, sized well inside `VOLUME_RESIDENCY_BYTES`,
  the series named in the subject's notes with its extent and its bytes,
  measured. No corpus data in git.
- **`viewer.mpr_first_plane`.** Start: the page enters an MPR mode on a
  cell, the moment it posts the volume worker's first `stage`, so the lazy
  module load is inside the span. End: the page consumes the first `facts`
  reply for that cell's plane.
- **`viewer.mpr_plane_step`.** Start: the page posts one `plane` message for
  a one-index step. End: the page consumes the matching `facts` reply. One
  step per sample, with the step issued only after the previous reply, so
  animation-frame coalescing never folds two steps into one sample.
- **Dimensions.** `["host", "profile", "series", "tier"]`, because the plane
  answer differs per tier.
- **Sample validity.** A sample is valid only when its end is the matching
  `facts` reply on the tier the row names. A refusal status, a reply
  discarded as stale and a tier other than the row's each invalidate the
  sample, and the runner counts them.
- **Runners.** Both runners land in this story while it is in progress, as
  `scripts/bench_check.py` allows, and no figure is recorded until the
  end-of-sprint batch.

## Lead rulings after slice E review pass 2

- **D1, the tier.** A run measures the tier it resolves and claims no other. The runner records the single resolved tier as `tier` in each sample's `detail` and in `instrument`, in the shape `tools/bench/src/browser_session.mjs` uses. A sample whose tier differs from the run's first sample is invalid and counted, never kept. The subjects' notes and `docs/lld/benchmarks.md` say that a headless run resolves tier C and fills only that row, and that the A and B rows are filled only by a run on a host that resolves them. No sentence claims a tier the runner does not observe.
- **D2, the budget.** The workload module refuses a series whose bytes exceed the residency budget before it writes a file, with a named error, and a unit row proves it. The guard entry then states a refusal that exists.
- **S1.** The page hooks record a discarded stale reply and a refusal as they arrive, and a live run counts them and ends that sample at once rather than waiting for the timeout.
- **S2.** `withRun` creates the series and starts the viewer inside its `try`, and its `finally` removes the series and stops the viewer on every path.
- **S3.** The hook test drives the installed hook against a stub viewport whose facts change and whose facts stay, and asserts each outcome, so inverting the comparison goes red.
- **S4.** The test reads the residency budget from `crates/ocelli-volume/src/volume.rs` rather than restating the number.
- **S5** closes when slice D merges into this branch.

## Lead rulings after slice E review pass 3

- **Correction to the pass 2 ruling S4.** The residency budget lives in `crates/ocelli-wasm/src/volume.rs`, not `crates/ocelli-volume/src/volume.rs`. The test already reads the right file.
- **D1.** Each early end's message is built by a pure function that names the cause, refusal or stale reply, with its count, including the events of a window that never closed and a refusal whose id is not the post's. Unit rows drive each shape, a refusal and a stale discard for the first plane and for a step, and assert the message and the count.
- **D2.** `ensureMprWorkload` runs inside `withRun`'s `try`, and it removes its own partial directory when any write fails. A unit row injects a failing write part way and asserts no directory is left.
- **S1.** A unit row drives `ensureMprWorkload` itself over the budget and asserts it refuses before any file is written, so deleting its budget call goes red.
- **N1.** `tierMismatches` is either read where the samples are judged or not returned. **N2.** A row at exactly the budget is accepted, matching the worker's `>`.

## Lead rulings after slice E review pass 4

- **D1 and D2.** A step's early end names the event that ended its wait. `takeStep` passes that event to `stepFailureOf`, which states its cause, refusal or stale reply, and counts it, wherever it falls against the windows. `stepSamplesOf` counts a stale reply outside a window as it already counts a refusal there. The fallback reason is kept only for a wait that ended on no event. The step rows assert the reason as well as the counts, for a stale reply in an open window, a refusal with another id, a stale reply before the plane post, and a refusal after a completed step.
- **S1.** The `withRun` row keeps its source-order check, with a comment saying that ESM imports cannot be stubbed and that the order is proven by reading the source and by the self tests, not by running the failure path.
- **N1.** The partial-directory row removes its directory in a `finally`. **N2.** `volumeBytes` reports the bytes actually written.

## Lead rulings after slice E review pass 5

- **D1.** The recorded plane-step run sums the per-page audited counts, never a `counts` field the step samples do not carry. The recorded runs' detail builders are pure functions with unit rows over valid samples of each subject, so a recorded run that would throw goes red without the batch. The guard limit says the recorded runs' browser half is reached only by the batch.
- **S1.** A row drives `takeStep` against a stub page that runs the wait callbacks over a stand-in window, so deleting the ending event's hand-off goes red. The guard limit then states what that row proves.
- **N1.** The fallback reason says that the wait ended on no event, which is the only case that reaches it.

## S50 implementation design for the remaining remote acceptance

AC15 and AC26 resume from the integrated local MPR worker. The remote source
ruling in Open question 1 still applies. The browser controller currently
refuses a remote-owned cell in `volumeEntryRefusal`, and `volumeStageSeries`
reads only local `File` references. Conversely, `DicomwebProvider` has
`fetchSelectedInstance`, which starts a new intent for each invocation, and
`takeStagedInstance`, which transfers a single admitted buffer to the decode
worker. Calling that public single-instance method in a loop would abort
siblings and invalidate ownership. Its existing callers keep their behavior.

### Remote identity, byte ownership and lifetime

Retain the validated, de-duplicated instance inventory returned by the
production `searchInstances` path, keyed to the configured source lifetime,
study and series. The provider's request nonce expires on each intent and
is not a configured source lifetime. Keep independently cancellable source
and series admissions under a scheduled shared upstream cap. In F-203 the
page has its existing single committed remote display. Publish the MPR owner
against that explicit target so F-257's later current and prior owners do
not share or replace one another's commit or abort controller. The existing
Display action retains one encoded snapshot of the selected multipart body
before its current transfer detaches the buffer. It is bounded by the existing 32 MiB instance cap. The snapshot is
owned by that displayed source lifetime and its identity, and expires on
source replacement, Show local or disposal. Entering MPR stages a transferable
copy of that exact snapshot, allowing a retry without a second WADO request.
Only one retained selected snapshot is needed for the existing remote owner.
Record its cost separately from decoded volume residency.

Extend the existing provider with a single series-slice collection operation.
One series intent validates the source and full instance identity before
starting. Run up to the provider's existing two concurrent upstream
operations, stage each completed response before admitting another one, and
skip the already held selected instance. Reuse DicomwebClient's bounded
multipart receive and pass the original boundary. The new consumer uses
the volume worker's normal parse and construct, without posting each volume
slice to the native instance endpoint. Pass the expected Study, Series and SOP
Instance UID with each remote staged slice. Before geometry or decode work,
validate the parsed object's complete expected identity using the same
`requested_instance_identity` provider used by remote stack admission.
Paginate the captured instance inventory with bounded limit and offset
until a terminal empty page. Reject a repeated page, inconsistent parent
identity, a result truncated by the configured inventory cap, or a missing
selected UID as an incomplete series. Carry the selected UID into the
acquired slice mapping. Use lexically sorted SOP Instance UID as the stable
remote source-order input for acquired selection and pooled-window sampling.
Server page or WADO completion order never defines that input. The worker
derives the distinct patient order from image planes.

Put operation completion, cancellation and aggregate accounting under the
source and series generation held by the stage cohort. Reuse `volumeStageWaiters`
for cells waiting on the same residency. Separate stage-cohort identity from
canvas and viewport generation in the worker messages. A transfer requires a
current cohort and at least one live recipient. A visible reply requires that
cohort and its recipient cell generation. Bound staged encoded bytes as well
as active upstream requests. Stop admitting new traffic on failure, cap
refusal or the last waiter's cancellation. Add an idempotent worker discard
message and WASM entry point for just the matching remote staged cohort.
The current bulk release frees only the outstanding ticket, and residency
release operates after construct. Pending-stage discard touches neither and
preserves the existing local construct-refusal retry contract. A retry uses a
new cohort key, and a still-live waiter can finish when the initiating cell
leaves. A construct success already holds a residency before the reply
reaches the page. A canceled success must return or release its exact hold
identified by viewport generation and residency, with a newer hold preserved.
Trap, reinitialization and disposal settle the cohort and abort remaining HTTP
requests. Stage the MPR canvas hidden. The visible remote stack remains
interactive during admission, and wrapper ownership changes only after the
matching first drawn MPR plane. While MPR owns the wrapper, ignore late
remote stack repaints. A refusal or stack return preserves the same remote
source and its prior controls. The shared worker remains the sole volume and canvas owner on tiers A, B
and C, under the established limit and named-refusal rules.

### Integrated AC15 and AC26 controls

| Observation | Evidence | Wrong implementation rejected |
|-------------|----------|-------------------------------|
| Display from a two-or-more-slice local DICOMweb fixture, then enter MPR and select another plane | Production browser workflow in `tests/browser/mpr.mjs`, source count equals the unique instance count, and existing volume module is installed once | Fetching the selected instance again or using a separate volume renderer |
| Hold two fetches with deliberately reverse completion and non-square, non-unit patient spacing | Browser records maximum in-flight count, the committed source frame and hand-derived plane probes | Unbounded fanout, reply order as slice order or swapped spacing |
| Change source or leave during a held response or construct reply, then release it and retry | Browser and worker controls assert obsolete stage refusal, no obsolete visible frame, and successful next generation | Staging detached bytes, reviving an old cell or leaking the pending budget |
| Fail boundary validation, admit a valid-looking slice with a wrong study, series or instance UID, or refuse decoded admission after one staged slice | Permanent provider and worker tests plus visible named refusal and retained stack; later valid entry succeeds | Publishing partial state, losing prior UI or treating a bad body as another series |
| Launch local and remote cells on the built volume module | Existing local paths remain in the browser gate, remote positive and refusal cases join it, use and More pages move only after the route passes | Claiming remote support from a worker unit test or retaining the old unconditional availability sentence |

The main write set is `packages/core/src/dicomweb-viewer.ts` and its tests,
`page.html`, the volume worker contract and tests for pending-stage release
as needed, `mpr.mjs`, and the viewer and volume delivery pages. F-257 and
F-260 share the remote provider and page ownership, and F-251, F-254, F-255
and F-261 share the volume route. Integrate and rebase affected consumers
in order. F-257 adds a combined lifecycle test with current MPR held while
prior browsing, selection and release leave the current source intact. Run
the feature browser gate and its required built wasm coverage with single
ownership of the browser adapter.

No new operator design decision is needed for this carry. Success requires
AC15 and AC26 on the integrated tree.
