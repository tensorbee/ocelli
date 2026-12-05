F-203 slice D, pass 6: 1 defect, 2 smells, 1 nitpick.

Verdict: not clean.

Reviewed HEAD 3e84d09c (fix round 5) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-5.md` and the "Lead rulings after slice D review pass" sections of `.claude/plans/F-203-design.md`. The plan has no section headed for pass 5, so the round's fixes were read against pass 5's own findings and the pass 4 rulings they extend. This is a review only and nothing was fixed. Every mutation was applied in place, run, and restored with `git checkout`. `pkg-volume` was rebuilt after the Rust mutation and again after its restore, and the full `gate viewer-browser` run below ran on the restored build. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/` directories that `cargo test -p ocelli-folder-viewer`, the probes' release viewer build, `gate viewer-browser` and `gate docs` wrote at the worktree root were removed.

Browser evidence came from `mpr.mjs` and from four probes in the reviewer's own scratch directory (`rev-f203c-d6`), built on a copy of `mpr.mjs`'s own fixture and helpers (`lib.mjs`): `probe.mjs`, a GPU bind on coronal then a page resize, sagittal, axial, coronal and oblique, then a user's typed angle edit committed by Tab and by Enter, `probe2.mjs`, a real click on the angle input with every pointer, focus, key, input and change event recorded, `probe3.mjs`, five clicks on the input's spin button and then a digit and ArrowUp typed into the focused field, and `probe4.mjs`, an oversize, a zero-dpr, a NaN-dpr and a legitimate resize on tier A. Each viewer was stopped by the PID it printed.

## The round's fixes

- **Pass 5 D1, the tier C branch.**
  - `observeTier` (`mpr.mjs:779-790`) now keys on the worker realm's own `requestAdapter` results, the `[gpucount] adapter N resolved|null` lines `GPU_COUNT_WRAP` (`mpr.mjs:112-136`) prints. Any resolved line demands the GPU branch, which asserts `bound.m.gpu === 1` (`:795`) and that every adapter request resolved (`:870-872`).
  - Mutation as the brief asked: in `canvas.rs`'s `resolved_tier` the `Some(adapter)` arm drops the adapter and answers `("C", None)`, `pkg-volume` rebuilt. `mpr.mjs` exits 1 at `mpr.mjs:795`, "the bind answers a GPU tier, tiers A or B, the tier row". Pass 5 measured the same mutation green. Restored and rebuilt.
  - What the branch still cannot tell apart is N1.
- **Pass 5 D2, the angle inputs.**
  - `syncVolumeBar` (`page.html:16054-16063`) now toggles each `.mpr-angle` label beside its input.
  - Measured: in oblique both labels and both inputs pass `checkVisibility()` with a 60 by 22.8 box, and in axial both labels are hidden again.
  - The new `observeObliqueAngles` row (`mpr.mjs:1058-1121`) is green on HEAD.
  - A reader using the mouse can now change the angle. Five clicks on the H spin button sent five plane messages, `[4,1,0]` to `[4,5,0]`. The facts moved from 49 by 97 with 288 absent to 49 by 99 with 386 absent. The bitmap moved from 358 by 709 with 239,080 nonzero pixels to 350 by 709 with 228,144, and its hash changed.
  - A reader using the keyboard still cannot, see D1.
