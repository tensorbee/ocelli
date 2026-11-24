# F-203 design review, pass 5

- Plan: `.claude/plans/F-203-design.md`, 1685 lines, read whole
- sha256: `9f3a7beaf75b7bde0131dd7eaed792b0dbe2dc2965a89144b46db605eac85687`
- Branch: `sprint/s49`, HEAD `524534a9`, plan modified in the working tree
- Reviewer: independent adversarial design reviewer, read only
- Prior pass: `.claude/reviews/F-203-design-pass-4.md` (12 defects, 4 smells, 2 nits)
- Every ruling section at lines 1449 to 1685 was treated as binding, including
  "Lead rulings for design pass 4" at 1660-1685.

## Counts

Defect 6, Smell 3, Nitpick 0. Verdict: not ready for implementation.

Four pass 4 defects stay open (R-D6, R-D15, N-D1, N-D6). Two new defects and
three new smells. Fourteen of the eighteen pass 4 findings are closed.

## Pass 4 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| R-D1 | Closed on mechanism | Presence mask after the LUT on A and B, post-`raster_into` on C, named-plane guard kept (plan 676-694), `ocelli-render/src/ortho.rs` and `graph.rs` in the write set (1188-1192), ocelli-render fixture row (1329). Evidence placement is new finding P5-D2, shader naming is P5-S1 |
| R-D2 | Closed | `UploadError::ExtentUnavailable` at `graph.rs:511-512` named at 706, AC12 1030, OQ2 1412. Verified with `sed -n 500,520p crates/ocelli-render/src/graph.rs` |
| R-D6 | Open | See below. The "pure" function is specified as calling the async, adapter-bound `GpuContext::recover`, and the host test is asked to assert the recovery and the re-shown plane |
| R-D12 | Closed | `VOLUME_WORKER` constant, `/volume-worker.js` through `worker_script_reply`, csp doc line, route test (402-413, 1170-1173). Verified `serve.rs:60-61`, `:823-828`, `:841-853`, `:6250-6270`, `csp.rs:58-68`. The page policy keeps `script-src 'self'` as the worker fallback, so the new path needs no page CSP change |
| R-D15 | Open | See below. `group_planes` is named, but its plane-only candidate has no entry into `prepare` or `Volume::assemble`, `ResidencyExceeded` does not exist, and `frame_plane` still builds a `DecodedFrame` with samples before any decode |
| N-D1 | Open, reopened as a double application | See below. The host transform the fix added is applied a second time by the graph's own `PreApplied` upload on tiers A and B |
| N-D2 | Closed | Per-frame sequence `show_ortho`, `set_voi`, `tick`, presented after tick (710-720), `pub(crate)` accessor in `canvas.rs` in the write set (1162-1163). `graph.rs:2734` `set_voi`, `:4140` `show_ortho`, `:4663` `tick` verified |
| N-D3 | Closed | `window` message and `volume_window` export (488-491, 736-741, 843-846). The missing VOI function on that carrier is new finding P5-D1 |
| N-D4 | Closed | `test` arm line and host clippy line (419-424), focused check (1217-1220). `bin/ocelli.sh:178-186` verified |
| N-D5 | Closed | Patches in `setUp` and `main()`, planted record, accept tests, presence rule, graph-check test (384-394, AC10). `test_pin_and_size_check.py:486`, `:537-563` and `pin_and_size_check.py:613`, `:728-736` verified |
| N-D6 | Open | Claims are split (1285-1303, 1347-1348, 1371-1372, 942, AC21 1039, AC15 1033, 1087-1088, 1202-1205). Phase 1's "remote route refused by name" has no mechanism, state row, AC or test, and no Approach step builds phase 2. See below |
| N-D7 | Closed | `resize` message (846-849), state row 958, AC24 1042. `canvas.rs:98-114` takes the `OffscreenCanvas` the worker script retains from `stage`, so the message needs no canvas key |
| N-S1 | Closed | `frame_plane` takes extracted values, attribute read in `volume.rs` (541-554) |
| N-S2 | Closed | `volume_alloc`, `volume_bulk_ticket`, `volume_stage`, `volume_release_bulk` and `SessionVolumeExports` (501-510) |
| N-S3 | Closed | `volume_construct(series, viewport)` with the no-double-count rule (485-488, 616-617) |
| N-S4 | Closed | `not(feature = "volume-worker")` on the `cpu_resize` cfg and the absence check (379-383, AC14). `lib.rs:45-52` verified |
| R-N1 | Closed | `:1189,1194` at AC9 1027, `page.html:11249` at 269 and 515 |
| N-N1 | Closed | 462-463 |

