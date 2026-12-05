# F-203 design review, pass 4

- Plan: `.claude/plans/F-203-design.md`, 1510 lines, read whole
- sha256: `d60b120bf1435d6e88e8efbc520915cf69e9ea96c5fd1d28347323a49f27969f`
- Branch: `sprint/s49`, HEAD `6ce0bc87`, plan modified in the working tree
- Reviewer: independent adversarial design reviewer, read only
- Prior pass: `.claude/reviews/F-203-design-pass-3.md` (16 defects, 4 smells, 1 nit)
- Every ruling section at lines 1301 to 1510 was treated as binding, including
  "Lead rulings for design pass 3".

## Counts

Defect 12, Smell 4, Nitpick 2. Verdict: not ready for approval.

Five pass 3 defects are reopened (D1, D2, D6, D12, D15) and one nitpick is
carried from D16. Seven new defects, four new smells and one new nitpick.

## Pass 3 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| D1 | Open, reopened | Background mode named at plan 616-623, but it has no mechanism on tiers A and B, `crates/ocelli-render/src/ortho.rs` is not in the write set (1044-1069) and no ocelli-render fixture row exists (Tests 1177-1191). See R-D1 |
| D2 | Open, reopened | Tier rows restated (624-653, AC12 929). The fix names the wrong refusal: an oversize axis is `UploadError::ExtentUnavailable` at `graph.rs:511-512`, not `ExtentOverflow` at `:515`. See R-D2 |
| D3 | Closed | Per-viewport CPU table in volume.rs, `bindCpuCanvas` and `publishCpuCanvas` unused (415-426, AC13 930). Checked against `canvas.rs:817-835`, `:873-876` |
| D4 | Closed | Dedicated MPR canvas element per cell (401-415), rows 868 and 869 |
| D5 | Closed | Respawn, canvas replacement, re-stage and generation bump (876, AC17 934) |
| D6 | Open, reopened | `inject_loss` is `#[cfg(test)] pub(crate)` in ocelli-render (`gpu.rs:567-570`, doc at `:557-559`), so the volume.rs test the plan names (871, AC22 939) cannot call it. The recovery also needs canvas.rs internals. See R-D6 |
| D7 | Closed | Per-viewport reference count and release (551-557, 732-737, 866, 870) |
| D8 | Closed | Phases, kind 1 framing and the boundary on `volume_stage` (440-448, 470-494). The phase split itself has a new defect, N-D6 |
| D9 | Closed | Ticketed stage, `volume_bulk_ticket`, `volume_release_bulk` (433-443). One naming smell, N-S2 |
| D10 | Closed | No `dep:ocelli-cache`, optional `ocelli-volume` declaration named (326-334). `ocelli-render` already depends on `ocelli-volume` non-optionally (`crates/ocelli-render/Cargo.toml:101`), so the new edge adds no package |
| D11 | Closed | Skip-list, exact set and graph check added (343-350), matching `decode_graph_check.py:232-258` and `:427-440` |
| D12 | Open, reopened | The `/lib/` routes and gate arms are named (379-395), but the worker script itself has no route and no worker CSP. See R-D12 |
| D13 | Closed | Residency id on every reply and event, payload layout per kind (754-768, 782-796, AC17) |
| D14 | Closed | More row, LLD and AC21 state the double hold (1229-1232, 1245-1246, 938) |
| D15 | Open, reopened | The new order (513-525) groups and checks before any decode, which the crate API cannot do. See R-D15 |
| D16 | Open, Nitpick | Most re-cited correctly (`:587`, `:605`, `:778`, `:801`, `:815`, `:906`, `:1186`, `:1223`, `:1227` all verified). Two stale cites remain. See R-N1 |
| S1 | Closed | Identity parameters are `u32`, no `study` (429-450). Wording nit N-N1 |
| S2 | Closed | Ninth cell refusal row 872 and AC23 940, `row_index` at `canvas.rs:152-156` verified |
| S3 | Closed | Licence posture stated (1034-1042), `stage.mjs:32-33` and `licence_check.py:1302-1304` verified |
| S4 | Closed | AC11 open evidence when the tier is not A (928) |
| N1 | Closed | "a new `frame_plane`" (498) |

## Findings

