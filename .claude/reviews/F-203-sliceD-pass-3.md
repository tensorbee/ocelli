F-203 slice D, pass 3: 5 defects, 4 smells, 3 nitpicks.

Verdict: not clean.

Reviewed HEAD 968ad5af (fix round 2) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-2.md` and "Lead rulings after slice D review pass 2" in `.claude/plans/F-203-design.md`. This is a review only and nothing was fixed. Every mutation was applied in place, run through `mpr.mjs` and restored with `git checkout`. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/f216-runs` and `target/f245-launcher-debug` directories that `cargo test -p ocelli-folder-viewer` and `gate viewer-browser` wrote at the worktree root were removed, as in pass 2 N4.

Browser evidence came from `mpr.mjs` itself and from three probes in the reviewer's own scratch directory (`rev-f203c-d3`): `gpuprobe.mjs`, which routes `volume-worker.js` through a prefix that counts and times every `GPU.requestAdapter` and `GPUAdapter.requestDevice` in the worker realm, the same probe with `EMULATE=1`, which emulates the recommended fix, and `pixprobe.mjs`, which scans every incoming volume worker message for a binary payload. The fixture was pass 2's three synthetic series (`rev-f203c-d2/series`). Each viewer was stopped by the PID it printed.

## Tiers A and B

**The cause is in `ocelli-render`, and it is not the first detection's probe. `resolve_adapter` hands back an adapter its own probe has already consumed, and on browser WebGPU an adapter opens one device in its life.**

