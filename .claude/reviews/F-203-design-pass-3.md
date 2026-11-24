# F-203 design review, pass 3

- Plan: `.claude/plans/F-203-design.md`, 1282 lines, read whole
- sha256: `b11ec1764780178d296f2ce00cc3aa3a71dc00e4803175c214077e98338fefe3`
- Branch: `sprint/s49`, HEAD `8dd31c72`
- Reviewer: independent adversarial design reviewer, read only
- Scope: the rewrite for the browser volume worker under the operator's GPU
  route ruling of 2026-11-24. The ruling sections at lines 1214 to 1282 were
  treated as binding.

## Counts

Defect 16, Smell 4, Nitpick 1. Verdict: not ready for approval.

## Geometry recomputed, no finding

Every hand value was recomputed from PS3.3 C.7.6.2.1-1, with Pixel Spacing
element 0 on the column cosine and element 1 on the row cosine, and slice
spacing from projected IPP gaps. All of them match the plan's text and the
tree:

- AC1. `spacing [1.6, 0.8, 10]` from `lib.rs:1034-1037` (column_mm, row_mm,
  median). `voxel_world([2,1,1])` is `(3.2, 0.8, 10)`. Axial k = 1 pixel (2,1)
  is 112. The swap gives `(1.6, 1.6, 10)`.
- AC2. Pixel (2,1) is `(3.2, 0, 10)`, index `(2,0,1)`, 102. The transposed read
  is 12. The second plane gives `(0.5, 0, 1)`, 100.5.
- AC6 and Fixture P. The normal is `(0,1,0)`. Voxel `(i,j,k)` sits at
  `(1.6i, 10k, -0.8j)`. Patient sagittal pixel (2,1) is 212. Volume-axis
  `Sagittal { column: 2 }` reads `(2,2,1)` through `voxel_of`
  (`ortho.rs:356-364`), 122. Patient axial pixel (2,0) is 12. Acquired k = 1
  pixel (2,0) is 102. AC1 coronal j = 1 pixel (3,0) is 213. The letters (A P
  H F, R L H F) and `greyAspect` x 1 y 12.5 (`page.html:5521-5525`) are right.
  `3 * 1.6` is `4.800000000000001` and dividing by 1.6 gives
  `3.0000000000000004`, which I checked in Python.
- The 30 and 30 degree constructor. Column `(0, 0.866025, 0.5)` and row
  `(0.866025, -0.25, 0.433013)` are orthogonal. The half extents are 6.60859
  and 5.69282, giving 19 by 17. The values are 111.5, 112.8971 and 124.1603.
  The wrong-implementation values are also right: 110.9689 for the downward
  axis, `(0, 0.154251, -0.988032)` for radians, `(0, 0.866025, -0.5)` for the
  reversed sign.
- AC7. 127.5 rounds to 128. A floor gives 95.625, which rounds to 96. A round
  gives 159.375, which rounds to 159.
- AC8. Every point and value matches, and so does the feet-up value 12.

The cited `ocelli-volume` and render `ortho.rs` lines, the `lib.rs` lines, the
ring constants (`image.rs:506-520`, `boundary.rs:204-241`, `ring.rs:12`) and
the `mprCameraValues.js:3-17` vectors all say what the plan claims.

## Findings

### D1. Defect. No oblique plane can draw on any tier

Plan lines 491-506, 696, 715. Also AC2's constructor row and AC7's tier C
raster fixture.

Evidence. `oblique_plane` sizes the output to the projection of the volume's
bounding box, with an odd count rounded up. That always puts samples outside
the volume. On the 30 and 30 fixture every corner of the 19 by 17 grid is
outside. At zero degrees the z axis gets `20 / 0.8 + 1` = 26, rounded to 27,
so the half extent is 10.4 mm against a 10 mm volume. Those samples are
`PlaneSample::Absent`. Both draw paths refuse the whole plane on the first
absent sample:

- `present_plane` returns `PlaneIncomplete` (`crates/ocelli-render/src/ortho.rs:57-63`).
- `show_ortho` calls `present_plane` (`graph.rs:4150-4153`).
- `present_cpu_plane` refuses through `copy_plane_stored` (`ortho.rs:78-87`,
  `:120`).

AC7's fractional plane has the same problem: origin `(0.8,0,10)`, 4 by 3 at
1.6 and 10 mm. Its column 3 sits at x = 5.6 and its row 2 at z = 30, both
outside, so the tier C raster bytes AC7 asserts can never be produced. The
state row at line 715 promises a drawn plane, and the AC16 refusal list has no
`PlaneIncomplete`.

