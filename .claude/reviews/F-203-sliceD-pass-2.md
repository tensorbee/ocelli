F-203 slice D, pass 2: 9 defects, 6 smells, 4 nitpicks.

Verdict: not clean.

Reviewed HEAD 534cef71 (fix round 1) in `ocelli-wt/f203c`, diff `6cd9ea35..HEAD`, against `.claude/reviews/F-203-sliceD-pass-1.md`, "Lead rulings after slice D review pass 1" and "Lead ruling on the named plane's still index" in `.claude/plans/F-203-design.md`, and the plan's message contract section. This is a review only and nothing was fixed. Every mutation was applied in place, run and restored with `git checkout`. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/` directories two gates wrote at the worktree root were removed (N4).

Browser evidence came from scratch Playwright scripts driving the release viewer (rebuilt with `bin/ocelli.sh wasm-volume`, `cargo build --release -p ocelli-folder-viewer` and the core build) over three synthetic series written by pydicom into the reviewer's own scratch directory: series 1, 20 axial slices of 48 columns by 32 rows, IPP z = 5k, Instance Number k+1, one file window 40/400. Series 2, the same grid with Instance Number ascending while IPP z descends, (19-k)*5, and file window centre 40+k per slice. Series 3, a sagittal stack in the same frame. Stored values are 1024 + 10*column + 20*k with intercept -1024, so a probe value names its slice. The viewer was stopped by the PID it printed.

The headless run resolved tier C (`gpu: 0` in the bind reply). Tiers A and B could not be exercised: with `--enable-unsafe-webgpu --use-angle=metal` the worker realm has an adapter, but the bind did not answer within 20 s, and an earlier run ended in "The volume route refused: decode." (S2).

## Defects

**D1. `page.html:15146-15148` with `volume-worker.js:790-795`. The page never adopts the construct reply's extents, so D8 is not closed and named planes no longer move.**
- `volume_extents` returns a `Uint32Array` through wasm-bindgen (`pkg-volume/ocelli_wasm.d.ts:294`). The worker posts it as is. The page keeps it only when `Array.isArray(reply.extents)`, which is false for a typed array, so `mprExtents` is always null.
- Observed on every entry: `extents: null`. A sagittal entry opens at index 0, not `floor(48 / 2) = 24`. `showIndex(sagittal cell, 30)` and `showIndex(…, 50)` both send index 0, and a wheel step on a coronal cell leaves `mprIndex` at 0. Before this round a named plane at least scrolled. Now scroll, the scrubber, the arrow keys and the wheel do nothing on any named plane.
- The tests miss it because both stubs answer a plain array (`volume-worker.test.ts:245-248`, `page-volume.test.ts:542`, `:591`). Mutation M3c, forcing `mprExtents` to null, stays green.
- **Fix.** Convert in the worker (`Array.from`) so the reply is plain data as the worker's header promises, or accept a typed array at the page. Make the stub return a `Uint32Array`.

**D2. `page.html:14863-14893`. A mode change between MPR planes sends no plane, so the cell keeps drawing the previous plane under the new label.**
- `volumeSetMode`'s MPR branch lost `vp.mprPlaneDirty = true` in this round. It sets the mode and the index and calls `volumeSchedule()`, and the flush has nothing to send.
- Observed: coronal, then Sagittal in the select. The only message in 2 s is the frame's `status` drain. `mprFacts` stays the coronal plane's (48 by 20, R L H F), and the screenshot shows the coronal plane under "Plane Sagittal". The same holds for axial to coronal and to oblique: the oblique cell kept the axial facts until a scroll drew it.
- A labelled plane showing a different plane's pixels is this sprint's defect class. Mutation coverage: M3b, removing the centre start in this branch, stays green, so no test drives a mode change on an MPR cell.
- **Fix.** Mark the plane dirty and clear `mprFacts` on every mode change, with a row that a mode change sends one plane message of the new mode.

**D3. Pass 1 D4 is not closed in the browser. The MPR branches of `paintEdges`, `paintOverlays` and `paintScale` exist but nothing calls them on entry, on a facts reply or on a mode change.**
- `volumePlaneReply` calls only `volumeLayout`. `volumeEnterCell`, `volumeSetMode` and `syncStage` do not repaint the edges or the corners.
- Observed on a coronal cell whose facts say R, L, H, F: the edges read R, L, A, P, the bottom left corner reads "Image 1 / 20, Instance 1, Thickness 5 mm", and the 10 mm scale bar stays. The same after a click on the cell and after a wheel step. Calling `paintEdges` and `paintOverlays` by hand from the console gave R, L, H, F, empty corners and a hidden scale bar, so the branches are right and only the call is missing.
- The page-volume rows call the painters directly (`page-volume.test.ts:246`, `:273`, `:297`), so the wiring has no test.
- README's new sentence, "the cell's orientation letters and its corner window line are the plane's own, from the worker's facts reply", is false today.
- **Fix.** Repaint the edges, the overlays and the scale on entry, on each accepted facts reply, on a mode change and on leave. Add a row that drives a facts reply and reads the DOM letters.