### R-D1. Defect. The background byte cannot be produced by a change to `present_plane` on tiers A and B

Plan lines 616-623, 837, 856, AC2 919, AC7 924, write set 1044-1069, line 1074.

Evidence. `present_plane` hands stored `f32` samples to the upload closure
(`crates/ocelli-render/src/ortho.rs:49-64`). The texture holds stored values,
and the shader windows them afterwards. Substituting any stored value for an
`Absent` sample does not give display byte 0. It gives whatever the window
maps that value to, and an inverted window maps a low value to 255. A window
change is a uniform update and not a re-upload (HLD section 26), so a
substituted value would change its display byte on every window step. That
is the quietly wrong pixel. Line 1074 says no shader is written, so the
texture path has no mask either. On tier C, `present_cpu_plane` copies the
samples and `raster_into` resamples them to the device extent
(`ortho.rs:108-136`), so a background rule needs the raster's own mapping and
is not a copy-time substitution. The write set names
`crates/ocelli-volume/src/ortho.rs` only. Neither
`crates/ocelli-render/src/ortho.rs` nor `graph.rs`, whose `show_ortho` calls
`present_plane` (`graph.rs:4150-4153`), is listed, and the Tests table has no
ocelli-render fixture for the new mode. Only the tier C raster bytes are
asserted (AC7).

Fix. State the mechanism per tier. For tiers A and B, either a per-texel
presence mask that the stack pass applies after the LUT, with the shader and
`graph.rs` in the write set and a wgpu check against the pinned version, or a
named refusal of oblique on tiers A and B until that exists. For tier C, apply
the background after `raster_into`, from the raster's own source-to-device
mapping. Add `crates/ocelli-render/src/ortho.rs` (and `graph.rs` if touched)
to the write set. Add an ocelli-render fixture that asserts a corner byte of 0
under a normal and an inverted window on every tier the mode claims, and that
the default mode still refuses `PlaneIncomplete`.

### R-D2. Defect. The oversize-plane refusal is named with the wrong variant

Plan lines 634-636, AC12 929, open question 2 at 1261-1267.

Evidence. `Upload::from_extent` returns `UploadError::ExtentUnavailable`
when `width > max_texture_dimension_2d || height > ...`
(`crates/ocelli-render/src/graph.rs:511-512`, documented at `:458`).
`ExtentOverflow` at `:515` is the `width * 4` overflow, which no real plane
reaches. A test written to AC12 fails, or an implementer "fixes" the
renderer to match the plan.

Fix. Name `UploadError::ExtentUnavailable` at `graph.rs:511-512`, wrapped as
`OrthoError::Upload` at `ortho.rs:64`, in Scope, AC12 and open question 2.

### R-D6. Defect. The device-loss test seam is unreachable and the recovery has no path into the table

Plan lines 871, 939 (AC22), 960-967.

Evidence. `GpuContext::inject_loss` is `#[cfg(test)] pub(crate)`
(`crates/ocelli-render/src/gpu.rs:567-570`), and its doc says it "is not a
public test hook and cannot be reached from `tests/device.rs`"
(`gpu.rs:557-559`). A `cfg(test)` item of ocelli-render is not compiled when
ocelli-wasm's tests build it as a dependency, so the volume.rs test the plan
names cannot exist. The `GpuContext`, adapter and graph the recovery acts on
live in `canvas.rs`'s private `thread_local! TABLE` (`canvas.rs:31-61`), and
`canvas.rs` exports no crate-visible accessor. The `canvas` module also
compiles only on wasm32 (`lib.rs:42-43`), so no host test reaches it.

Fix. Choose and state one design. Either split the recovery policy into a
pure function over `DeviceState` in volume.rs that a host test drives with a
fabricated `DeviceLoss`, and record the real-device path as open evidence, or
add a feature-gated public seam to ocelli-render, which reverses that file's
stated rule and needs its own justification. Add `canvas.rs` to the write set
for the accessor the recovery needs (see N-D2).

### R-D12. Defect. `volume-worker.js` has no route and no worker policy

Plan lines 379-395, 396-401, write set 1051.