Fix. State one rule and pin it with a test. Option (a) sizes the oblique grid
to the plane's intersection with the volume, so every sample is present.
Option (b) has the worker map `Absent` to a named background value before
`present_plane`, as a documented presentation rule that is not stored zero,
with a test that a corner pixel is the background. Give AC7's fixture a plane
that is fully present, for example 3 columns by 2 rows from origin
`(0.8,0,10)`. Add `PlaneIncomplete` to AC16 if it stays reachable.

### D2. Defect. The tier A and B residency, brick and limit mechanism does not exist for `show_ortho`

Plan lines 507-533, 697, 973-978. Also AC12 and open question 2.

Evidence. `show_ortho` uploads one host-resliced 2D plane. Its doc says
"`image` is the host reslice. This method does not sample the volume"
(`graph.rs:4124-4125`). It writes through `upload_stored`, whose only extent
limit is `max_texture_dimension_2d` (`graph.rs:3159-3163`).

`upload_brick` (`graph.rs:3450-3464`) feeds volume rays, which F-203 does not
bind. `sampled_texture_limit` (`graph.rs:1018-1023`) returns
`max_sampled_textures_per_shader_stage`, a count of bindings and not a texture
size. Its `saturating_sub(2)` room (`graph.rs:1008-1012`) counts the ray's
residency and table bindings.

The GPU never holds the volume on this path. So "a volume beyond one texture
is bricked" and "a series whose bricked residency still cannot fit is refused"
describe nothing, and AC12's "limit arithmetic" test would pin arithmetic the
draw never consults. D11's bounded GPU memory is already met by the
one-plane texture.

Fix. Restate the tier A and B rows. The GPU holds only the plane texture. The
limit is `max_texture_dimension_2d` through `Upload::from_extent`
(`graph.rs:3159-3163`, which is the "limit `graph.rs` states, cited by line"
that the rewrite ruling 2 asks for). A plane wider or taller than the limit
refuses `OrthoError::Upload` by name and keeps the last plane. Drop
`upload_brick` and `sampled_texture_limit` from Scope, the map, the tier rows
and AC12. Rewrite AC12 as an oversize-plane refusal fixture. Record D11
residency as host-side residency under `VOLUME_RESIDENCY_BYTES`.

### D3. Defect. Tier C has one CPU canvas per instance, and `publishCpuCanvas` does not publish a plane

Plan lines 360-363, 517-522, 698, 979-980, AC13.

Evidence. `bindCpuCanvas` takes no viewport. It stores the canvas in one
thread-local `CPU_CANVAS` slot (`canvas.rs:761-768`, `:817-835`, `:970-976`),
and a second bind replaces the first. `publishCpuCanvas` publishes
`stage_committed`, which is `session.draw_committed_mono()` over the session's
committed frame (`canvas.rs:873-876`, `:1069-1074`). It is not the `out`
buffer `present_cpu_plane` writes.

So on tier C the MPR preset cannot show three cells from one worker, and the
cited publish path would draw the wrong image or nothing.

Fix. Specify a per-viewport CPU canvas table in `crates/ocelli-wasm/src/volume.rs`
with its own blit of the `present_cpu_plane` output and a kind 6 publish, and
say that `bindCpuCanvas` and `publishCpuCanvas` are not used. Alternatively,
give a tier C cell-count refusal by name. Add a tier C three-cell browser row
to AC13.

### D4. Defect. Canvas ownership across stack mode, the F-202 render worker and the volume worker is undefined

Plan lines 353-363, 590-597, 726, 748.

Evidence. `transferControlToOffscreen` succeeds once per element
(`packages/core/offscreen-canvas.mjs:146-147`). The stack route paints the
cell's canvas with a main-thread 2D context (`paintGrey`,
`page.html:7302-7330`). After a transfer that element cannot get a 2D context
again, so "Stack returns the cell to the acquired-frame stack view" cannot
reuse it. On the remote route the cell's canvas may already belong to the
F-202 render worker, which binds a canvas once per spawn
(`render-worker.js:56-57`). The plan never says which element goes to the
volume worker.

Fix. State that each MPR cell creates a dedicated canvas element that is
transferred to the volume worker on its first MPR entry and kept hidden in
stack mode, while the stack canvas stays main-thread or render-worker owned.
Add a state row for leaving and re-entering MPR on that element, and one for
a layout change that destroys the element.

### D5. Defect. Worker trap recovery cannot work as stated

Plan line 730.

Evidence. Both existing workers define `trap` as permanent
(`decode-worker.js:77`, `render-worker.js:221`). After a panic=abort trap the
instance, every residency and every transferred canvas are lost, and a
transferred canvas cannot be transferred to a new worker. "Retry re-requests"
has no live target.