**D4. Pass 1 D9 is closed for the drag origin and the window list, not for the corner the reader sees.**
- `dragWindow` reads `mprWindow` (observed origin 59/400 on series 2) and `activeRow` answers -1. Those parts are closed.
- The corner is not repainted (D3's cause). Observed on series 2 with a stack override of 300/100: the coronal plane was drawn at 59/400 (sorted slice 0's file window, AC7) and the corner read "WW 100 WL 300 manual". Without an override the stack showed "WL 43" on Instance 4 and kept it beside a plane drawn at 59. After the Soft tissue preset the facts confirmed 40/400 and the corner still read "WW 100 WL 300 manual".
- A label that disagrees with the pixels is the case pass 1 D9 named.
- **Fix.** D3's repaint closes it. Add a browser or harness row that the corner text equals the facts window after entry and after a preset.

**D5. Pass 1 D5 is partly open. The pointer guard exempts `probe`, and in this viewer Probe is a mark tool.**
- `page.html:9381` refuses `isDraw(mode) && mode !== "probe"`. `DRAW` lists `probe`, and pointer up adds `{ type: "probe" }` to `noteKey(displayedImage(vp))` (`page.html:9640`), a TID 1500 mark ("Save marks writes it as TID 1500", `page.html:1324`). The value readout on hover is `pointReadout`, not this tool.
- Observed: Probe chosen in stack mode, the cell switched to coronal, one click on the plane. The note count went from 0 to 1, on the acquired frame. Length, Text, Rect, Spline and the region window each refused by name with the count unchanged.
- `setTool` refuses `probe` on an MPR cell, so the two guards disagree. Mutation M1b, removing the exemption, stays green.
- **Fix.** Refuse `probe` at pointer down like the other mark tools, with a row.

**D6. Pass 1 D8's acquired half is open. The acquired still index is the stack position, sent as the volume's spatial slice index.**
- The ruling: the acquired plane "starts at the volume slice that holds the cell's current stack image, found through the staged stack positions". `volumeStagedPosition` returns the dense stack position. `parse_request` passes it to `named_plane(volume, Acquired, index)`, and the volume's slice axis is in spatial order (`volume.rs:1050-1060`).
- Observed on series 2: stack image `b03.dcm` (Instance 4, z = 80). Acquired entry sent index 3, and the probe at column 0 answered value 320 at patient z = 15, which is Instance 17. The plane opens 13 slices away from the image the reader left, with no sign of it.
- The same mapping drives scrolling, so the acquired plane also steps opposite to the stack's direction on such a series.
- **Fix.** Have the worker answer the volume slice for each stack position, on the construct reply or by mapping the acquired index from the stack position, and add a row over a reversed series.

**D7. `page.html:6351-6378`, `:15100-15115` and `:14944-14948`. A series replace in an MPR cell overwrites the new series' remembered position and opens on the old series' index. This judges the implementer's second note against the plan.**
- `mprStackIndex` is set once at entry and never updated on a replace. `loadSeries` shows the new series at its remembered position. Then `volumeStartIndex` for the acquired plane, and `volumeLeaveCell` for a named plane, write the old series' index into `viewIndex` and into `positions` for the new key.
- Observed: series 2 remembered at 9, series 1 at 4. Acquired on series 1, then series 2 replaced in the cell: the acquired plane opened at 4 and `positions` for series 2 became 4.
- The plan's compatibility rule keeps S46 to S48 workflows unchanged, and the D8 ruling defines the acquired start as the cell's current stack image. After a replace that is the new series' image. The note is accurate about the behaviour, but the behaviour does not meet the plan.
- **Fix.** On a replace, take `mprStackIndex` from the new series' shown position before the re-stage, and never write it into another series' `positions` entry.