- **Pass 5 S1, the resize names.**
  - Codes 46 `oversize-surface`, 47 `device-scale` and 48 `tier-c-extent` stand in `VolumeRefusal` (`volume.rs:299-302`, `366-368`) and in `REFUSAL_NAMES` (`volume-worker.js:257-259`).
  - The Rust map test (`volume.rs:6836-6872`) and the JS vocabulary row (`volume-worker.test.ts:891-896`) pin all three. The vitest passthrough row (`:763-781`) pins 46.
  - Driven on tier A: a 20000 CSS px resize answered `{"ok":false,"code":46,"name":"oversize-surface"}`, and a zero dpr answered `{"ok":false,"code":47,"name":"device-scale"}`. The status line read "The volume route refused: oversize-surface." and "…: device-scale.", with no wgpu text in either. A following 400 by 500 resize answered `ok: true, gpu: 1`.
  - Mutations, see the table: the Rust test goes red when `resize_surface_refusal` answers `device-open`, and two vitest rows go red when the JS name for 46 changes.
  - The Rust map half is no longer watched by nothing. If the glue stops calling the three helpers they become dead code on wasm32, where `cfg_attr(not(target_arch = "wasm32"), allow(dead_code))` does not allow them, so the wasm gate's volume-worker clippy line would refuse them. That is reasoned from the attribute and was not run as a mutation.
  - What the single surface name covers is S1.
- **Pass 5 S2, the released refit.** After the restore the row sets `mprResizeDirty`, calls `volumeSchedule`, polls the canvas bitmap `width` and `height` for the fitted extent and asserts that the outgoing resize count rose (`mpr.mjs:1000-1036`). The held bitmap is 272 wide against 358 wanted, so a restore that sends nothing cannot satisfy the bitmap poll. Green on HEAD.
- **Pass 5 N1.** The assertion message reads "sample counts 48 and 96 over the 47 and 95 mm projected extents" (`mpr.mjs:946-948`). The header comment no longer names the extents.
- **Pass 5 N2.** `fresh_adapter_decision`'s doc (`probe.rs:728-747`) says the match compares what wgpu reports on this browser and does not establish identity or re-run the fill-rate evidence. Exact.
- **Tiers A and B bind and draw, item 5, measured in `probe.mjs` with WebGPU on this host.**
  - On entry the bind answered `{"ok":true,"gpu":1}`. The coronal plane was 48 by 20 at 1/5 mm, and the 340 by 709 bitmap had 241,060 nonzero pixels.
  - After a page resize to 1000 by 700, one resize went out at 211 by 441 and answered ok. The bitmap became 211 by 441 with 92,629 nonzero pixels.
  - Sagittal was 32 by 20 in a 141 by 441 bitmap with 62,181 nonzero pixels, and axial was 48 by 32 in 568 by 378 with 214,326.
  - Oblique was 49 by 97 with 288 absent, in a 222 by 441 bitmap with 91,372 nonzero pixels.
  - Oblique after a resize to 1300 by 850 drew a 332 by 659 bitmap with 204,474 nonzero pixels.
  - `mpr.mjs`'s tier row reports gpu 1, 3 adapter requests and 2 device opens.
  - `gate gpu`, alone, is ALL GREEN.

## Defects

**D1. A reader cannot type an oblique angle. The keys go to the viewer's shortcuts, and the angle row cannot see this because Playwright's `fill` sends no key events.**
- `onKey` (`page.html:12356`, on `window`, `:4832`) stops only for `typingTarget(event)`. `typingTarget` (`page.html:12479-12486`) admits `TEXTAREA`, `SELECT` and an `INPUT` whose type is `text` or `search`. The angle inputs are `type="number"` (`page.html:1032-1033`), so every key typed into them falls through to the shortcuts.
- Measured in `probe2.mjs`. A real click lands on `.mpr-angle-x` (`elementFromPoint` is the input) and focuses it. Typing `5` fires `keydown` on the input, then no `input` event and no `change` event follow, and the value stays `0`.
- Measured in `probe3.mjs` with the field focused and the cell in oblique:
  - `2` sent a `window` message, which is `chooseRow` (`page.html:12435-12437`, digits 1 to 9 under `preventDefault`).
  - ArrowUp moved `mprIndex` to 16 and sent the plane `[4, 16, 5]`, so it stepped the still index (`:12417-12420`) instead of the angle.
  - Read from the same branch table but not driven: `-` zooms out (`:12432-12434`), so no negative angle can be typed, and Backspace or Delete call `deleteSelected()` when a mark is selected (`:12424-12428`), which deletes a reader's annotation while they edit a number.