Fix. Specify the recovery: terminate and respawn the volume worker, replace
every MPR cell's dedicated canvas element (see D4), re-stage and
re-construct, and bump every MPR cell's generation. Add a browser lifecycle
row to AC17 with an injected trap.

### D6. Defect. No device-loss behaviour, which is this pass's lifecycle challenge

Plan lines 709-730 and 742-750, which have no row.

Evidence. The volume worker is the first showcase worker to open a GPU device.
The F-202 render worker never requests an adapter (`render-worker.js:7-11`).
`canvas.rs` keeps one `GpuContext` in `TABLE` and never calls
`GpuContext::recover` (`crates/ocelli-render/src/gpu.rs:437`).

Suppose the device is lost while a cell is in MPR. F-037 recovery rebuilds an
`Unknown` loss and refuses a deliberate destroy (`caps.rs:152`). Here the
next `show_ortho` instead fails with an unnamed upload or surface error, and
the three-tier claim that a feature degrades and never fails (D6) has no
answer.

Fix. Add a state row and an acceptance row. On loss the worker refuses plane
draws by name and keeps the last plane. It calls `recover` per `recovers_from`
and re-attaches the surfaces. It re-shows each MPR cell's current plane from
the still-resident host volume, with a generation bump. A deliberate destroy
falls to the named unavailable state. Test it with `inject_loss`
(`gpu.rs:569`) in the module's test code.

### D7. Defect. Releasing one cell's series drops the residency the other preset cells share

Plan lines 603-612, 725-726, 746-756.

Evidence. Construction, release and the residency handle are keyed by the
page's series key, and the preset puts three cells on one key. "A series
replace on a cell stages the new set, constructs and releases the old
residency". `release { series }` and switching one cell back to stack carry
no cell ownership. Replacing the series in cell 1 releases the volume cells 2
and 3 are drawing, and their next index step refuses or re-stages.

`generation` is per cell, but `bytes`, `construct` and `release` are
per-series messages, so it is also unclear whose generation they validate.

Fix. Reference-count the residency by the set of viewports that hold it. Make
`release` per viewport, so it drops the residency only when the last holder
leaves. Say which generation a per-series message carries, or make every
message per viewport. Add an AC17 row: in the preset, replace cell 1's series
and see cells 2 and 3 keep stepping.

### D8. Defect. The remote route does not have the bytes the plan says it has, nor their framing

Plan lines 271-277, 368-370, 393-394, 692, 728, AC15.

Evidence. `DicomwebProvider` holds one staged instance. `fetchSelectedInstance`
(`dicomweb-viewer.ts:1030`) starts a new intent, and `#beginIntent` aborts
every live job and releases the staged one (`dicomweb-viewer.ts:495-509`). So
only the selected instance's body exists, and every other slice of the series
needs a new fetch the provider cannot run concurrently. "No second fetch
happens" and AC15's "one fetch per instance" have no designed mechanism.

The body is also a WADO-RS `multipart/related` payload with a boundary
(`#collectInstance` returns `{ raw, boundary }`, `:1068-1123`). `volume_stage`
has no boundary or response-kind parameter, and the decode worker's `stage`
carries `boundary` (`decode-worker.js:219`). Re-staging after eviction
(line 729) would also refetch on the remote route.

Fix. Design a series retrieval for MPR: either a provider method that fetches
every instance of a series under one intent with bounded concurrency, or a
plain statement that remote MPR fetches the series once on MPR entry, with the
count in AC15. Add the boundary, or the `DicomwebResponseKind`, to
`volume_stage` and to the `bytes` message, parsed in Rust. Restate "no second
fetch" as "the selected instance is not fetched twice", and say what eviction
costs on the remote route.

### D9. Defect. The bulk ABI drops the ticket discipline and has no allocation release

Plan lines 368-385, 746.

Evidence. Every current bulk commit is by ticket. `alloc` is followed by
`bulk_ticket`, the commit takes `(ticket, len, ...)`, and a failure calls
`release_bulk(ticket)` (`session.rs:1680-1688`, `:1752-1756`,
`bulk.ts:166-172`). `bulk.ts` says "The address is not a lifetime" and "A
session adapter refuses" an address commit (`bulk.ts:70-74`).

The plan's `volume_stage(ptr, len, ...)` commits by address. Its export list
has nothing for `writeVolumeInstance`'s "`releaseAllocated` on error" to
call, because `volume_release` releases a residency and not an allocation. A
throw between `volume_alloc` and `volume_stage` leaks the slot in linear
memory, which never shrinks.