## Findings

### N-D1 (reopened). Defect. The modality transform is applied twice on tiers A and B

Plan lines 744-754, 749-750, AC7 1025, Tests 1332.

Evidence. Every viewport the canvas table registers is `StoredRoute::PreApplied`
(`crates/ocelli-wasm/src/canvas.rs:277-283`). For that route `upload_stored`
does not upload the caller's samples as given. `route_upload_decision` returns
`UploadContent::PreApplied { staged: pre_apply(samples, voi.slope,
voi.intercept) }` (`crates/ocelli-render/src/graph.rs:3265-3267`), and
`pre_apply` runs `ocelli_pixel::modality` on every sample
(`graph.rs:588-593`). `voi` is the pass's recorded chain, which `set_voi`
replaces with the full `VoiParams::from_chain(chain)` including slope and
intercept (`graph.rs:2818`). Only the uniform is written with identity
(`graph.rs:2786`, `:1738`), which is the line the plan cites as if it covered
the upload. So the graph already applies stage 1 on tiers A and B from the
chain given to `set_voi`. With the plan's host application on top, a chain
built from the series' slope 2 and intercept -1024 turns the fixture's -823
into `2 * -823 - 1024` = -2670, byte 0 under the AC7 window instead of 170.
`set_voi` with a changed pair also marks the content stale (`graph.rs:2825-2836`).
The plan never says what modality the `LutChain` handed to `set_voi` through
`volume_window` carries. The AC7 host test asserts 170 on the tier C raster
only, so this double application reaches no test. The tier C sentence cites
`StoredRoute::PreApplied` and `voi.rs:231-234`, which are graph concepts that
tier C's `Presentation` (`crates/ocelli-viewport/src/presentation.rs:46-51`,
a `LutChain`) does not use.

Fix. Choose one owner per tier and state it. Either upload stored samples and
let the graph's `PreApplied` route apply the series' `ModalityTransform` from
the chain `volume_window` passes to `set_voi`, with no host application on A
and B, or keep the host application and require that the `LutChain` built for
`set_voi` and for the tier C `Presentation` carries an identity
`ModalityTransform` (`ModalityTransform::new(None, Some(1.0), Some(0.0))`).
The probe applies the series transform once in either case. Add the tiers A
and B byte 170 assertion to the ocelli-render GPU fixture of P5-D2 with slope 2
and intercept -1024, so a second application reads byte 0 and goes red. Drop
the `StoredRoute` citation from the tier C sentence.

### R-D6 (open). Defect. The recovery policy is called pure but is specified as the impure, adapter-bound recovery

Plan lines 971, AC22 1040, Tests 1332, Approach 1073-1074.

