# F-203 design review, pass 6

- Plan: `.claude/plans/F-203-design.md`, 1783 lines, read whole
- sha256: `17c7c8e261c6c086f1c02785fa018f892f4b1d28c8237c549a85b74fca5d657b`
- Branch: `sprint/s49`, HEAD `f0a168d6`, plan modified in the working tree
- Reviewer: independent adversarial design reviewer, read only
- Prior pass: `.claude/reviews/F-203-design-pass-5.md` (6 defects, 3 smells), plan sha256 `9f3a7bea...`
- No copy of the pass 5 plan text survives (HEAD holds an older version, `git diff HEAD` spans 1234 insertions), so the fix hunks were reviewed by reading the whole plan against every pass 5 topic
- Every ruling section at lines 1521 to 1783 was treated as binding, including "Lead rulings for design pass 5" at 1760-1783

## Counts

Defect 2, Smell 2, Nitpick 1. Verdict: not ready for implementation.

All nine pass 5 findings are closed. The two new defects are small and textual: the first-plane call order on tiers A and B, and two test rows still owned by a host test that cannot reach an adapter.

## Pass 5 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| N-D1 | Closed | One owner, the `LutChain`, on every tier, no host application (783-795, consumer map 982, AC7 1071). `pre_apply` at `graph.rs:588-593` and the `StoredRoute::PreApplied` arm at `graph.rs:3265-3268` verified with `sed -n`. The tier C sentence now cites `presentation.rs:46-51`, whose `chain` field is a `LutChain`. The tiers A and B byte 170 row is in the ocelli-render fixture (1399). The call order this mechanism needs is new finding P6-D1 |
| R-D6 | Closed | Pure `recovery_action(state: &DeviceState) -> RecoveryAction` with `Live`, `Rebuild`, `Unavailable` (1016, AC22 1086, Tests 1402). `DeviceState` (`gpu.rs:133-138`), public `DeviceLoss` fields (`gpu.rs:124-129`), `recovers_from` `pub const fn` (`caps.rs:152-157`) verified. `wgpu` is an ocelli-wasm dependency under `render-worker` (`Cargo.toml:86,119,243`), so the host test can name `DeviceLostReason` |
| R-D15 | Closed | `frame_plane -> Result<ImagePlane, VolumeError>` with no `DecodedFrame` (556-564), `group_planes(inputs: Vec<PlaneRecord>, budget_bytes: u64) -> Result<PlaneCandidate, VolumeError>` with the modality attributes on `PlaneRecord` (580-589), `Volume::assemble_planes` over a generalised `prepare` (594-600), `VolumeError::ResidencyExceeded { bytes, budget }` (593), fixture row 1396, Approach step 2, LLD count five (1450-1452). `prepare` at `lib.rs:896` reads only `frame.plane()` and `describe` (`lib.rs:896-925`), `NotOneVolume` at `lib.rs:211`, `bytes_per_voxel` at `lib.rs:63` verified |
| N-D6 | Closed | State row 1019, AC25 1089 inside the gate arm, Approach step 9 marked phase 2, AC26 1090 for the docs move, AC21 1085 points at both |
| P5-D1 | Closed | `function` key on `window` (884-886), `function: u32` on `volume_window` (496-497), the initial rule (774-781), LINEAR_EXACT row in AC7 and Tests 1402. One citation is wrong, nitpick P6-N1 |
| P5-D2 | Closed for AC2 and AC7 | Tiers A and B bytes in the ocelli-render `gate gpu` row (1399, AC7 1071, Verification 1287-1289, 1305-1307). `gate gpu` runs every `#[ignore]`d ocelli-render test with no file list (`bin/ocelli.sh:602-614,651`), so a new file joins it. The same unreachable-owner class remains for AC12 and AC16's oversize row, new finding P6-D2 |
| P5-S1 | Closed | `GRAPH_WGSL`'s `fs_main` and group 1 layout named (710-717, 1254-1256, 1399), `fs_main` at `graph.rs:788`, group 1 bindings 0 and 1 at `graph.rs:700-701`, `tier_b_fragment_module` at `graph.rs:895-896`, all-present mask for non-ortho uploads, `gate gpu` suites as regression. Inversion happens inside `lut_chain` (`shaders/voi.wgsl:167-168`), so a mask after `lut_chain` gives byte 0 under invert as the plan claims. AC9 tolerance clause at 1073 |
| P5-S2 | Closed | `#[cfg(all(feature = "volume-worker", any(test, target_arch = "wasm32")))]` with a wasm32-only submodule (462-469), matching `lib.rs:60-65` |
| P5-S3 | Closed | Tier C slot holds plane and mask (452-454), `volume_window` re-presents it (499-502, 887-888, 983), AC7 row "On a window message with no reslice call the tier C byte changes" |