Fix. Add `volume_bulk_ticket() -> u32` and `volume_release_bulk(ticket: u32)
-> u32`, and make the stage `volume_stage(ticket: u32, len: u32, ...)` in the
shape of `configure_stack` and `writeStack` (`bulk.ts:150-173`). Add a
worker-path test that a stale ticket returns 0 and leaves the slot.

### D10. Defect. The proposed Cargo feature does not build

Plan lines 312-324.

Evidence. `ocelli-cache` is a non-optional dependency
(`crates/ocelli-wasm/Cargo.toml:191`), so `dep:ocelli-cache` in a feature
list is a cargo manifest error. `ocelli-volume` is not a dependency of
`ocelli-wasm` at all, so `dep:ocelli-volume` needs a new
`ocelli-volume = { path = "../ocelli-volume", optional = true }` declaration
that neither the plan nor its write set names.

Fix. Drop `dep:ocelli-cache`. Add the optional `ocelli-volume` declaration,
with its comment, to Scope and to the write set for `Cargo.toml`.

### D11. Defect. `decode_graph_check.py` refuses the new feature, and the plan does not touch it

Plan lines 312-324, 875-899.

Evidence. The script's manifest loop refuses any feature other than
`video-worker`, `decode-worker` or `mpeg2-worker` that names
`dep:ocelli-codec`, `ocelli-codec/...`, `dep:ocelli-dicom` or
`ocelli-dicom/...` (`scripts/decode_graph_check.py:232-258`). It also pins an
exact set per worker. `gate wasm` runs it first (`bin/ocelli.sh:448`).

Fix. Add `scripts/decode_graph_check.py` to the write set. Give `volume-worker`
an exact-set assertion and a `cargo tree` graph check in the `graphs()`
pattern (`:427-440`) that pins what it links. Note that the shared codec
declaration keeps `features = ["video"]`, so the volume module also links the
demuxer unless that is stated and accepted.

### D12. Defect. The module cannot be served or gated as written

Plan lines 325-347, 875-911.

Evidence. `serve.rs` `library_reply` serves fixed `/lib/` assets only. "Any
other path under `/lib/` is 404" (`examples/folder-viewer/src/serve.rs:935-980`).
No route exists for `pkg-volume`, so the lazy load AC9 times fails.

The gate's `wasm` arm builds `wasm`, `wasm-decode`, `wasm-video` and
`wasm-mpeg2` before the size check (`bin/ocelli.sh:448-452`). The browser arm
builds only `wasm` and `wasm-decode` (`:331-332`). A `check_volume_size()`
joined to `check_size` with no `wasm-volume` build in those arms reports
"no .wasm found" and turns `gate --sprint` red. `mpr.mjs` is named in no gate
arm. `.gitignore:29` and `eslint.config.js:212-215` list the other pack
directories but not `pkg-volume`.

Fix. Add to the write set: the `serve.rs` routes `/lib/ocelli-volume/ocelli_wasm.js`
and `_bg.wasm` with the named missing-build error, `wasm-volume` in the
`gate wasm` arm with its clippy line and in the browser arm, `mpr.mjs` in the
browser arm, and the `pkg-volume` ignore entries.

### D13. Defect. The binding residency-id ruling is not carried, and the refused payload is undefined

Plan lines 643-651, 1096-1100 against ruling 5 at 1280-1282.

Evidence. The rewrite ruling 5 says "Every worker event carries the residency
id of the volume it describes ... AC17 asserts it". Open question 5 still
says "Deferred until a consumer needs one". The message contract, the ring
paragraph and AC17 carry no residency id.

The plan also puts "the refusal name in the 32-byte payload" of kind 3. The
existing kind 3 payload is the cache key layout: series u64, instance u32,
frame u32, bytes u64 (`crates/ocelli-cache/src/image.rs:576-581`). The plan
gives no layout for the name or the id.

Fix. Carry ruling 5 into the body. Every `status`, `facts`, `probe` reply and
every ring event carries the residency id. Specify the volume worker's
32-byte payload per kind, for example residency id u64 at 0..8 and a refusal
code u32 at 8..12 with the name in the status reply, and state it does not
reuse the cache key layout. Make AC17 assert a stale residency id is
discarded. Close open question 5 as settled.

### D14. Defect. Ruling 4's held-twice statement is not in the docs or LLD impact

Plan lines 1043-1064 against ruling 4 at 1276-1279.

Evidence. Ruling 4 requires "the More row and the LLD state that an MPR series
is held twice on the local route". Neither User-facing documentation impact,
LLD impact nor AC21 says so.

Fix. Add the sentence to the `more.html:166` row, to `docs/lld/cache.md`'s
budget paragraph, and to AC21's observation.