- `probe.rs:202-223`. `resolve_adapter` runs `detect`, keeps the winning `wgpu::Adapter` and returns it in a `ResolvedAdapter`. Inside `detect`, `measure_candidates` (`probe.rs:688-753`) calls `adapter.request_device` on that same adapter for the fill-rate probe and drops the device. `ResolvedAdapter::open` (`probe.rs:415-450`) then calls `request_device` on it again.
- The pinned wgpu says this cannot work in a browser. `wgpu-30.0.1/src/api/adapter.rs:44-47`: "Per the WebGPU specification, an Adapter may only be used once to create a device. If another device is wanted, call `Instance::request_adapter()` again to get a fresh Adapter. However, wgpu does not currently enforce this restriction." The WebGPU backend's `request_device` (`src/backend/webgpu.rs:1772-1814`) forwards straight to `GPUAdapter.requestDevice`, so Dawn enforces it. wgpu-core does not, which is why every native `gate gpu` run opens a device and no native test sees this.
- `GpuContext::recover` (`gpu.rs:437-485`) calls `adapter.open()` on the same retained adapter, so device-loss recovery, AC22, fails the same way in every browser even after the first open is fixed.
- Measured with `gpuprobe.mjs`, WebGPU enabled the way `mpr.mjs` enables it, one coronal entry:
  - +18 ms `requestAdapter` (wgpu's WebGPU detection), +18 ms `requestAdapter` adapter#2, +19 ms `requestDevice("ocelli tier probe")` on #2.
  - +10024 ms the same three calls again, adapter#4 and its probe device. This is the second detection: `attach_volume_canvas` first calls `canvas::resolved_tier` (`canvas.rs:1074-1102`), which runs a full `resolve`, and then `attach_offscreen_canvas` calls `ensure_device`, whose `open_session` (`canvas.rs:470-477`) runs `resolve_adapter`, another full `detect`.
  - +20027 ms `requestDevice("ocelli device")` on adapter#4 fails: `adapter is "consumed": it has already been used to create a device`. The bind replies after 20044 ms with `ok: false`.
- Each detection costs 10 s because `run` (`probe.rs:1028-1037`) spins on `device.poll` waiting for `on_submitted_work_done`. On WebGPU the poll is a no-op and the callback needs the worker's event loop, which the spin is holding, so each timed run waits out `COMPLETION_TIMEOUT_NANOS` (5 s) and the probe reports no fill rate.
- **The render worker's stack path does not avoid this. It never meets it.** `render-worker.js:9-11` says the render worker "draws through the CPU raster on every tier: it never calls `resolvedTier`, never requests an adapter", and AC14's counters assert zero adapter requests. The only other suite that binds through `attachOffscreenCanvas` is `packages/core/offscreen-canvas.mjs`, which runs SwiftShader without WebGPU, resolves tier C and asserts only bitmap sizes. No browser suite in the repository has ever completed a GPU canvas bind. `mpr.mjs`'s tier row is the first code to try.
- **The emulated fix draws.** With `EMULATE=1` the worker-realm prefix answers a second `requestDevice` on a consumed adapter by asking `navigator.gpu.requestAdapter()` for a fresh adapter first and opening the device on that, the remedy the pinned wgpu documents. The bind then answered `ok: true, gpu: 1` (after the same 20 s), the facts reply arrived (48 by 20, R L H F), and the plane drew. So nothing else in the bind path blocks tier A.
- **Recommendation, in `ocelli-render` and nowhere else**, because it is the only crate permitted to call `request_device` and the defect is its own `ResolvedAdapter` contract:
  1. `ResolvedAdapter::open` asks the retained instance for a fresh adapter on wasm32, with the same `RequestAdapterOptions` `enumerate` used (`probe.rs:621-635`), refuses by name unless that adapter's `facts_of` equals the resolved candidate's facts, so the tier cannot change silently (D-07, HLD section 7), and calls `request_device` on the fresh adapter. Natively it keeps today's single adapter. `GpuContext::recover` goes through `open`, so this fixes recovery too. An alternative that also works, keeping the probe's device as the session device, fixes the first open only and leaves `recover` broken.
  2. A `gate gpu`-style row cannot catch this, because wgpu-core does not enforce the rule. The guard is `mpr.mjs`'s tier row asserting a drawn plane (D1 below).
- Two further fixes belong in `ocelli-wasm` and are smaller than the one above. `canvas::resolved_tier` should resolve through the same retained adapter as `ensure_device` rather than run a second `resolve`, which halves the wait and is HLD section 7's "resolves once at startup". And the 10 s per detection is the busy-wait above, which wants its own story rather than a slice D fix.
- **A second tier A defect sits behind the first.** In the emulated run the plane drew at its own grid size, 48 by 20 device pixels, in the top left of a 272 by 709 surface, and every other pixel was 0. Row profile of the canvas: rows 0 to 19 carry the plane, and at row 19 the samples at grid columns 0, 16 and 32 read 102, 205 and 255, which is the hand value at k = 0 under 40/400 LINEAR: `(10c + 160) / 400 * 255` gives 102 at c = 0 and 204 at c = 16 (PS3.3 C.11.2.1.2). So the arithmetic and orientation are right, and the plane is not scaled to the cell. `show_ortho` uploads at `image.width` by `image.height` into the stored texture registered at the cell's extent (`graph.rs:4288-4325`, `volume.rs:3429-3447`). The mechanism is not traced further here. It is a real defect, hidden because no tier A bind has ever completed. See `shot-gpu-emulated.png`.

## Defects

**D1. The tier row passes on a refusal, so tiers A and B ship broken with a green row. This does not meet the pass 2 ruling.**
- The ruling: `mpr.mjs` "asserts a drawn plane, so a bind that never answers on tiers A and B is a red row and not an untested tier".
- `observeTier` (`mpr.mjs:672-727`) accepts either a drawn plane or a refusal whose name is not `decode`. On this host it takes the refusal branch every run and prints the consumed-adapter text. A bind that refuses within 45 s is as untested as one that never answers.
- **Fix.** Make the row assert a drawn plane when the page has an adapter (`navigator.gpu` present in the worker realm), and fix the cause in `ocelli-render` as above. Until then, the honest state is a red row or a recorded deviation, not a green one.

**D2. The bind refusal echoes Dawn's exception text as its "name", with code 0, into the status line. The worker's own header forbids that.**
- `volume-worker.js:742-753`: a string rejection from `attachVolumeCanvas` becomes `named(error, …)`, so `refusalName` is whatever text the canvas table returned. `replyRefusal` (`:517-530`) answers `code: refusalCodeOf(name)`, which is 0 for anything outside the vocabulary.
- Observed: `{"ok":false,"code":0,"name":"the adapter did not open a device: JsValue(OperationError: Failed to execute 'requestDevice' on 'GPUAdapter': adapter is \"consumed\" … at CreateDeviceInternal (../../third_party/dawn/src/dawn/native/Adapter.cpp:328) …"}`. The page's status line then reads "The volume route refused: the adapter did not open a device: JsValue(OperationError: …".
- The header (`volume-worker.js:133-136`): "No UID, unknown value, exception text, parser data or body content is ever echoed." The pass 2 ruling gives `file-window-index` a nonzero code for the same reason this one needs one. `probe.rs:446-448` calls the text "explicitly unstable and is for a human".
- The new unit row (`volume-worker.test.ts`, "names a canvas bind's own refusal, never decode") feeds a vocabulary name, `raster-refused`, so the real case is untested.
- **Fix.** Give the device-open failure its own `VolumeRefusal` name and nonzero code in the one table, map every non-vocabulary bind string to it in the worker, and add a row that feeds free text and asserts the named code and that no input text crosses.

**D3. D8's mode-change half has no row that fails for its own reason.**
- Mutation D8b removed the new prepare from `volumeSetMode` (`page.html:15128-15138`). `mpr.mjs` stayed green, and the trap row printed "the armed trap respawned on the mode change".
- The cause is the row's own order. `observeTrap` calls `setLayout(1, 1)` before the mode change. `setLayout` calls `showIndex` on every shown cell (`page.html:13872`), and `showIndex`'s new clause (`page.html:6573-6579`) prepares a cell with no residency. So the respawn happens at the layout change, and the mode change finds a live worker.
- Pass 2 D8's own observation was a Plane select change after a trap with nothing else in between. That is still unwatched.
- **Fix.** Drive the mode change straight after the trap, with no layout change or scroll before it, and check that D8b goes red.

**D4. The second tier A defect above: once the bind completes, the GPU plane draws at its grid size in the corner of the surface, not fitted to the cell.**
- Observed only through the emulated fix, so open evidence, but the pixel profile is unambiguous. The tier C path fits the plane, which is why no row has seen this.
- **Fix.** Fit the GPU path's presentation to the cell extent the way tier C's `present_cpu_plane` does, and let the tier row from D1 assert the plane covers the canvas, not only that it has more than four distinct bytes.

**D5. `more.html`'s new sentence says the bytes leave the page at the construct.**
- "The page holds no copy: the staged bytes leave the page once the construct takes them." The page transfers each slice's buffer on its `bytes` message (`[buffer] transferred`, `volume-worker.js:26-27`), before any construct.
- The second copy it now names, the native held cache, is correct.
- **Fix.** Say the page transfers each slice's bytes to the worker when it stages them.

## Smells

**S1. The unarmed trap-route unit row does not list the volume routes.**
- `f202_trap_arming_unarmed_trap_routes_answer_test_arming` (`serve.rs:6810-6838`) checks the four decode and render paths only. The volume pair's unarmed 404 is watched by `mpr.mjs` for the glue only (`ocelli_wasm.js`), never for `ocelli_wasm_bg.wasm`.
- The arming shape itself is F-202's exactly, and nothing in an unarmed build can arm it:
  - The flag is in `REMOTE_TEST_FLAG_NAMES`, read only when `__ocelliTestArming === true`, and the bootstrap sets that only on an armed server.
  - `remoteTestTrapArm` returns `undefined` unarmed, so the field is omitted.
  - The worker's `testTrap !== false` test fires only if the glue exports `panic_probe_trigger`.
  - The unarmed `/lib/ocelli-volume/` routes serve `pkg-volume`, which `bin/ocelli.sh wasm-volume` builds without `panic-probe`.
  - `trap_probe_reply` returns 404 `test-arming` before any filesystem read when unarmed.
- **Fix.** Add the two volume paths to that row's list.

**S2. The plan's message contract was not updated for the `events` kind.**
- The ruling says "the plan's contract gains it". `F-203-design.md:930-931` still says "Ring events ride the drained ring copy, not the postMessage channel".
- The worker header does list `events`.

**S3. Code 44 is a worker-only entry in a table the header calls "transcribed from the one table".**
- `VolumeRefusal::code` ends at 43 (`volume.rs:255`). The next Rust variant numbered 44 would collide with `file-window-index` silently, because the vocabulary row pins only that the JS table maps 44.
- Either the Rust table should carry the name, or the header should say the JS table extends it from a reserved range.

**S4. `cargo test -p ocelli-folder-viewer` failed once on `serve::tests::a_pooled_server_posts_and_previews_on_two_workers` with "after preview inflight 0 frames 1 workspace 0".**
- It passed three times in isolation and the full suite passed on the rerun (645 pass).
- The test is not in this diff's code, so this is a flake to record, not a slice D defect.

## Nitpicks

**N1. `volume-worker.js:82-84`.** The header says `plane` carries "the still index along the resolved axis". For the acquired mode it is now the staged stack position, which the worker maps to the spatial slice (D6). The contract text should say so.

**N2. `mpr.mjs`'s D1 comments name the wrong axis.**
- "showIndex 30 sends the sagittal axis index 30" on a coronal cell.
- "wraps against its extent 48, never the slice count 20", where the assertion is the coronal extent 32 (50 mod 32 = 18).

**N3. The tier row's comment says the refusal "carries the adapter error the detection probe left behind".** The adapter that is consumed belongs to the second detection's own probe, not the first's (see Tiers A and B).

## Checked and clean

- **Pass 2 D1 to D9 in the browser.** `mpr.mjs` drives each and passes:
  - D1: extents `[48, 32, 20]`, coronal opens at 16, the wheel moves it to 17 and wraps to 18.
  - D2: one plane message of mode 2 at 24, with sagittal facts.
  - D3: R L H F and A P H F, an empty bottom left corner, and the scale bar hidden.
  - D4: the corner reads `WW 400  WL 59` over a stack override of 300/100, and the drag origin is 59/400.
  - D5: a Probe click adds no mark and refuses by name.
  - D6: the probe reads 60 at z 80, then 80 at z 75.
  - D7: series 2 reopens at 9 with probe 180 at z 50, and stays remembered at 9.
  - D8: the fault clears on the redrawn and the hidden cell.
  - D9: the box follows a layout change and a window resize, with resize messages sent.
  - D8's mode-change half is D3 above.
- **Mutations.** Each reverted one fix, ran `mpr.mjs` and was restored with `git checkout`. Red, each on its own row's message:
  - D1: the worker without `Array.from`, "the construct reply's extents are the plain array [48, 32, 20], D1".
  - D2: `mprPlaneDirty` and `mprFacts` reset removed from `volumeSetMode`, "the mode change sent exactly one plane message, D2".
  - D3: the facts-reply repaint removed, "preset cell 1's sagittal edges read A, P, H, F, D3".
  - D4: the entry's `overrideWindow = null` removed, with the D3 repaint kept, "the corner shows the drawn window, not the stack's override, got WW 100  WL 300, D4".
  - D5: the probe exemption restored, "a Probe click on the plane added no mark, D5".
  - D6: `volume.rs`'s mapping bypassed, rebuilt with `wasm-volume`, "probe 320 at k=3's 60, D6".
  - D7: `mprStackIndex = shown` removed, "the replace opened the acquired plane on series 2's image 9, D7".
  - D8: `hideFault` in `volumePrepareCell` removed, "the fault cleared on the redrawn cell, D8".
  - D9: `volumeLayout` back on `dom.frame`, "the plane box followed the cell from 321,214 to 321,214, D9".
  - S1: the preset commit's `volumeSchedule()` removed, "the window commit's presented event arrived through the frame drain, not held, S1".
  - Green: D8b, see D3.
- **Item 3, D1 red from the mutation cycle and D4 riding D3.** D1's row goes red for its own reason, so how its red was first produced leaves no gap. D4 has its own cause, the entry override clear. With the D3 repaint kept, removing that clear turns the D4 row red on the corner text, so D4 does not depend on D3's mutation.
- **Pass 2 S1 to S6.**
  - S1: the frame drain is armed on each direct window send. The S1 mutation is red.
  - S2: closed as to `decode`, but see D2.
  - S3: the pass 2 green mutations M1b (D5), M3b and M3c (D1 and D2) and M4b (the drag origin row) now have rows. The D5, D1 and D2 reversions are red above. M7 is covered by the S1 row, and M9 by the `setTool` refusal row.
  - S4: `extents` is a plain array, `events` stands per the ruling (but see S2), and `file-window-index` carries code 44 (but see S3).
  - S5: corrected, but see D5.
  - S6: `volumeEnsure` clears `volumeStageWaiters`.
- **Pass 2 N1 to N3.**
  - N1: `parse_window` has its doc back.
  - N2: one statement per line.
  - N3: the page comment drops "replaces the cell canvases".
- **Item 4, pixels and arithmetic.**
  - The page adds no geometry or pixel arithmetic. The new `shown` in `showIndex` is an index wrap.
  - D9 changes which box is measured, not how.
  - The acquired mapping is in `volume.rs`, with a hand-computed reversed-series fixture citing PS3.3 C.7.6.2.1-1.
  - `pixprobe.mjs` saw 31 `status`, 5 `facts` and 7 `events` messages through an MPR preset, a scroll, an oblique switch, a pointer move and a window commit, with no binary payload in any of them.
- **Commands**, all with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 147 lib (5 ignored) plus 5 and 4 pass |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
  | `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker` | exit 0 |
  | `bin/ocelli.sh wasm-volume` | built `pkg-volume` |
  | `cargo test -p ocelli-folder-viewer` | 645 pass on the rerun, one flake on the first run (S4) |
  | `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
  | `cargo fmt --all --check` | clean |
  | `npm run lint` | clean |
  | `npm run typecheck` | clean |
  | `npx vitest run packages/core` | 1269 pass |
  | `npx vitest run examples/folder-viewer` | 640 pass |
  | `node examples/folder-viewer/tests/browser/mpr.mjs` | exit 0, the tier row on its refusal branch (D1) |
  | `bin/ocelli.sh gate viewer-browser` | ALL GREEN, with mpr.mjs among its arms and the tier row on its refusal branch |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2126 files |
  | duplicate declaration scan of `page.html` | no duplicates |