**D8. S4 is only partly met. The trap recovery leaves a dead cell on a mode change and a stale refusal over a restored plane.**
- Closed: every MPR cell, the hidden one included, showed the named fault, and no respawn ran until a use.
- A Plane select change after a trap does not respawn. `volumeSetMode`'s MPR branch never prepares, and the flush skips a cell with no residency. Observed: worker still null and the fault shown 2.5 s after Coronal to Axial. The comment at `page.html:15398-15400` says a mode change respawns.
- After a scroll respawned the worker and redrew the plane (residency 1, facts present), the fault "The volume worker hit a trap, so this cell's plane stopped. Use the cell again to restart the volume route." stayed displayed over the live plane. The same happened on the hidden cell when the layout showed it again. `volumePrepareCell` never calls `hideFault`. See `shot-trap-after-scroll.png` in the reviewer's scratch directory.
- **Fix.** Prepare an MPR cell with no residency on a mode change, hide the fault once a prepare starts, and add rows for both.

**D9. `page.html:15173-15209`. The plane box is fitted to the hidden stack image's frame, so a layout change or a window resize leaves the plane at its old size.**
- `volumeLayout` measures `vp.dom.frame`. That is the stack image's fitted box (968 by 645 for a 48 by 32 grid), not the cell. While the stack stage is hidden nothing re-lays it.
- Observed: axial in cell 0 of a 2 by 1 layout, then 1 by 1. The frame and the plane stayed 483 by 322 at the cell's top left, the top letter was clipped, and no `resize` was sent. A browser resize to 1000 by 800 also sent nothing. `shot-layout.png` in the scratch directory.
- This is part 2's code, not this round's, but pass 1 missed it and AC24's resize row depends on it.
- **Fix.** Lay out the plane against the cell's own box and re-run `volumeLayout` on layout and window resize, with a browser row.

## Smells

**S1. S3 is met in shape and not in tests.**
- Observed with the MPR preset: at most one `status` drain per animation frame, no message at all in 1.5 s idle, and no timer left in the worker.
- Mutation M7, removing the frame's drain, stays green.
- The drain runs only in frames with scheduled work. A window commit from the list or a preset goes out through `volumeSendWindow` directly and schedules nothing, so its presented event waits in the ring for the next scheduled frame, and the probe readout is not re-asked until then.

**S2. `volume-worker.js:720-738`. A bind rejection is named `decode`.**
- `attachVolumeCanvas` rejects with a string. `runResize` maps a string to its name, and `runStage` does not, so `replyRefusal` answers `decode`. The GPU-enabled run on this host ended in "The volume route refused: decode." for a device problem.
- Pre-existing since part 1, but it is the only signal a tier A or B failure gives the reader.

**S3. Guards still untested.** Mutations that stayed green:
- M1b, the probe exemption (D5).
- M3b, the centre start on a mode change (D2).
- M3c, extents never adopted (D1).
- M4b, `dragWindow` reading `mprWindow`.
- M7, the frame's drain (S1).
- M9, the `setTool` MPR refusal, still green as in pass 1.

**S4. S2, the message contract, is met field by field with three departures that no ruling records.**
- Page to worker matches the plan kind by kind: `stage`, `bytes` (with `generation`, `viewport`, `index`, `responseKind`, `buffer`), `construct`, `plane`, `window` (with `function`), `resize`, `probe`, `release` and `status { kind, id }`. Observed on the wire in the browser.
- Worker to page uses `status`, `facts`, `probe` and `trap`, plus D8 and D9's added fields. Generation is checked before any native call on every per-cell kind. Mutations W4 to W7 are red.
- First departure: an `events` reply kind, where the plan says ring events ride the drained ring copy.
- Second departure: `extents` is a typed array where the header says replies are plain data (D1).
- Third departure: the `file-window-index` refusal carries `code: 0`, because the name is not in the vocabulary table.

**S5. more.html's "held twice" sentence names the wrong second copy.**
- It says "the page holds the staged bytes until the construct takes them". The staged bytes are in the worker, and rewrite ruling 4's second copy is the native held cache beside the resident volume.
- README and more.html also promise plane letters, the plane's corner window and scrolling "along the plane's own axis", which D1 and D3 make false today.

**S6. `page.html:15378`.** `volumeEnsure` clears `volumeStagedKeys` but not `volumeStageWaiters`, which `volumeTrap` clears. A waiter list from an earlier spawn can outlive a respawn that did not pass through a trap.

## Nitpicks

**N1. `volume.rs`.** `function_wire` was inserted between `parse_window`'s doc comment and `parse_window`, so `function_wire` carries both docs and `parse_window` carries none.

**N2. `page.html:15404`.** `vp.mprGeneration += 1;    vp.mprResidency = 0;` puts two statements on one line.

**N3.** `page.html`'s comment at `:14736-14741` still says the next prepare "replaces the cell canvases, re-stages and bumps every generation", which is the old immediate respawn's wording.

