F-203 slice D, pass 1: 9 defects, 7 smells, 5 nitpicks.

Verdict: not clean.

Reviewed HEAD b3707a09 (part 2) and 787b4474 (part 1) in `ocelli-wt/f203c`, diff `fe4d258a..HEAD`, against `.claude/plans/F-203-design.md` itself: Approach steps 3, 5 and 6, the consumer map rows for the page and the instance bytes, the worker's message contract, AC9, AC11, AC14, AC16, AC17, AC18, AC19, AC23 and AC24, and every Lead rulings section from "after slice C2a review pass 2" to the end. This is a review only and nothing was fixed. Every mutation was applied in place, run and restored with `git checkout`. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/` directories two gates wrote at the worktree root were removed (N4).

Browser evidence came from scratch Playwright scripts over a synthetic 20-slice CT (48 columns, 32 rows, IPP step 5 mm, spacing 0.8, written by pydicom into the reviewer's own scratch directory), driven through the release viewer and stopped by the PID it printed. The headless run resolved tier C (`gpu: 0` in the bind reply).

## Defects

**D1. `page.html:14560`, `:14783`, `:14817`. A cell cannot re-enter MPR on a series it left. The second entry refuses `not-staged`.**
- `volumeStagedKeys` records a key once its bytes are staged and is cleared only on a spawn.
- `construct` drops the series' staged slots on success (`volume.rs:870-885`, the plan's ownership ruling), and `release` drops the residency with its last hold (`volume.rs:1195-1198`).
- So Stack, then any MPR mode again, on a 1 by 1 layout skips staging, sends `construct`, and the worker answers `NotStaged`. Observed: coronal, Stack, axial ended with `mprResidency` 0, no facts and the status "The volume route refused: not-staged.".
- The same path hits a series replace and back in one cell, and any cell whose residency was evicted, which the C2a pass 2 ruling says re-stages.
- **Fix.** The page cannot know when the worker dropped the bytes, so either keep no page-side staged record and let `construct` answer `not-staged` into a re-stage, or have the construct reply say whether the series' staged set still exists.

**D2. `volume.rs:1525-1569` with `:3434-3473`. Every tier C resize to a new extent refuses `raster-refused`, so the plane stays at the bind's extent and CSS squeezes it to the wrong aspect (AC24, AC6).**
- `tier_c_resize_steps` runs `WorkerResize` first (the C2b pass 4 N2 order). `resize_cell` resizes the raster and calls `re_present`, which on wasm32 blits the new-extent bytes through `glue::blit` into the publication still sized at the old extent. `blit` refuses `Raster(Length)` (`volume.rs:3624-3626`) before `ResizeBitmap` and `Rebuild` run.
- Observed on every entry: bind 968 by 645, facts, `resize` 247 by 645, reply `refused` code 39 `raster-refused`. The screenshot shows the coronal plane fitted into the 968-wide bitmap and then squeezed into the 247 px box, about 63 px wide where 247 is right, near 3.9 times too narrow.
- The code is C2b's Rust, but slice D is its first caller and AC24's browser row fails through it. No host test reaches it because `glue::blit` is wasm32-only.
- **Fix.** Do not blit inside the worker step on tier C. Re-present into the worker's bytes there and leave the blit to the seam's `Blit` step after `Rebuild`, or move `WorkerResize` after `Rebuild` and keep the bitmap clear after the worker's check as N2 asked. Add a host row over the steps' byte lengths.

**D3. `page.html:14738-14744`, `:14891-14898`. The page sends device pixels where the bind and resize exports take CSS pixels, so the bitmap is dpr squared too large.**
- `attachVolumeCanvas` and `resizeVolumeCanvas` take `css_width, css_height, dpr` (`volume.rs:3386`, `:3435`), like `attachOffscreenCanvas`, and the remote precedent sends `clientWidth` with the ratio (`page.html:3319`).
- The page sends `Math.round(box * dpr)` with `dpr` as well. Observed at device scale 2: a 968 by 645 CSS frame gave a 3872 by 2582 bitmap, four times the device pixels.
- **Fix.** Send the CSS box and the ratio, and keep the sent-extent comparison in CSS units plus the ratio.