Evidence. The text says "The recovery policy is a pure function over
`DeviceState` ... it calls `GpuContext::recover` (`gpu.rs:437`) ...
re-attaches the cell surfaces through the canvas-table accessor, and re-shows
each cell's current plane". `recover` is `pub async fn recover(&mut self,
adapter: &ResolvedAdapter)` (`crates/ocelli-render/src/gpu.rs:437`), which
needs a live `GpuContext` and a real adapter. The canvas-table accessor lives
in a module compiled only on wasm32 (`crates/ocelli-wasm/src/lib.rs:42-43`).
A host test cannot construct either, so AC22's host test "asserting the
refusal, the recovery and the re-shown plane" cannot be written. What a host
test can drive is a decision over the fabricated loss: `DeviceLoss` has public
fields (`gpu.rs:124-129`), and `caps::recovers_from` is a `pub const fn` over
the reason (`crates/ocelli-render/src/caps.rs:152-157`).

Fix. State the split. A pure `recovery_action(state: &DeviceState) ->
RecoveryAction` in volume.rs returning one of `Live`, `Rebuild` or
`Unavailable` through `caps::recovers_from`, host-tested with a fabricated
`Unknown` loss (expects `Rebuild`) and a fabricated `Destroyed` loss (expects
`Unavailable`), plus a host-testable re-show list (the cells and their held
planes, each with a bumped generation) computed from the residency table
alone. A wasm32-only driver calls `recover`, re-attaches and re-shows, and
that path is the open evidence. Rewrite AC22's test column to assert only what
the pure parts return.

### R-D15 (open). Defect. The header-only grouping has no API into assembly, and `frame_plane` still needs samples

Plan lines 541-559, 560-583, consumer map 933-934, LLD 1379-1383, write set 1185-1186.

Evidence.
- The plan says `group_planes` "returns a plane-only candidate that feeds the
  same `prepare` the decoded candidate feeds (`lib.rs:573-574`), so
  `Volume::assemble`'s named refusals run unchanged", and the consumer map
  says "then `Volume::assemble` with one `Volume::place` per decoded slice".
  `prepare` is private and takes `&VolumeCandidate`
  (`crates/ocelli-volume/src/lib.rs:896`), and `Volume::assemble` is
  `pub fn assemble(candidate: VolumeCandidate)` (`lib.rs:569`), whose slices
  are `SliceEvidence { frame: DecodedFrame }` (`lib.rs:99-129`). A plane-only
  candidate is not a `VolumeCandidate`, so no named public function assembles
  it. `prepare` reads only `frame.plane()` and `frame.description()`
  (`lib.rs:900-935`), so the refactor is feasible, but it is unnamed while
  the LLD line says the assemble contract stays unchanged (1382-1383).
- `ResidencyExceeded`, which `group_planes` is said to refuse inside
  ocelli-volume, exists nowhere in the tree (`grep -rn ResidencyExceeded
  crates/` finds nothing), and the budget it compares against is
  `VOLUME_RESIDENCY_BYTES` in ocelli-wasm, so the function needs the budget as
  a parameter and a new error variant, neither named.
- The plane-only record is an `ImagePlane` plus a `StoredPixelDescription`,
  and neither carries Rescale Slope or Intercept, yet `group_planes` "checks
  the group's slices agree on the modality transform".
- `frame_plane` is still specified to build `DecodedFrame::new(description,
  plane, samples)` (545-549) and the consumer map gives its output as a
  "`DecodedFrame` per instance" running "before grouping" (933). Before
  grouping no slice has decoded, so there are no samples.
- No ocelli-volume fixture row exists for `group_planes` (Tests 1322-1335),
  which pass 4's fix and the pass 4 ruling at 1677-1680 both asked for.

Fix. Name the signatures: `frame_plane(...) -> Result<ImagePlane,
VolumeError>`, with no `DecodedFrame` on the worker path because
`Volume::place` takes the decoded bytes (`lib.rs:638`).
`group_planes(inputs: Vec<PlaneRecord>, budget_bytes: u64) ->
Result<PlaneCandidate, VolumeError>`, where `PlaneRecord` carries the
`FrameOfReferenceUid`, `ImagePlane`, `StoredPixelDescription` and the
instance's `ModalityTransform` attributes, and a public
`Volume::assemble_planes(candidate: PlaneCandidate) -> Result<Volume,
VolumeError>` over a `prepare` generalised to read plane and description,
with `VolumeCandidate` and `Volume::assemble` unchanged. Add the new
`VolumeError::ResidencyExceeded { bytes, budget }` variant. Add an
ocelli-volume fixture row: the AC1 records grouped and assembled through the
plane-only path give the same `dims`, `spacing`, origin and `order` as
`Volume::construct`, a two-orientation input refuses `NotOneVolume`, a record
set one byte over the budget refuses `ResidencyExceeded`, and disagreeing
slopes refuse by name. Update the LLD count of new functions.

### N-D6 (open). Defect. Phase 1's remote refusal is claimed but has no mechanism, row or test

Plan lines 1285-1303, 974, AC15 1033, AC21 1039, Approach 1046-1106.

Evidence. Each phase 1 tier row now says "the remote route refused by name
until phase 2". No state row covers a DICOMweb cell entering an MPR mode in
phase 1 (the only remote row, 974, is phase 2 behaviour), no AC asserts the
refusal, and no `mpr.mjs` row in the gate arm exercises it. If phase 1 closes
alone, the claim that sits in three tier rows is unverified and the page's
behaviour on a remote cell is unspecified: it could stage nothing and hang,
or post the one selected instance and refuse `TooFewSlices`. The ruling at
1681-1683 also asks that each phase 2 Approach step be marked. No Approach
step builds the phase 2 series retrieval in `dicomweb-viewer.ts` or its page
wiring at all.

Fix. Add a phase 1 state row and an AC: on a DICOMweb-sourced cell an MPR
mode refuses by name in the page before the volume module loads, the cell
keeps its stack view, and no `bytes` message is sent, with an `mpr.mjs` row
inside the gate arm, removed when phase 2 lands. Add an Approach step marked
phase 2 for the series retrieval and its remote page wiring, and a phase 2 AC
or AC21 clause for the docs move from "phase 2" to available.

### P5-D1. Defect. The window carrier has no VOI LUT function, so the MPR window function is undetermined

Plan lines 488-491, 736-744, 843-846, 801, AC7 1025.

Evidence. The `window` message keys are `{ kind, id, generation, series,
viewport, centre, width, invert }` and `volume_window(handle, viewport,
centre, width, invert)` takes no function. The stack route carries one: an
explicit file window keeps the file's VOI LUT Function (0028,1056)
(`examples/folder-viewer/src/preview.rs:1675-1680`), a numeric window
defaults to LINEAR unless the request names another
(`preview.rs:2076`), and the automatic window is drawn under LINEAR_EXACT
(`preview.rs:2098-2100`, `page.html:13599-13601`). The page already offers
`linear`, `linear_exact` and `sigmoid` (`page.html:3500`). The plan says the
plane's initial window is sorted slice 0's file window or "the automatic
window the stack route already uses", and that "the synced window is reused
unchanged" (801), but neither the function of that file window nor the
automatic window's LINEAR_EXACT can reach the worker. An implementer will
hard-code LINEAR, which draws a file declaring LINEAR_EXACT or SIGMOID, and
every automatic window, with the HLD section 18.3 divergence the project's
first worked example names, and a synced window from a stack cell draws
differently in the MPR cell.

Fix. Add a `function` key (LINEAR, LINEAR_EXACT, SIGMOID) to the `window`
message allowlist and a `function: u32` parameter to `volume_window`. State
the initial function: sorted slice 0's VOI LUT Function when its file window
is used, LINEAR when the element is absent (PS3.3 C.11.2.1.3), and
LINEAR_EXACT for the automatic window, as the stack route does. Add one
LINEAR_EXACT row to the AC7 worker-path fixture with its hand value (window
centre -823, width 4, PS3.3 C.11.2.1.3.2, `y = (x - c) / w + 0.5` times 255,
x = -823 gives 127.5 and byte 128 through `display_index`), which rejects a
hard-coded LINEAR that gives 170.

### P5-D2. Defect. The tiers A and B background and window bytes are assigned to a host test that cannot reach a GPU

Plan lines AC7 1025 (test column), AC2 1020, Tests 1332, 1329.

Evidence. AC7's test is the "worker-path test in the volume.rs test module
over the tier C raster bytes and the tiers A and B mask path, the background
corner bytes under a normal and an inverted window on every tier", and the
Tests worker-path row repeats it. The volume.rs tests run on the host through
`cargo test -p ocelli-wasm --no-default-features --features volume-worker`
(1217-1220). The graph they would draw through is in `canvas.rs`, compiled only
on wasm32 (`lib.rs:42-43`), and a GPU byte needs an adapter. ocelli-render's
adapter tests are `#[ignore]`d and run by `bin/ocelli.sh gate gpu` only
(`bin/ocelli.sh:601-652`, `crates/ocelli-render/tests/graph_voi.rs:9-10`),
which the plan never names. So the tiers A and B rows of AC2 and AC7 have no
runnable owner in the place the plan puts them.