- Measured in `probe.mjs`: click, select all, type `30`, Tab. No plane message went out. The field read `0`. The pixels changed only because `3` and `0` applied window rows.
- So the per-cell angle input that scope item 2 (`F-203-design.md:241-245`) and the data-flow row "MPR cell, oblique requested" (`:1029`) require works only through the spin buttons. Pass 5 D2 asked for an input a user can change, and the brief for this pass asked that a real user's change commits on blur or Enter. It does not.
- `observeObliqueAngles` passes because `locator.fill` inserts the text without a `keydown`, so `onKey` never runs. The `press("Enter")` that follows reaches `onKey` but matches no branch that prevents the default, so the change commits. The row's comment (`mpr.mjs:1090-1093`) says the Enter is "the way a user commits the field". A user's digits never reach the field to be committed.
- The `#spline-scale` number input (`page.html:1106`) shares the cause and predates this slice. The angle inputs are this slice's.
- **Fix.** Admit `number` (and any other editable input type the page uses) in `typingTarget`, or stop the keys at the bar. Change the row to `click` the field and `page.keyboard.type` the digits, then commit once by Tab and once by Enter. Assert that the value reached `vp.mprHorizontal` and `vp.mprVertical`, and that no `window` message went out and `mprIndex` did not move while typing.

## Smells

**S1. `oversize-surface` now names every canvas-table rejection, most of which are not an oversize surface.**
- `resize_surface_refusal` (`volume.rs:378-381`) ignores its input, and the glue maps every error of `resize_offscreen_canvas` through it (`volume.rs:3845-3846`). Those errors are:
  - "viewport table is busy" (`canvas.rs:120`), "viewport index is outside the table" (`:165`), "this viewport has no surface" (`:132`) and "tier C opens no device, so no surface was attached" (`:128`, `:143`).
  - Every `SurfaceError` from `reconfigure_surface` and `configure_viewport`: `NotAttached`, `NoRenderAttachment`, `FormatDiffers` (`graph.rs:2539-2549`), `EmptyExtent`, `NoPresentMode`, `NoAlphaMode` and `Create` (`gpu.rs:80-107`, `365-391`).
  - Only `ExtentUnavailable` is an oversize surface.
- The new Rust test pins the misnaming. It maps "viewport table is busy: wgpu surface reconfigure failed: the surface is outdated" to `oversize-surface` (`volume.rs:6846-6849`).
- So a busy table or an outdated surface on an open device now tells the reader the surface was too large, which is pass 5 S1's misdirection with a different word. Pass 5 S1 offered "`ExtentUnavailable` mapped to its own name". That needs the glue to match the `SurfaceError` rather than its string, or a neutral name such as a resize surface refusal for the rest.

**S2. The angle row asserts the facts grid moved and never reads the redrawn pixels.**
- `observeObliqueAngles` ends on `rotated.width !== zeroDegree.width || rotated.height !== zeroDegree.height` (`mpr.mjs:1112-1114`).
- A facts reply comes from `volume_facts` after `volume_plane` returns true (`volume-worker.js:880-899`). A defect that answers new facts but leaves the canvas on the 0-degree draw, for example a skipped tick or a present that never lands, passes this row.
- The pixels do change, measured above for the spin button path: the hash moved, and the nonzero count went from 239,080 to 228,144 with a 358 to 350 bitmap width.
- The brief's item 2 asks that the new plane's pixels change. One `planePixels` or hash comparison against the 0-degree bitmap would watch it, beside the D1 fix's typed path.

## Nitpicks