Evidence. Worker scripts are not files on disk to the server. They are
`include_str!` constants (`examples/folder-viewer/src/serve.rs:60-61`) served
by fixed routes (`serve.rs:823-828`) through `worker_script_reply`
(`serve.rs:841-853`), which sets `reply.worker_policy`. That policy carries
`'wasm-unsafe-eval'` (`csp.rs:58-68`), and its doc records that the worker's
wasm compile obeys the worker response's policy and not the page's. With
only the `/lib/ocelli-volume/` routes, `/volume-worker.js` returns 404, and a
worker served any other way cannot compile the module. The route test
`f202_worker_asset_worker_routes_serve_the_checked_in_source_bytes`
(`serve.rs:6250-6270`) lists the two routes.

Fix. Add to the `serve.rs` write set a `VOLUME_WORKER` `include_str!`
constant, a `/volume-worker.js` route through `worker_script_reply`, the
`csp.rs` doc line naming three worker responses, and the route test row.

### R-D15. Defect. Grouping and size checking before any decode is not possible with the crate API

Plan lines 513-525, 835, 861, 893, 906-910.

Evidence. `group_volumes` takes `Vec<(FrameOfReferenceUid, DecodedFrame)>`
(`crates/ocelli-volume/src/lib.rs:148`). `Volume::assemble` and `construct`
take a `VolumeCandidate` of `SliceEvidence { frame: DecodedFrame }`
(`lib.rs:99-129`, `:569`, `:605`). `DecodedFrame::new` refuses any buffer that
is not the description's exact byte length (`crates/ocelli-cache/src/image.rs:300-319`).
So a header-only candidate does not exist. To group or assemble before
decoding, the worker would have to allocate a full slice buffer per frame,
which is the whole decoded series the fix says is never held. The write set
names `crates/ocelli-volume/src/lib.rs` only for "the frames module
declaration" (1058-1059). `Volume::assemble` plus `place` (`lib.rs:569`,
`:638`) and the public `order` (`lib.rs:475`) are the right progressive
path, but only once a candidate can be formed without samples.

Fix. Either add a named ocelli-volume API that groups and assembles from
`ImagePlane` and `StoredPixelDescription` alone (for example a plane-only
candidate feeding the same `prepare`), with its own fixture and with
`lib.rs` in the write set for it, or state that the peak is staged plus
decoded plus volume, compute the refusal on that peak, and pin it in the
budget test. The header size check itself (`Rows * Columns * count *
bytes_per_voxel`) needs no grouping and can stay first in both options.

### N-D1. Defect. The modality transform is never applied on tiers A and B, and no fixture can see it

Plan lines 654-670, 924 (AC7), 925 (AC8), 1188.

Evidence. The canvas table registers every viewport with
`StoredRoute::PreApplied` (`canvas.rs:277-283`). For that route "Stage 1 is
applied on the CPU before the bytes are written, and the uniform's rescale is
written as identity" (`crates/ocelli-render/src/voi.rs:231-234`), and the graph
writes `voi.with_identity_rescale()` (`graph.rs:1738`). The volume holds
stored values, because `construct` applies no modality LUT
(`docs/lld/volumes.md:99`). The plan uploads "the `OrthoImage`'s stored
samples through `show_ortho`" (661-662) and names no host modality step. A CT
series with intercept -1024 is then windowed on stored units on tiers A and B,
while the same window would be applied to modality values elsewhere. The
windowing fixture is slope 1 and intercept 0 (924, 1188), the one case where
the defect is invisible. The probe returns a "Modality value" (841) from the
same stored volume, with the same blind fixture.

Fix. State that the worker applies the series' agreed `ModalityTransform`
from `ocelli-pixel` once on the host to the plane samples before
`show_ortho`, and say whether the tier C `Presentation` carries the rescale
or receives the same pre-applied samples, so the transform runs exactly once
per tier. Apply it in the probe. Change the AC7 and AC8 fixtures to a
non-identity rescale, for example slope 2 and intercept -1024, with the hand
values recomputed, and assert them on every tier.

### N-D2. Defect. The tier A and B draw sequence is incomplete, and `canvas.rs` is not in the write set

Plan lines 401-408, 624-653, 838, write set 1044-1069.