**D4. `page.html:8249-8265`, `:8086-8202` and the scale bar. An MPR cell shows the acquired frame's orientation letters, scale bar and corner text.**
- `paintEdges` reads `vp.shownFacts`, the stack frame's facts, and nothing in the diff hides or replaces it for an MPR cell. The facts reply carries the plane's own letters and the page never reads them.
- Observed on a sagittal plane: the facts said `A, P, H, F`, and the cell showed `R` and `L` at its left and right edges, outside the plane's canvas box. The `10 mm` scale bar and "Image 1 / 20, Instance 1, Thickness 5 mm" are also the stack's.
- A wrong patient direction beside a plane is this sprint's defect class.
- **Fix.** In an MPR cell, paint the edges from `vp.mprFacts.letters` and hide the scale bar and the per-frame corner lines, or derive them from the facts. Add a browser row asserting the letters per plane.

**D5. `page.html:9236-9310`. The measure and marks tools do not refuse on an MPR cell when the tool was already active. They draw a mark on the acquired frame (AC19).**
- `setTool` refuses only when a tool is chosen while the outlined cell is in MPR (`page.html:5231-5237`). `onPointerDown` has no MPR guard, and the tool is page-wide.
- Observed: Length chosen in stack mode, the cell switched to coronal, one drag on the plane. The note count went from 0 to 1. The mark is keyed to `noteKey(displayedImage(vp))`, the acquired frame, at points read from the hidden stack stage.
- README and more.html both say the drawing and measure tools refuse in an MPR cell.
- **Fix.** Refuse every draw, click-shape and text-click mode at pointer down on an MPR cell by name, keeping the plane, with a row each.

**D6. `page.html:12675-12676`, `:12915-12918`. The histogram is not refused on MPR entry. The previous frame's bars stay beside the plane.**
- `histogramRefuseMpr` exists, but nothing on the entry path (`volumeEnterCell`, `volumeSetMode`, the preset) calls `scheduleHistogram`. The function's own comment names this failure.
- Observed in both screenshots: the panel kept "Image, 1 / 20, HU, min 0, max 470" and its bars with the cell in coronal and in sagittal.
- **Fix.** Schedule the histogram on entry, on leave and on a mode change.

**D7. `page.html:13864-13880` with `:14025-14037`. An MPR cell is still a F-209 link target. It gets a reference line from its stale acquired image, and a linked scroll moves its plane.**
- The plan: "F-209's link refuses when either cell is in MPR mode". `linkRequest` excludes an MPR cell as a source but not as a target. The target loop skips only `remoteOwns`.
- `sendLink` then calls `showIndex(vp, answer.index)`, which in an MPR cell moves `mprIndex`, and `drawLine(vp, answer.line)`, which draws the stack frame's line over the plane's cell.
- Code reading. Not driven in the browser, because a line needs two series of different orientations.
- **Fix.** Skip an MPR cell as a target and name it in the dropped list, with a row.

**D8. `page.html:6339-6351` and `:14680`. The plane's still index is the stack index, wrapped by the series' image count.**
- `showIndex` wraps `next` modulo `series.images.length` and writes it to `mprIndex`. That count is the slice count, but a sagittal plane's still axis runs over the columns and a coronal one over the rows.
- Observed: `showIndex(sagittal cell, 25)` sent index 5. Positions 20 to 47 of the 48-column fixture cannot be reached, and a 512-column CT with 120 slices would reach under a quarter of its sagittal positions.
- Entry copies `viewIndex`, a position in Instance Number order, as the axial still index, which runs in spatial order. On a stack whose Instance Number runs feet to head and whose slices sort head to feet, the axial plane opens on a different slice from the one the reader left.
- **Fix.** Take the still range per plane from the worker. For example, the facts reply could carry the axis length, or a refusal could name it. Wrap or clamp against that range, and map the entry slice through the volume's order rather than reusing the stack index.

**D9. `page.html:8170-8180`, `:13299-13310`, `:14672-14686`. The plane's window is not the window the page names or drags from (focus item 5).**
- The plan sets the plane's initial window in the worker (AC7): sorted slice 0's file window, LINEAR when the function is absent, otherwise the automatic window under LINEAR_EXACT. Not sending a window at entry is consistent with that and with cornerstone3D 5.8.2 as the plan describes it, where a viewport given a volume takes its VOI from the volume's metadata.
- But the page keeps the stack's `overrideWindow` and `shownWindow`. So the corner's "WW WL" line and the highlighted window list row name the stack's window, and `dragWindow` starts the first W/L drag from it.
- After a reader override, or when the shown slice's file window is not sorted slice 0's, the label disagrees with the pixels and the first drag jumps the plane. That is the quietly wrong class, on text rather than pixels. cornerstone shows the VOI the viewport actually applies.
- **Fix.** Have the facts or construct reply carry the window the worker applied, adopt it as the cell's shown window on entry, and clear the stack override. The alternative is to send the cell's window on entry, which needs a lead ruling against AC7's initial-window rule.