**N4. Pre-existing, as in pass 1.** `cargo test -p ocelli-folder-viewer` writes `target/f216-runs` and `gate viewer-browser` writes `target/f245-launcher-debug` at the worktree root. Both were removed.

## Checked and clean

- **Pass 1 D1, re-entry.** Coronal, Stack, axial and Stack, coronal each constructed again (residencies 2 and 3). The `not-staged` answer re-stages once and does not loop.
- **Pass 1 D2, the tier C resize.** Bind 968 by 645, resize 247 by 645 answered `ok`, no `raster-refused`. The host row `volume.rs:8692-8720` checks the worker step publishes nothing (48 bytes) and the publish step writes 8 by 6 by 4 bytes equal to the reference frame.
- **Pass 1 D3, CSS pixels.** At device scale 2 the stage carries 968 by 645 with `dpr: 2` and the resize 165 by 645 with `dpr: 2`, the CSS box.
- **Pass 1 D6, the histogram.** "Histograms are not available in an MPR mode" on entry, and `scheduleHistogram` runs on entry, leave and mode change.
- **Pass 1 D7, links.** With a sagittal series outlined in cell 1 and `links.scroll` on, cell 0 in axial had its reference line hidden (`display: none`), and the drop is named `mpr`. Its `mprIndex` did not move, though D1 masks the scroll half in the browser. The mutation M2 is red.
- **S1.** The MPR preset posts 20 `bytes` messages for a 20-slice series and three constructs onto one residency.
- **S6.** Soft tissue applied on a coronal cell sent `window` 40/400 LINEAR, the facts confirmed 40/400, and the row is highlighted. A file row refuses by name and the auto row restores the entry window 59/400.
- **N1, N2, N3 from pass 1.** Positions are dense over staged images. The `bulk.ts` doc is corrected. A reply from a terminated spawn is dropped by `__ocelliSpawn`.
- **S7 from pass 1.** use.html's tier C paragraph gained the MPR sentence, and more.html now carries the held-twice and tilted-stack sentences (see S5 for their accuracy).
- **The implementer's first note.** Oblique planes have no still axis, which matches the 2026-11-24 ruling that `oblique_plane` takes no index and that stepping an oblique plane is outside this story.
- **The facts record layout, by hand.**
  - The residency `u64` at 0..8, viewport at 8..12, width at 12..16, height at 16..20, two `f64` steps at 20..28 and 28..36, absent at 36..40 and letters at 40..44: 8 + 4 + 4 + 4 + 8 + 8 + 4 + 4 = 44.
  - The centre `f32` at 44..48, width `f32` at 48..52, function `u8` at 52, and three zero bytes at 53..56, total 56.
  - `the_facts_record_layout_is_fixed` asserts each offset and the length 56. It also asserts the AC1 sagittal facts (3 by 3, 0.8 and 10.0 mm, A P H F) and the applied windows 11/4 LINEAR and 40/400 SIGMOID. `parseFactsRecord` reads the same offsets.
- **AC14.** The page holds no plane or pixel arithmetic beyond `volumeProbePixel` (client to grid), `volumeAspect` (the display ratio from the facts' millimetre steps) and `volumeStagedPosition` (an index ranking). Every incoming message was logged: the only binary value is `extents`, 12 bytes, and no pixel buffer crossed.
- **Mutations.** Each was applied in place, run and restored with `git checkout`.
  - Red: M1 (D5 pointer guard), M2 (D7 link target), M3 (D8 centre start in `volumeStartIndex`), M4 (D9 adoption), M5 and M5b (D4 painters), M6 (D1 not-staged re-stage) and M8 (S4 hidden cells).
  - Red, worker: W1 (probe allowlist), W4 to W7 (generation on window, probe, construct and bytes) and W8 (the file window index's own name).
  - Red: P3 (`Math.round` in the probe pixel).
  - Green: see S3.
- **Commands**, all with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 132 lib (5 ignored) plus 5 and 4 pass |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
  | `cargo check` and `cargo clippy --no-deps -- -D warnings`, wasm32, volume-worker | exit 0 |
  | `bin/ocelli.sh wasm-volume` | built `pkg-volume` |
  | `cargo test -p ocelli-folder-viewer` | 635 pass, 0 fail |
  | `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
  | `cargo fmt --all --check` | clean |
  | `npm run lint` | clean |
  | `npm run typecheck` | clean |
  | `npx vitest run packages/core` | 1269 pass |
  | `npx vitest run examples/folder-viewer` | 608 pass |
  | `bin/ocelli.sh gate viewer-browser` | ALL GREEN. It has no MPR case yet, which is slice E |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2115 files |
  | duplicate declaration scan of `page.html` | no duplicates |