Evidence. `show_ortho` only uploads the plane (`graph.rs:4125-4158`). A frame
reaches the surface through `RenderGraph::tick` (`graph.rs:4663`), and the
window is a `set_voi` uniform (`graph.rs:2734`). Nothing in `ocelli-wasm`
calls `show_ortho`, `set_voi` or `tick` today (`grep -rn` over
`crates/ocelli-wasm/src` finds none), because the F-202 render worker draws
through the CPU raster on every tier (`render-worker.js:7-11`). The graph,
context and adapter sit in `canvas.rs`'s private `TABLE`, with no
crate-visible accessor (`canvas.rs:31-61`, every `pub` item is a
`#[wasm_bindgen]` export). So volume.rs cannot reach the graph the plan says
it draws on, and the plan names no window upload or present step. The
presented event (838) has no defined trigger.

Fix. Add `crates/ocelli-wasm/src/canvas.rs` to the write set with a named
`pub(crate)` accessor for the table's graph, context and adapter. State the
per-frame sequence: `show_ortho` on a new plane, `set_voi` on a window change
without a re-reslice, then one `tick` per animation frame, with the presented
event pushed after a successful tick. Check each call against the pinned wgpu
version's documentation rather than from memory.

### N-D3. Defect. The window selection has no carrier

Plan lines 654-660, 750, 452-455.

Evidence. Scope says "the plane request carries the window selection and
invert flag". The `plane` message's own keys are `{ kind, id, generation,
series, viewport, mode, index?, horizontal?, vertical? }` (750), and the
allowlist refuses any other key "the F-230 way" (740-742). `volume_plane`
takes no window or invert parameter (452-455). No message kind changes the
window without a new plane. So the preset, numeric window and invert cannot
reach the worker, and the file-window-index refusal in AC7 cannot be
exercised.

Fix. Add the window fields (preset or numeric centre and width, invert, and
the refused file window index) to the `plane` message allowlist and to a
named export, or add a `window` message and export that updates the uniform
and redraws without a reslice, which is also what HLD section 26 asks for.

### N-D4. Defect. The volume.rs test module runs in no gate

Plan lines 960-967, 1079-1086, 1188, `bin/ocelli.sh` write set 1048-1049.

Evidence. The `test` gate arm runs `cargo test --workspace` on default
features and then one line per feature-gated module:
`cargo test -p ocelli-wasm --no-default-features --features video-worker`
and the mpeg2 line (`bin/ocelli.sh:178-186`). That pattern exists because
F-242's review pass 2 S5 found exactly this gap (comment at `:179-184`). The
plan adds `wasm-volume` to the `wasm` and browser arms only, and its focused
check is `bin/ocelli.sh test` for `ocelli-wasm` (1080), which runs default
features. Every worker-path assertion of AC3, AC4, AC6, AC7, AC8, AC12, AC13,
AC16, AC22 and AC23 would compile in no gate run.

Fix. Add `cargo test -p ocelli-wasm --no-default-features --features
volume-worker` to the `test` arm, and a host clippy line for the same
feature beside the wasm32 one, in the `bin/ocelli.sh` write set. Name the
same command in the focused checks.

### N-D5. Defect. The size checker's unit suite breaks and is not in the write set

Plan lines 357-378, AC10 927, write set 1053.

Evidence. The `wasm` gate arm runs `scripts/tests/test_pin_and_size_check.py`
(`bin/ocelli.sh:461-462`). Its `main()` helper patches `ROOT` to a temporary
tree and patches every package and record constant by name, `DECODE_PKG`,
`VIDEO_PKG`, `MPEG2_PKG` and their budgets and exports
(`scripts/tests/test_pin_and_size_check.py:538-563`). A new `VOLUME_PKG` left
unpatched points at the real tree. `check_decode_size`'s missing-build message
calls `DECODE_PKG.relative_to(ROOT)` (`pin_and_size_check.py:613`), and the
volume twin would raise `ValueError` against the patched `ROOT`. Tests that
expect status 0 on `--with-size` and `--accept-size` (`:842`, `:887`) then
fail. The write set lists neither test file. The path scan's presence rule
for shipped packs (`pin_and_size_check.py:728-740`) also names only
`pkg-video` and `pkg-mpeg2`.

Fix. Add `scripts/tests/test_pin_and_size_check.py` to the write set. Patch
`VOLUME_PKG`, `VOLUME_BUDGET` and `VOLUME_EXPORTS` in `setUp` and `main()`,
plant the volume record and package, and add the volume accept tests in the
video tests' shape. Add `pkg-volume` to the presence rule at
`pin_and_size_check.py:732-733`. Add a `volume-worker` exact-set test to
`scripts/tests/test_decode_graph_check.py` and list it.

### N-D6. Defect. Phase 1 cannot complete alone: the docs and tier rows claim both routes

Plan lines 1145-1160, 1227, 1243, 938 (AC21), 1201-1204, 975-976, 932
(AC15), write set 1044-1069. Ruling at 1475-1481.

Evidence. The ruling lets phase 2 carry to S50 with its rows open. Each tier
row says "MPR available on both routes" (1145, 1152, 1158). The
feature-availability row has "three tier states on both routes" (1227). The
More row names "availability on both routes" (1243). AC21 asserts "MPR
available on both routes" with a browser observation (938). The parity
paragraph claims "both the local and the remote route" (1203). If phase 1
closes alone, every one of these is a false public claim, or AC21 and the LLD
rows cannot pass. `mpr.mjs` has a remote section (975-976) inside the
`viewer-browser` arm, which must not fail red while phase 2 is open. Phase 2
also rewrites `packages/core/src/dicomweb-viewer.ts`, because the one-intent
series retrieval does not exist and `#beginIntent` aborts every live job
(`dicomweb-viewer.ts:495-509`), but that file is not in the write set.