**N1. The tier C branch still reads "no adapter lines at all" as "the worker resolved no adapter".**
- `GPU_COUNT_WRAP` returns silently when the worker realm lacks `navigator.gpu` or `GPU` (`mpr.mjs:114`). If the `page.route("**/volume-worker.js", …)` prefix ever stops applying, for example after a renamed worker script, `gpuLines` is empty too. The two cases look the same.
- On its own that is red on a GPU host, because the empty branch demands `gpu === 0`. It goes green only together with a silent tier C, so it is a double fault and not a defect.
- One `[gpucount] installed` or `[gpucount] absent` line, with the tier C branch demanding `absent` or at least one `null` line, would close it.

## Mutations

| Mutation | Row | Result |
|---|---|---|
| D1 (pass 5): `resolved_tier` resolves an adapter, drops it and answers `("C", None)`, `pkg-volume` rebuilt | `mpr.mjs` | red at `mpr.mjs:795`, "the bind answers a GPU tier, tiers A or B, the tier row" |
| S1 (pass 5): `resize_surface_refusal` answers `VolumeRefusal::DeviceOpen.name()` | `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib the_resize_refusals` | red at `volume.rs:6849`, left "device-open", right "oversize-surface" |
| S1 (pass 5): `REFUSAL_NAMES` 46 spelled `oversize-surfac` | vitest `volume-worker.test.ts` | red: "keeps a resize rejection the vocabulary names with its own code" and "pins the refusal vocabulary the ring's codes name" |

Each was restored with `git checkout`. After the `canvas.rs` restore `pkg-volume` was rebuilt with `bin/ocelli.sh wasm-volume`, and the full `gate viewer-browser` run below ran on that build. The mutant `mpr.mjs` run failed before `ensureVolumeTrapProbe`, so the trap probe build was never built from the mutant.

An observation, not counted: a resize with a NaN dpr is refused by the message validator as `{"code":"InvalidValue","name":"InvalidValue"}` with no viewport or generation, which is the F-230 validator convention the decode worker shares. The status line "The volume route refused: InvalidValue." then stayed through a later successful resize and a mode change. The page never sends a non-finite dpr.

## Commands

Host commands used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`, and wasm32 commands and the five wasm builds used `…/target-f203c-rev-wasm`. Node ran under `env -u NODE_OPTIONS`, because the preload module NODE_OPTIONS names does not exist. Browser runs were bounded with `with-timeout.sh`. Before the wasm32 clippy lines `crates/ocelli-wasm/src/lib.rs` was touched, so each line printed `Checking ocelli-wasm` rather than reusing a cached result.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | 288 pass |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
| `bin/ocelli.sh gate gpu`, alone | ALL GREEN |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 149 lib (5 ignored) plus 5 and 4 pass |
| `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
| wasm32 clippy, `video-worker` with the unstable-apis cfg | exit 0 |
| wasm32 clippy, `mpeg2-worker` with the unstable-apis cfg | exit 0 |
| wasm32 clippy, `volume-worker` | exit 0 |
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume` | all exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | FAIL only on the absent `ci/wasm-volume-size.json`, the lead's record at integration. Render 2,227,569 against 2,317,649, decode 2,430,025 against 2,551,302, decode gzip 1,040,624 against 1,092,972, video 3,094,062 against 3,247,089, mpeg2 3,186,039 against 3,336,838 |
| `cargo test -p ocelli-folder-viewer` | 646 pass |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all --check` | clean |
| `npm run lint` | clean |
| `npx tsc --build --force` | exit 0 |
| `npx vitest run packages/core` | 1269 pass |
| `npx vitest run examples/folder-viewer` | 650 pass |
| `node examples/folder-viewer/tests/browser/mpr.mjs` | exit 0, the tier row gpu 1 with 3 adapter requests and 2 device opens, the S3 row and the angle row green |
| `bin/ocelli.sh gate viewer-browser` | ALL GREEN, the tier row on a GPU tier, the angle row green |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `bin/ocelli.sh gate guards` | ALL GREEN |
| `bin/ocelli.sh gate docs` | ALL GREEN |
| `python3 scripts/prose_check.py` | clean over 2134 files |
| duplicate declaration scan of `page.html` | no duplicates |