Fix. Move the tiers A and B byte assertions to the new ocelli-render fixture
(1329) as `#[ignore]`d adapter tests run by `gate gpu`, reading back the
corner byte 0 and the present byte (170 under the normal window, 85 under the
inverted one, with slope 2 and intercept -1024 per N-D1) through
`show_ortho`, `set_voi` and `tick`. Record them as open evidence where the run
resolves tier C. Limit the volume.rs host test to the tier C bytes and to the
presence mask vector it hands to `show_ortho`.

### P5-S1. Smell. There is no plane shader: the mask changes the shared stack fragment

Plan lines 686-688, 1191-1192, 1210-1211.

Evidence. The plan writes "the plane shader in `crates/ocelli-render/src/graph.rs`".
`show_ortho` uploads through `upload_stored` into the stack texture
(`graph.rs:4140-4158`) and draws with the one stack fragment `GRAPH_WGSL`
(`graph.rs:681-863`), which `tier_b_fragment_module` composes for both tiers
(`graph.rs:896`) and every stack viewport uses. A per-texel mask as a new
group 1 binding changes the bind group layout of every stack pipeline,
including those the `graph_voi`, `voi_shader` and oracle `gpu_candidate`
suites draw, and grows the shipping render module, whose record AC9 holds.
An implementer told to edit "the plane shader" may not see that blast radius.