## Smells

**S1. `page.html:14773-14823`. The preset stages every slice three times.**
- The comment says "three preset cells over one series post the bytes once". `volumeStagedKeys` is set only when one cell's whole set completes, so all three cells read and post every file.
- Observed: 60 `bytes` messages for a 20-slice series, and three constructs.
- Two cells' bytes arrive after the first construct dropped the staged set, so they build a second staged copy beside the resident volume until their own constructs adopt it. That is the held-twice cost the plan names, tripled at peak.

**S2. `volume-worker.js:24-31`, `:156-170`. The implemented message contract is not the plan's, and no ruling records the change.**
- The plan's `bytes` carries `generation` and `viewport` and is validated "for that cell before the call". The worker's has neither. The page's own guards and the per-index slot replacement keep this safe today, but the plan's rule is not met.
- `plane`, `window` and `probe` carry `residency` where the plan names `series`. The names differ (`instance`, `stack`, `raw` and `body` against `index`, `responseKind` and `buffer`, `windowFn` against `function`). The reply kinds differ (`constructed`, `windowed`, `probed`, `refused` against `status`, `facts` and `probe`). `fileWindowIndex` is refused generically as `UnknownOption` rather than by its own name.
- The plan says any change to the contract invalidates its evidence, so the lead should rule on the implemented contract and the plan should carry it.

**S3. `volume-worker.js:84-90`, `:401-428`. The ring is drained after every construct, plane, window, resize and release message, plus a 250 ms timer, not once per animation frame.**
- The header's justification, "the page sends at most one plane request per animation frame", holds per cell, not per page. The preset's first flush sends three plane messages, so three drains and three `events` posts land in one frame.
- It is still a poll and never a callback per event, so decision D4's intent holds. The plan's "drained once per animation frame" does not.

**S4. `page.html:15058-15086`. The trap respawn is immediate and unbounded, and it skips hidden MPR cells.**
- A deterministic trap, such as one slice that panics a decoder on construct, respawns, re-reads every file, re-stages and traps again, without end. A worker `onerror` at script load loops the same way.
- The remote pair's precedent respawns on the next user action (`page.html:4153-4155`), and this file's own comment at `:14551` says "the next prepare respawns it".
- `volumeTrap` resets only `shownViewports()`. A cell hidden by a smaller layout keeps `mprMode`, its old `mprResidency` and `mprTransferred`. When shown again it sends planes for a residency the new worker never had, and no prepare runs.

**S5. Tests that mutations did not turn red.**
- W1: adding an own key to the `probe` allowlist stayed green. The allowlist test covers `stage` only (`volume-worker.test.ts:387-397`).
- W4, W5, W6: removing the generation check from `runWindow`, `runProbe` and `runConstruct` each stayed green. The generation test drives `plane` only.
- P3: `Math.round` for `Math.floor` in `volumeProbePixel` stayed green, because every fixture point lands on a pixel boundary.
- Disabling `setTool`'s MPR refusal left all 586 folder-viewer tests green.
- AC19's per-tool rows are assigned to `mpr.mjs`, which is not in this slice. The page-volume header says so. Until slice E lands, no per-frame refusal has a test, and D5 and D6 show the gaps.

**S6. `page.html:8707-8718`. Window presets refuse on an MPR cell, which the plan does not ask for.**
- The plan refuses only a file window index on a plane (AC7). A preset such as Soft tissue or Lung is a numeric window, and cornerstone3D applies presets to volume viewports.
- Refusing presets is a parity loss with no ruling behind it. The file rows' refusal is right.

**S7. README.md, more.html and use.html against AC21 and the plan's documentation impact.**
- Both README and more.html say the drawing and measure tools refuse in an MPR cell. D5 shows they do not when the tool was already active.
- The plan's documentation impact asks more.html to say that an MPR series is held twice on the local route (rewrite ruling 4) and that tilted stacks are refused. Neither is in the new more.html text. The MPR section's existing sentence covers sheared stacks only.
- `use.html:957`'s tier C paragraph was not changed. The plan says it "gains the MPR sentence the feature now justifies", so use.html did need a change: that the volume worker draws each MPR cell through `present_cpu_plane` into its own slot on tier C.
- Both pages name the remote route as not available yet, which is right for phase 1.

## Nitpicks