## New findings

### P6-D1. Defect. The stated tiers A and B call order draws nothing on the first plane

Plan lines 739-743 (the per-frame sequence), 496-502, consumer map 982, Tests 1399 ("driven through `show_ortho`, `set_voi` and `tick`"), AC7 1071.

Evidence. The canvas table registers every viewport with `stack_pass()`, whose recorded `VoiParams` carry slope 1 and intercept 0 (`crates/ocelli-wasm/src/canvas.rs:341-352`), on `StoredRoute::PreApplied` (`canvas.rs:277-283`). `show_ortho` uploads through `upload_stored`, and the `PreApplied` decision runs `pre_apply(samples, voi.slope, voi.intercept)` with that recorded pair (`graph.rs:3265-3268`). The plan's sequence is "`show_ortho` when a new plane is uploaded, `set_voi` on a window change", and the ocelli-render fixture lists the calls in that order. If the first plane is uploaded before the first `set_voi`, the texture holds identity-rescaled values. The following `set_voi` with the series' slope 2 and intercept -1024 sees `rescale_changed` and, because `content == ContentKind::PreApplied`, sets `content_stale = true` ("The raw samples are gone", `graph.rs:2825-2836`). A stale viewport draws nothing (`graph.rs:4873-4879`, `viewport_is_stale` at `graph.rs:5101-5120`) until the next `show_ortho`. So the first plane of every cell, and the first plane after a series replace that changes the pair, stays blank until the user steps the index. The fixture written in the listed order reads byte 0 where 170 is required, which invites an implementer to "fix" the test rather than the order. The plan never says the series chain is set before the first upload.

Fix. State the order: on tiers A and B the worker calls `set_voi` with the series' `LutChain` before the first `show_ortho` of a viewport and again before the first `show_ortho` after a series replace, so `pre_apply` reads the series pair (`graph.rs:3265-3268`). A later `set_voi` changes only the window and function, never the pair, so it never marks the content stale. Write the ocelli-render fixture as `set_voi`, `show_ortho`, `tick`, and add one row that calls `show_ortho` before a pair-changing `set_voi` and asserts the viewport draws nothing until the next `show_ortho` (`graph.rs:2825-2836`), so the stale rule is pinned rather than discovered.

### P6-D2. Defect. AC12 and AC16's oversize refusal are owned by a host test that cannot reach `show_ortho` or an adapter