Fix. Name `GRAPH_WGSL`'s `fs_main` and its group 1 layout as the change,
state that a non-orthographic stack upload binds an all-present mask (or that
absent is encoded in the existing `R32Float` texel, for example as NaN tested
before `lut_chain`, which needs no new binding), and list the existing
`gate gpu` suites as the regression for it. AC9's record stays unchanged only
while the growth is inside its 5 percent tolerance, which the size check
reports.

### P5-S2. Smell. volume.rs has no stated cfg, and the reasonable one makes its host tests compile nowhere

Plan lines 460-461, 1068-1077, 1217-1220.

Evidence. The plan never states the `mod volume` cfg. `volume.rs` reaches the
graph through the canvas accessor, and `canvas` is
`#[cfg(all(target_arch = "wasm32", feature = "render-worker"))]`
(`lib.rs:42-43`). Copying that cfg, the obvious choice for a module that calls
the canvas table, makes every AC3, AC4, AC6, AC7, AC8, AC12, AC13, AC16, AC22,
AC23 and AC24 host assertion compile in no `test` arm line, which is the
N-D4 gap by another route. The video module shows the working pattern: a pure
state machine under `any(test, target_arch = "wasm32")` with the web-sys glue
wasm32 only (`lib.rs:60-65`).

Fix. State `#[cfg(all(feature = "volume-worker", any(test, target_arch =
"wasm32")))] mod volume` with the canvas-accessor, `OffscreenCanvas` and
`recover` calls in a wasm32-only submodule, and the parse, assemble,
residency, probe, facts, tier C raster-into-bytes and recovery decision in
the host-compiled part.

### P5-S3. Smell. A window change on tier C has no path

Plan lines 488-491, 843-846, AC7 1025.

Evidence. `volume_window` "updates the window uniform through `set_voi`
(`graph.rs:2734`) and redraws on the next tick without a re-reslice". Tier C
has no graph and no uniform. `present_cpu_plane` takes the window in its
`Presentation` and the plane as an `OrthoImage` on every call
(`crates/ocelli-render/src/ortho.rs:108-136`). Nothing in the plan says the
tier C slot keeps its last `OrthoImage` and its presence mask, so an
implementer following the text either does nothing on tier C or re-reslices,
which the window message forbids.

Fix. State that each tier C slot holds its last plane and presence mask, and
that `volume_window` on tier C rebuilds the slot's `Presentation` and re-runs
`present_cpu_plane` over the held plane. Add a tier C row to the AC7
worker-path test asserting the byte changes on a window message with no
reslice call.

## Fixture recomputation

- AC2 second plane, origin `(0.8, 0, 10)`, row `(1,0,0)`, column `(0,0,1)`,
  4 by 3, `column_mm` 1.6, `row_mm` 10. Pixel (c, r) at `(0.8 + 1.6c, 0, 10 + 10r)`.
  Pixel (0,0) index `(0.5, 0, 1)`, value `(100 + 101) / 2` = 100.5. Column 3 is
  at x = 5.6, past the last voxel centre x = 4.8. Row 2 is at z = 30, past
  z = 20. Six samples are `Absent` (three in column 3, four in row 2, one
  shared). Matches plan 1025.