**N1. `page.html:14482-14497` and `page-volume.test.ts:85-101`.** A video entry keeps its position unused, but construct refuses any set whose positions are not exactly `0..dims[2]` (`volume.rs:960-972`). So the plan this comment describes always refuses `stack-positions`, and the test pins that gap. Either rank the staged slices densely or name the refusal at the page.

**N2. `bulk.ts:213-218`.** The doc says a refused stage "releases the captured ticket and throws, leaving the outstanding slot untouched, which the caller releases through `volume_release_bulk`". The function already released it. The `boundary ?? ""` is also redundant after the line above it.

**N3. `page.html:15058`.** `volumeReply` does not tie a message to the spawn that sent it. `terminate()` should drop the old worker's queued messages, so this is defence only. A late `trap` from a terminated worker would otherwise kill the new one.

**N4. Pre-existing. Two gates write `target/` at the worktree root under `CARGO_TARGET_DIR`.** `cargo test -p ocelli-folder-viewer` writes `target/f216-runs` (`serve.rs:8034`, from `ae7c9c9e`), and `gate viewer-browser` writes `target/f245-launcher-debug`. Both were removed after the run.

**N5. `page.html:14476-14480`.** The plan's AC6 names the page's `greyAspect` path. `volumeAspect` is a separate helper with the same ratio. It is not wrong, but it is a second aspect rule beside the first.

## Checked and clean

- **Laziness (AC9).** No `volume` request at page open. The first MPR entry fetches `/volume-worker.js`, `/lib/ocelli-volume/ocelli_wasm.js` and the `.wasm`, observed. The worker loads its leaf modules at start and the glue only on the first bind.
- **Allowlists, the F-230 way.** Every kind's own keys go through `refuseUnknownOptions`. An unknown kind refuses `InvalidOptions`.
- **Generation on replies.** The page checks the captured generation in the stage, construct, plane, resize and probe continuations. Presented events are checked against `mprResidency`. Plane replies are checked against the request's residency.
- **HLD 17.2 order in `writeVolumeInstance`.** Alloc, ticket, a view built after the allocation and never kept, then a stage by ticket. Refusals release the ticket. `ocelli/no-wasm-memory-view` passes under `npm run lint`.
- **Stack positions.** Each slice carries its index in `series.images`, which is sorted by Instance Number, then file name, then frame (`page.html:5498`), the same order the stack uses. See N1 for the video gap.
- **The F-209 source side and entry.** An MPR cell is not a ref, cut or grid source. Entry, leave and mode change call `scheduleLink`. Slice intersection and the overlay grid refuse by name.
- **Overlay and shutter toggle, rotate, flips, key image and region window** refuse by name on an MPR cell and keep the plane.
- **AC14.** The page receives facts, probe values and events only. No readback. No geometry or pixel arithmetic beyond the image-to-client mapping and the display aspect ratio.
- **AC23.** The worker's `CAPACITY` 8 guard refuses before any bind.
- **Changed tests.**
  - `page-region`, `page-video` and `page-waveform` inject the page's actual `mprCell`, which reads false for their fixtures. That is a needed consequence, not a weakening.
  - `tests/preview.rs`: `setLayout(` going from 3 to 4 is the preset's call. `chooseWindow`'s second `.overrideWindow =` and `.draftWindow =` writes are the MPR branch inside the entry point, which D9's declared set allows.
  - `bulk.test.ts`: only the type casts the runtime refusals need.
  - `volume-worker.test.ts`: swapping the `WebAssembly.Memory` for a plain buffer still asserts the written bytes.
  - `serve.rs` part 2 is rustfmt only.
- **Mutations.**
  - W2, an extra key on `stage`: red.
  - W3, no generation check in `runPlane`: red.
  - P1, sagittal and coronal swapped: red.
  - P2, stack position plus one: red.
  - P4, remote refusal removed: red.
  - P5, aspect inverted: red.
  - W1, W4, W5, W6, P3 and the `setTool` guard: green, see S5.
- **Commands**, all with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-folder-viewer` | all pass, 321 lib plus the integration suites |
  | `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 130 lib (5 ignored) plus 5 and 4 pass |
  | `bin/ocelli.sh wasm-volume` | built `pkg-volume` |
  | `cargo fmt --all --check` | clean |
  | `npm run lint` | clean |
  | `npm run typecheck` | clean |
  | `npx vitest run packages/core` | 1269 pass |
  | `npx vitest run examples/folder-viewer` | 586 pass |
  | `bin/ocelli.sh gate viewer-browser` | ALL GREEN. It has no MPR case yet, which is slice E |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2114 files |
  | duplicate declaration scan of `page.html` | no duplicates |