### D15. Defect. The residency budget is checked after the whole series is already decoded

Plan lines 416-421, 440-446, 720, 747.

Evidence. The order is decode and convert each instance into a `DecodedFrame`,
then `group_volumes`, then the size check, then `construct`. That is
`frame_plane` per accepted instance before grouping, line 693. The decoded
frames already occupy the full volume size before the check runs. `construct`
then allocates a second copy while the staged encoded bytes are still held.
Peak linear memory is staged plus decoded plus volume, so at least twice the
budget, and wasm memory never shrinks. An over-budget series can trap on a
failed grow before it ever refuses `ResidencyExceeded`. "Before construct
allocates" is true but not what bounds memory.

Fix. Compute `Rows * Columns * count * bytes_per_voxel` from the parsed
headers before any decode, and refuse there. Either decode and place slice by
slice into the constructed volume, or state the peak as a multiple of the
budget and pin it in the budget test.

### D16. Defect. The size-gate citations are stale, and AC9 names a file that does not exist

Plan lines 336-347, 777-778, 908-909.

Evidence. At HEAD:

- `check_decode_exports` is at `scripts/pin_and_size_check.py:587` and
  `check_decode_size` at `:605`. The plan says `566-582` and `584-611`.
- `check_size` starts at `:778` and composes at `:801` and `:815`, not `:780`
  and `:796`.
- `accept_video_budget` is at `:906`, not `:885`. `--accept-video` is at
  `:1186`, not `:1165`.
- F-281's pre-write path scan gates every accept flag (`:1217-1226`), and the
  plan does not join `--accept-volume` to it.

AC9 says the render bytes live in `ci/wasm-size.json`. The record is
`ci/wasm-size-budget.json` (`pin_and_size_check.py:91`).

Fix. Re-cite against HEAD. Name `ci/wasm-size-budget.json` in AC9. Add
`args.accept_volume` to the path-scan condition and its `if ... and not
path_problems` guard, and say `check_volume_size` joins both return points of
`check_size`.

### S1. Smell. The `u64` export parameters need `BigInt`, and `study` has no source

Plan lines 368-372, 619-626.

Evidence. wasm-bindgen maps `u64` to a JS `BigInt`, and a `Number` argument
throws. `bulk.ts` shows the pattern (`StackFrameKey.series: bigint`,
`bulk.ts:136-140`). The message contract carries `series` and `index` as page
numbers, and no message carries `study`, which `volume_stage` takes.

Fix. Either make the export identities `u32`, or state that the worker
converts with `BigInt` and validates the range the way `writeStack` does
(`bulk.ts:157-159`). Name where `study` comes from or drop it.

### S2. Smell. `CAPACITY` 8 against a 3 by 3 layout of nine cells

Plan lines 357-360.

Evidence. `row_index` refuses viewport 8 and above (`canvas.rs:152-156`). The
layout picker offers nine cells (`page.html:908`). The plan has no row for a
ninth MPR cell.

Fix. Add a state row and a test in which the ninth MPR cell refuses by name
and keeps its stack view.

### S3. Smell. The licence posture of the volume module is not stated

Plan lines 856-899.

Evidence. The module links the same image codecs and `dicom-*` crates whose
notices F-202's open row is adding to `scripts/licence_check.py`'s closure
(`.claude/plans/F-202-design.md:3306-3321`). `packages/wasm/scripts/stage.mjs`
ships only `pkg` and `pkg-decode` (`stage.mjs:32-38`), so the volume module
is not an npm artefact. It is still served to users by the showcase. Whether
F-202's "every shipped wasm module's resolve" covers it decides whether
`licence_check.py` must walk `--features volume-worker`.

Fix. State that `stage.mjs` does not ship `pkg-volume`. Add the volume resolve
to the `_rust_shipped` queries (`licence_check.py:1302-1304`) under F-202's
extended rule, or record why a showcase-only module is outside it.

### S4. Smell. AC11 cannot fail for tier A on the software harness

Plan line 779.

Evidence. "On the harness's software adapter otherwise, the tier recorded
either way". A SwiftShader run (`offscreen-canvas.mjs:28-35`) typically
resolves tier B or C, so AC11 passes with no tier A draw at all.

Fix. Record AC11 as open evidence when the resolved tier is not A, and never
as passed, matching `CURRENT_SPRINT.md:65`'s rule for host-dependent
evidence.

### N1. Nitpick. `frame_plane` does not exist to be moved

Plan line 401.

Evidence. `git grep "fn frame_plane"` finds nothing. It belonged to the
superseded native route.

Fix. Say "a new `frame_plane`".