- Modality, PS3.3 C.11.1: `100.5 * 2 - 1024` = -823. Stored 100 gives -824,
  stored 101 gives -822, stored 112 gives -800, stored 212 gives -600.
  Matches 1025, 1026 and 1331.
- LINEAR, PS3.3 C.11.2.1.2.1, c = -823, w = 4: lower edge `c - 0.5 - (w - 1)/2`
  = -825, upper edge `c - 0.5 + (w - 1)/2` = -822. x = -823 gives
  `((-823 + 823.5)/3 + 0.5) * 255` = 170.0, byte 170. x = -824 gives 85.0,
  byte 85. x = -822 is not above the upper edge, so the formula gives
  `(1.5/3 + 0.5) * 255` = 255.0, byte 255. Matches.
- Presence mask, applied after the LUT: absent samples read 0 under the normal
  window and 0 under the inverted window. The present sample reads 170 normal
  and `255 - 170` = 85 inverted. The plan states the absent byte but not the
  inverted present byte, which P5-D2's fix adds. A mask applied before the
  LUT, or a stored substitute, gives a byte that depends on the window, and
  under invert a low substitute gives 255, so the inverted corner row rejects
  it.
- The tier A and B figures hold only with one modality application. With the
  graph's `pre_apply` on top of the host's (N-D1), the present sample is
  -2670 and byte 0, indistinguishable from background.

## Phase 1 completion

Acceptance rows by phase:

- Phase 1: AC1, AC2, AC3, AC4, AC5, AC6, AC7, AC8, AC9, AC10, AC11 (open
  evidence off tier A), AC12, AC13, AC14, AC16, AC17, AC18, AC19, AC20, AC21
  (phase 1 claim), AC22 (real-device path open evidence), AC23, AC24.
- Phase 2: AC15 only.
- Missing: a phase 1 row for the remote refusal the tier rows claim, and a
  phase 2 row or AC21 clause for the docs update when the remote route lands
  (N-D6).

Phase 1 can complete alone once N-D6's refusal row exists. The ABI framing of
phase 2 (`kind` and `boundary` on `volume_stage`) is inert for kind 0, the
remote `mpr.mjs` section is out of the gate arm (1087-1088, 1333), and
`dicomweb-viewer.ts` is phase 2 only (1202-1205).

## Commands run

- `shasum -a 256 .claude/plans/F-203-design.md`
- `git diff HEAD --stat -- .claude/plans/F-203-design.md`
- `sed -n` over `crates/ocelli-render/src/ortho.rs:1-140`,
  `crates/ocelli-render/src/graph.rs` (440-530, 580-600, 655-900, 1700-1745,
  1825-1845, 2725-2860, 3120-3290, 4115-4165, 4655-4670, 5215-5235),
  `crates/ocelli-render/src/voi.rs:215-260`, `gpu.rs:124-138,409-450`,
  `caps.rs:140-160`, `cpu.rs:262-372`
- `sed -n` over `crates/ocelli-wasm/src/lib.rs:35-110`, `canvas.rs:25-115,150-158,270-290,341-353`,
  `session.rs:1676-1760`, `crates/ocelli-volume/src/lib.rs` (60-150, 470-478,
  565-660, 896-945, 1025-1050)
- `sed -n` over `examples/folder-viewer/src/serve.rs` (58-62, 820-855, 932-982,
  6248-6272), `csp.rs:55-70`, `preview.rs:1670-1680,2070-2104`,
  `render-worker.js:366-376`, `packages/core/src/bulk.ts:136-175`,
  `packages/core/offscreen-canvas.mjs:145-148`
- `sed -n` over `bin/ocelli.sh` (170-195, 325-340, 440-470, 598-655),
  `scripts/pin_and_size_check.py` (88-100, 585-615, 725-742, 1185-1232),
  `scripts/decode_graph_check.py` (230-260, 415-445)
- `grep -n` for `worker_policy`, `ResidencyExceeded`, `recover(`,
  `group_planes`, `wasm32\|cfg(`, `LINEAR_EXACT\|SIGMOID` across the plan and
  the tree, and `def test`, `def setUp`, `def main` in the two script suites