Fix. Split each claim by phase. Phase 1 rows say local route available and
remote MPR refused by name until phase 2. Phase 2 owns the remote wording,
AC15 and the remote `mpr.mjs` section, which stays out of the gate arm until
phase 2 lands. Add `packages/core/src/dicomweb-viewer.ts` and its test file
to the write set under phase 2. Mark each phase 2 row, Approach step and
write-set entry with "phase 2".

### N-D7. Defect. No resize message, though the ownership row relies on one

Plan lines 744-753, 894, 858.

Evidence. The ownership row says "A resize goes through
`resizeOffscreenCanvas` (`canvas.rs:98-114`)" (894). The worker can only call
it on a page message, and the contract has no `resize` kind (744-753). The
render worker has one (`render-worker.js:373`). Choosing the preset changes
every cell's CSS box, and so does a window resize. A bitmap left at its first
extent is stretched by CSS, which draws the plane at the wrong aspect. That
is the non-square defect class in display form, after the facts reply gave
the right `aspectX` and `aspectY`. The tier C table needs the same resize for
its raster's device extent.

Fix. Add a `resize { kind, id, generation, viewport, width, height, dpr }`
message, routed to `resizeOffscreenCanvas` on tiers A and B and to the CPU
table's resize on tier C, with a state row and a browser row that changes the
layout and asserts the plane's drawn aspect.

### N-S1. Smell. `frame_plane` must not read DICOM inside ocelli-volume

Plan lines 497-507.

Evidence. "reading Image Position (Patient), Image Orientation (Patient),
PixelSpacing, Rows, Columns and Frame of Reference UID from each accepted
instance". ocelli-volume depends on glam, thiserror, cache, core and pixel only
(`crates/ocelli-volume/Cargo.toml`). ocelli-render depends on ocelli-volume
non-optionally (`crates/ocelli-render/Cargo.toml:101`), and the graph check
refuses a render graph that links ocelli-dicom
(`scripts/decode_graph_check.py:422-423`). An implementer who makes
`frame_plane` parse attributes adds ocelli-dicom to the shipping render
module and turns `gate wasm` red.

Fix. State `frame_plane`'s signature over already extracted values (the
three IPP, six IOP and two PixelSpacing numbers, Rows, Columns, the
FoR UID string and the description), with the attribute read in
`crates/ocelli-wasm/src/volume.rs` through ocelli-dicom.

### N-S2. Smell. `writeVolumeInstance` calls the session's ticket exports

Plan lines 462-469, 832.

Evidence. The text says `sink.alloc`, `bulk_ticket()` and
`release_bulk(ticket)`. The volume module implies render-worker, so it also
exports the session's own `alloc`, `bulk_ticket` and `release_bulk`
(`session.rs:1680-1688`, `:1749-1753`), which act on the session's bulk slot.
A literal implementation takes the session's ticket for a volume slot, and
the stale-ticket rule then releases or refuses the wrong slot.