Plan lines AC12 1076 (test column), AC16 1080, Approach step 4 (1130-1131 lists AC12 and AC16 in the module's test code), Tests 1402.

Evidence. AC12's test is a "Worker-path test over `show_ortho` with an `OrthoImage` wider than the test adapter's limit", and AC16 asks for a volume.rs test per refusal including "`OrthoError::Upload` on an oversize plane". The volume.rs tests run on the host (`cargo test -p ocelli-wasm --no-default-features --features volume-worker`, 1282-1284). The graph they would call lives in `canvas.rs`, compiled only on wasm32 (`crates/ocelli-wasm/src/lib.rs:42-43`), and the canvas accessor and graph calls sit in the wasm32-only submodule (466). The limit comes from `ctx.device().limits().max_texture_dimension_2d` (`graph.rs:3159-3163`), which needs a device. So no host test can produce `OrthoError::Upload(UploadError::ExtentUnavailable)` through `show_ortho`. This is the P5-D2 class that the fix round closed for AC2 and AC7 only. The software-adapter browser row exists but is not where the plan puts the assertion.

Fix. Move the `show_ortho` oversize assertion to the ocelli-render `gate gpu` fixture as an `#[ignore]`d adapter test: an `OrthoImage` one texel wider than the device's `max_texture_dimension_2d` returns `OrthoError::Upload(UploadError::ExtentUnavailable)` and leaves the previous texture and the upload count unchanged (the `show_ortho` doc at `graph.rs:4124-4135`). Limit the volume.rs host test to the worker's own part: given that refusal value, the status reply names it, a refused ring event is pushed, and the cell's held plane is unchanged. Record the adapter row as open evidence where the run has no adapter, as 1305-1307 already does for AC2 and AC7.

### P6-S1. Smell. The tiers A and B mask hand-off has no named API, and the host test asserts a vector `show_ortho` never takes

Plan lines AC7 1071 ("the presence-mask vector handed to `show_ortho`"), Tests 1402, write set 1251-1256, 700-723.

Evidence. `show_ortho(&mut self, ctx, adapter, id, image: &OrthoImage)` takes no mask and no background mode (`graph.rs:4140-4146`). `present_plane`'s closure receives `&[f32]` of present samples only and refuses any `Absent` (`ortho.rs:49-64`), and `upload_stored` requires exactly `width * height` samples (`upload.accepts(samples)`, `graph.rs:3164`). The plan says a named plane "never passes the background mode" (720), so some caller-visible switch must exist on `show_ortho` or a sibling, but neither its signature, the placeholder written at an absent texel so the length check passes, nor the mask texture's upload path is named. An implementer can reasonably derive the mask inside `show_ortho` from the `OrthoImage`, and then no vector is "handed to `show_ortho`" and the host assertion has nothing to assert, or can add the switch to `present_plane` only and leave `show_ortho` refusing `PlaneIncomplete` on every oblique plane.

Fix. Name the surface: for example `show_ortho(ctx, adapter, id, image, background: Background)` with `Background::Refuse` for named planes and `Background::Mask` for obliques, `present_plane` in mask mode passing `width * height` samples with a stated placeholder at each absent texel plus a `&[u8]` presence mask, and the mask written to the new group 1 binding in the same upload. Replace the host-test clause with an assertion over what volume.rs actually chooses: `Background::Refuse` for every named plane and `Background::Mask` for an oblique.

### P6-S2. Smell. The ninth-cell refusal's mechanism is the wasm32-only canvas table, but its test is a host test

Plan lines 1017, AC23 1087, Approach step 4 (AC23 in the module's test code).

Evidence. The state row and AC23 give the mechanism as `CAPACITY` 8 and `row_index` refusing 8 and above in `canvas.rs` (`canvas.rs:25-42`, `:152-156`), compiled only on wasm32 (`lib.rs:42-43`). The test is a "Worker-path test over the capacity refusal" in the host-compiled volume.rs module. If the worker relies on the canvas table's refusal, the host test reaches nothing. On tier C the worker's own CPU canvas table has no stated capacity at all.

Fix. State that volume.rs holds its own per-cell table with the same `CAPACITY` 8 in the host-compiled part, refusing a ninth cell by name before any bind on every tier, and that the host test drives that guard. The canvas table's `row_index` refusal stays as the second line of defence on tiers A and B.

### P6-N1. Nitpick. Two `preview.rs` citations point at the wrong lines

Plan line 781 cites `preview.rs:2076-2078` for "a numeric window the page names with no function defaults to LINEAR". Those lines are the preset branch's `VoiFunction::Linear`. The numeric default is `request.window_function.unwrap_or(VoiFunction::Linear)` at `preview.rs:2088`. Line 777 cites `preview.rs:1067` for LINEAR when (0028,1056) is absent, which is a doc comment. The rule is `frame_voi_function` at `crates/ocelli-dicom/src/frame_presentation.rs:305-316`, which also refuses an unknown code rather than defaulting it. Fix: cite `preview.rs:2088` and `frame_presentation.rs:305-316`.

## Fixture recomputation

- Modality, PS3.3 C.11.1, output = m * SV + b with m = 2 and b = -1024: stored 100.5 gives `201 - 1024` = -823, 100 gives -824, 101 gives -822, 112 gives -800, 212 gives -600. Matches 1071, 1401, 1402. The value -823 is exact in `f32`, so `pre_apply` on tiers A and B and the chain on tier C agree.
- LINEAR, PS3.3 C.11.2.1.2.1, c = -823, w = 4: `c - 0.5` = -823.5, `w - 1` = 3. Lower edge `-823.5 - 1.5` = -825, upper edge `-823.5 + 1.5` = -822. x = -823: `((-823 + 823.5) / 3 + 0.5) * 255` = `(0.16667 + 0.5) * 255` = 170.0, byte 170. Inverted 85. x = -824 gives 85.0, byte 85. x = -822 is not above the upper edge, formula gives 255.0, byte 255. Matches. In `f32` the value lands within one ULP of 170, and both `display_index` (nearest, tie up, `colour.rs:554`) and the shader's `table_index` add-half-and-truncate give 170, so the GPU row is not tie sensitive.
- LINEAR_EXACT, PS3.3 C.11.2.1.3.2, `y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin`: x = c = -823 gives `(0 + 0.5) * 255` = 127.5 exactly, an exact tie. `display_index` sends a tie up, giving 128. The tier C colour channel store sends ties to even (`cpu.rs:1541-1563`), which also gives 128, so the row holds whichever store the raster uses. LINEAR at the same x gives 170, so the row rejects a hard-coded LINEAR. Matches the binding ruling. The plan keeps this row on tier C only, which is right, because an exact tie on the GPU would depend on `f32` evaluation order.
- Presence mask after `lut_chain`: inversion is inside `lut_chain` (`voi.wgsl:167-168`), so an absent texel reads 0 under the normal and the inverted window, and the present texel reads 170 and 85. A doubled modality reads `2 * -823 - 1024` = -2670, below the lower edge, byte 0, which the tiers A and B row rejects once P6-D1's order is fixed.

## Phase 1 completion

- Phase 1: AC1 to AC14, AC16 to AC24, AC25 (remote refusal inside the gate arm), AC21's phase 1 claim. AC11 and the `gate gpu` rows are open evidence off a real adapter.
- Phase 2: AC15, AC26, Approach step 9, the `dicomweb-viewer.ts` write set (1266-1269), the remote `mpr.mjs` section out of the gate arm.
- The phase 2 framing on `volume_stage` (`kind`, `boundary`) is inert for kind 0. Phase 1 can complete alone.

## Commands run

- `shasum -a 256 .claude/plans/F-203-design.md`, `git diff --stat HEAD -- .claude/plans/F-203-design.md`, `git log` over the plan path with `git show <c>:<path> | shasum` to look for the pass 5 version (not found)
- `sed -n` over `crates/ocelli-render/src/graph.rs` (455-460, 505-515, 580-600, 636-645, 675-700, 780-800, 885-900, 2725-2840, 3155-3166, 3255-3275, 3330-3352, 4110-4165, 4865-4900, 5100-5165), `ortho.rs:1-140`, `voi.rs:156-192`, `caps.rs:140-160`, `gpu.rs:118-138,436-438,565-571`, `colour.rs:540-575`, `cpu.rs:1538-1560`
- `grep -n` for `content_stale`, `viewport_is_stale`, `lut_chain(`, `invert` in `graph.rs` and `shaders/voi.wgsl`, and for `set_voi`, `show_ortho`, `.tick(` across `crates/ocelli-wasm/src`
- `sed -n` over `crates/ocelli-wasm/src/canvas.rs:270-290,341-353`, `lib.rs:35-70`, `Cargo.toml` wgpu lines
- `sed -n` over `crates/ocelli-volume/src/lib.rs` (55-70, 140-215, 555-660, 896-960, 1036-1044)
- `sed -n` over `examples/folder-viewer/src/preview.rs` (176-186, 1060-1072, 1670-1695, 2070-2140, 2570-2582), `crates/ocelli-dicom/src/frame_presentation.rs:290-340`, `crates/ocelli-viewport/src/presentation.rs:44-52`
- `sed -n 598,660p bin/ocelli.sh`