Fix. Name `volume_alloc`, `volume_bulk_ticket`, `volume_stage` and
`volume_release_bulk` in `writeVolumeInstance`'s sequence, and give it a
`SessionVolumeExports` interface in `bulk.ts`'s `SessionStackExports` shape
(`bulk.ts:142-147`).

### N-S3. Smell. `volume_construct` has no viewport for the reference count

Plan lines 451-452, 556-557, 774-776.

Evidence. "later requests for a resident or in-flight key adopt its handle and
add their viewports to the count", and the `construct` message carries
`viewport`. The export is `volume_construct(series: u32) -> u32`. The Rust
side, which owns the count, never learns which viewport took the hold, while
`volume_release(series, viewport)` drops a hold by viewport.

Fix. Make it `volume_construct(series: u32, viewport: u32) -> u32`, with the
hold added there, and pin that a second construct from the same viewport does
not count twice.

### N-S4. Smell. The volume module silently acquires the F-265 render-only export

Plan lines 319-342, 375-378.

Evidence. `cpu_resize` compiles under `all(feature = "render-worker",
not(feature = "video-worker"), ...)` with the comment "Pure future-extent
preview belongs only to the render module. The separate video/decode modules
do not acquire this export or record" (`crates/ocelli-wasm/src/lib.rs:45-52`).
`volume-worker` implies render-worker and not video-worker, so the volume
module gets that export, and the plan's export check would pin it as part of
"the canvas and CPU canvas exports the render-worker feature implies".

Fix. Add `not(feature = "volume-worker")` to that cfg in `lib.rs` (already
in the write set), and assert its absence in the volume export check.

### R-N1. Nitpick. Two stale citations remain from D16

Plan lines 269 and 474, AC9 926.

Evidence. AC9 cites `scripts/pin_and_size_check.py:1168,1173` for the "never
touched" rule. Those lines are in `check_openjph_redistribution`. The rule is
in the help strings at `:1189` and `:1194`. The marks reader is at
`page.html:11249`, not `:11248`.

Fix. Re-cite as `:1189,1194` and `page.html:11249`.

### N-N1. Nitpick. "Every numeric parameter is `u32`" is false

Plan line 429 against 452-455.

Evidence. `volume_plane` takes `index: f64, horizontal: f64, vertical: f64`.

Fix. Say "every identity and ticket parameter is `u32`, and the plane index
and angles are `f64`".

## Phase 2 separability

The ABI already carries phase 2's framing (`kind` and `boundary` on
`volume_stage`, `responseKind` and `boundary` on `bytes`), which is fine for
phase 1 because kind 0 needs neither. What is not separable is listed in
N-D6: the user and LLD claims, AC21, the parity paragraph, the `mpr.mjs`
remote section in the gate arm and the missing `dicomweb-viewer.ts` write.

## Commands run

- `shasum -a 256 .claude/plans/F-203-design.md`
- `grep -n` and `sed -n` over `crates/ocelli-wasm/Cargo.toml`,
  `crates/ocelli-wasm/src/{lib,canvas,session,remote}.rs`,
  `crates/ocelli-render/src/{ortho,graph,gpu,caps,voi}.rs`,
  `crates/ocelli-volume/src/{lib,ortho}.rs`, `crates/ocelli-cache/src/image.rs`,
  `crates/ocelli-viewport/src/{ring,boundary}.rs`, `packages/core/src/{bulk,ring,dicomweb-viewer}.ts`,
  `packages/core/offscreen-canvas.mjs`, `examples/folder-viewer/src/{serve,csp,preview}.rs`,
  `examples/folder-viewer/src/{page.html,more.html,use.html,decode-worker.js,render-worker.js}`,
  `scripts/{decode_graph_check,pin_and_size_check,licence_check}.py`,
  `scripts/tests/test_{pin_and_size_check,decode_graph_check}.py`,
  `bin/ocelli.sh`, `.gitignore`, `eslint.config.js`, `packages/wasm/scripts/stage.mjs`
- `grep -rn '\.tick(\|show_ortho\|set_voi(' crates/ocelli-wasm/src`, which finds no GPU draw call
