# F-202 slice V2, independent review pass 1: 6 defects, 3 smells, 2 nitpicks, verdict not clean

Reviewed tree: HEAD `db2e83c2`, "F-202, slice V2, the browser evidence of AC3, AC5, AC6, AC12, AC14, AC16 to AC21, AC24, AC29 to AC31, AC34 and AC35, with AC34's after-fault case still open", over `de43aedd`. Read against `.claude/scratch/F-202-sliceV-extract.md`, the completion audit at `ocelli/.claude/scratch/F-202-completion-audit.md`, and each row of `.claude/plans/F-202-design.md` whole. The diff is `examples/folder-viewer/src/page.html` (17 lines), `tests/browser/remote-display.mjs` (+678) and `tests/browser/worker.mjs` (+393).

## Defects

- **D1. AC3's browser case does not observe `wrong-uid`, so any stage refusal passes it.** The row says the stage "is refused `wrong-uid` before decode, the status names it". The case waits only for the sentence "The remote instance could not be staged." (`remote-display.mjs:1514`). Its own comment concedes that the code "is read in the Rust refusal test, not here". The page cannot name it: `remoteStageReply` appends a code only through `remoteWaveformRefusalCode` (`page.html:2894` to `:2895`, `:3235` to `:3239`), which passes only `waveform-*` codes. Measured: with the armed flag set to `message.instance = "not a uid"`, a malformed UID that the worker refuses under a different name, remote-display.mjs stays green. Either the row's "the status names it" is implemented, or the case reads the decode worker's stage reply code itself, for example through the same Worker wrap slice V's own context installs, and asserts `wrong-uid`. The body is also the valid instance B and not the invalid codestream the row specifies. The stage-versus-decode sentence still separates a decode-first refusal, but only by sentence, not by code.
- **D2. AC6's `cache.released` is not observed. The case substitutes a different receipt and says it observed the row's event.** `cache.released` is ring kind 7 (`docs/lld/events.md:38`), pushed by the render session's `release_series`, which `dropSource` calls (`render-worker.js:1405` to `:1407`). The render worker drains the ring for its dropped count only (`render-worker.js:1355` to `:1367`), so nothing relays the event. The case instead reads the decode worker's slot-release status `released: true` (`worker.mjs:1513`, `:1848` to `:1850`). That status is the staged body's drop and not the session frame cache's release. It also takes `releases.at(-1)` over the whole context, which includes four earlier handbacks, with no mark. Measured: `cacheAdapter.release_series(stackSeries)` replaced with a no-op leaves worker.mjs green, and it still prints "cache.released is observed". The row needs a real observation, for example a counted release in the render worker read through `Worker.evaluate` the way AC14's counters are. Failing that, the claim and the log line must say what is actually read.
- **D3. AC12's inbound check misses a typed-array pixel export and has no `MessagePort.prototype.postMessage` wrap.** `hasArrayBuffer` (`remote-display.mjs:1062` to `:1067`) tests `instanceof ArrayBuffer` and recurses through `Object.values`. A `Uint8Array` gives its numeric elements and never its `.buffer`. Measured: a render-worker status message carrying `pixels: new Uint8Array(16)` on every decode commit leaves remote-display.mjs green. The row names "a pixel export" as the wrong implementation and says the init script wraps `Worker.prototype.postMessage` and `MessagePort.prototype.postMessage` (S7) "and records every transfer list in both directions". Slice V's context wraps only Worker, so a page-relayed frame over a port is not observed there either. `ArrayBuffer.isView` and the port wrap close both gaps.
- **D4. AC16's "no unwindowed frame drawn" is read from the status sequence only, so a worker-side draw before the settle is invisible.** The ordering asserts (`remote-display.mjs:1203` to `:1211`) count `in:publish`, which only the settle reply produces. Measured: `publishCpuCanvas()` called inside `commitHeld` before the record is relayed, guarded to the 10 by 10 automatic-window fixture, draws before any window command and leaves remote-display.mjs green. This is the row's first named wrong implementation, "a windowless frame drawn unwindowed first and re-published after the window command". Holding the settle batch, as AC5 holds the flush, and reading the canvas before releasing it would catch it. AC20's "the first settle batch carries `KIND_SET_INVERT(true)` before the first publish" has the same gap, because only bytes read after the publish are asserted.
- **D5. AC34's two measured cases do not test stacking, and the empty cell has no byte read.** The tile check requires only that each label's centre lies inside the wrapper's rectangle (`worker.mjs:1775` to `:1777`). The empty-cell check requires only that `.cell-empty` lies inside it (`:1811` to `:1814`). Neither uses `elementFromPoint` or any z-order. Measured: `.remote-wrap` set to `z-index: -1` (`page.html:442`), which puts it beneath `.fault` (z-index 2) and the layout, leaves worker.mjs green. The row names "a wrapper beneath `.fault` or `.cell-empty`" as the wrong implementation. AC31's three-cell-state clause relies on the same checks. The empty case's `bytes` is `canvas.width` (`:1815`) and not "the canvas byte read each time" the row declares. `remotePixels(vpage)` is available, as the tile case uses it.
- **D6. AC34's after-fault case can be observed honestly on this tree, so the stated reason for leaving it open does not hold.** No folder harness is needed. The page's own `showFault` branch (`page.html:6670`) is reached from the synthetic route when the `/preview` reply is refused at the network layer, the pattern colour.mjs (`:504`) and forget.mjs (`:365`, `:591`) already use. Measured with a reviewer probe over the release binary: synthetic study open, `page.route("**/preview", fulfill 500)`, then `dropCache(); showIndex(vp, vp.viewIndex)`. The result is `.fault` visible with the text "refused", the stage hidden and `paintedImage` null. `remoteDisplay` has no faulted-cell refusal, and the local paint entries return early while the frame is remote, so the fault stays beneath the wrapper. The case is therefore: fault the cell, unroute, Display QUADRANTS into it, then measure the wrapper's box, the stacking over `.fault` (D5) and the bytes.

## Smells

- **S1. AC35's "panel forced visible" is not exercised.** `panelHidden` (`worker.mjs:1599`) is read after the case itself clicked `#source-dicomweb`, so the panel is visible whether or not `showRemoteFrame` forces it (`page.html:4168` to `:4170`). Switching the source away while the frame is shown, then pressing `\`, would test the forcing.
- **S2. AC6's "byte-identical" is four sample points, and the remote surface's absence is not asserted in AC6's own block.** `localPixels` reads four points (`worker.mjs:682` to `:695`). The row asks for byte identity and for "the remote surface ... gone from view". The wrapper-hidden check exists only in AC35's release (`:1617` to `:1620`).
- **S3. AC31's bottom-right notice check accepts any text containing "remote"** (`worker.mjs:1746`). Excluding `.overlay.br` from the corners walk is justified, because F-247 makes it the remote notice (`page.html:8175` to `:8183`). QUADRANTS carries no notice, though, so the exact expected value is `""`, or `remotePresentationNotice()`, and not a substring match.

## Nitpicks

- **N1.** The AC14 source-check block in remote-display.mjs (`:1309` to `:1323`) is nested inside the counters block at the outer indent, and the closing `console.log` and `}` follow it at the inner indent. It reads as a sibling block and is not one.
- **N2.** No unarmed case loads `?ocelli-test-probe-adapter` and reads the counters zero. The unarmed check (`remote-display.mjs` after the slice V context) covers only `?ocelli-test-wrong-uid`. The mechanism is the same filter as slice T's traps, so this is completeness and not a hole. See Verified clean.

## Verified clean

**Hand values (item 1)**, checked against the rows and `crates/ocelli-wasm/tests/remote_independent.rs` and never against the draw.
- AC16: the stored index of each read point is y times 10 plus x, so 0, 16, 49, 82, 98. The expected 0, 39, 125, 211, 253, centre 49.99993896484375 and width 97.9998779296875 are the row's. LINEAR_EXACT (C.11.2.1.3.2) gives 39.031, 124.898 and 252.398 at those inputs.
- AC18: 0, 64, 128, 255, 191 is the row's. AC19: the row-major -160, 40, -60, 240 against 30, 128, 69, 225 is the row's 30, 69, 128, 225 permuted correctly, with 255/(1+e^2) = 30.40, 255/(1+e) = 68.58 and 255/(1+e^-2) = 224.6 (C.11.2.1.3.1).
- AC20: the LINEAR rows of C.11.2.1.2 at AC1's inputs give 0, 63.910, 127.819, 255, and the inverse is 255, 191, 127, 0 (C.7.6.3.1.2, C.11.6).
- AC21: descriptor 12, 0, 8 with 12 packed bytes per table matches C.7.6.3.1.5 and the Rust fixture (`:1022` to `:1057`). Entries 4 and 10 are black. The shape is 1 by 2, where Rust's is 2 by 1, and the read points match it.
- AC17: centres `10\40` and widths `\400` match the V1 fixture, and index 1, 40, 400 are asserted.

**Mutations (item 2)**, each rebuilt as a release binary into the review target, run, then restored with `git checkout -- examples/folder-viewer/src`.
- AC3, arm assignment removed: red at `:1514`, timed out waiting for the stage refusal, because the stage succeeds.
- AC5, `pair.batch = null` dropped from `remoteShutdownOwner` and the owner term dropped from the flush gate: red, "a held batch was posted after the close".
- AC12, `[batch.buffer]` posted as `[]`: red, "the batch left the page as one packed buffer, not a copy".
- AC14, the probe arm never sets `probeAdapter`: red, "the armed probe's counters read {adapterRequests 0 ...}".
- AC16, the automatic window's centre lowered by 1, the counted-zero centre: red, "the automatic window's centre is not the counted-zero centre".
- AC29, a resident hit re-decoded on the 2 to 1 step: red in `assertRouting`, "the step answered through in:facts:resident, got [... in:facts:decode ...]". A first guard on `publication.frame` never fired, and the kept-frames guard did.
- AC30, an eager decode-glue fetch at page load: red, "the decode module loaded before the first Display".
- AC31, `paintScale`'s remote early return removed: red, `[{"name":"scale","display":"flex"}]`.
- AC35, `fitView` skipped on activation: red, "the held one-to-one mode survived the remote display". remote-display.mjs ran on past it to AC14.
- Green decoys, the measurements behind D1 to D5: a malformed UID under the AC3 flag, a `Uint8Array` pixel export, `release_series` removed and the wrapper at `z-index: -1` were applied together and both suites stayed green. The early `publishCpuCanvas` was applied alone, and remote-display.mjs stayed green.

**Arming (item 3)**
- Both new flags join `REMOTE_TEST_FLAG_NAMES` (`page.html:1155` to `:1156`) and are filtered only when `window.__ocelliTestArming === true` (`:1157`). That global is written only by `serve.rs`'s `ARMING_BOOTSTRAP` (`serve.rs:60`) under `OCELLI_TEST_ARMING` (`:1100`). `remoteTestTrapArm` returns `undefined` unarmed (`page.html:2325`), and both call sites test `=== true` (`:2808`, `:2959`). An unarmed page therefore sends neither field, exactly as slice T's traps behave. The render worker's acceptance of `probeAdapter` predates this slice and stays boolean-validated (`render-worker.js:1133` to `:1135`).
- The unarmed `?ocelli-test-wrong-uid` case reads both globals undefined. The armed cases run on their own relay and binary with `OCELLI_TEST_ARMING=1`.

**The page.html change (item 5)**
- No arithmetic. The wrong-uid arm rewrites `message.instance` only, before the transfer list, and never touches the body. The probe arm sets one boolean. Neither runs unarmed.
- The reworded probe comment names no `requestAdapter`, so view-tools' AC6 page-source guard (`view-tools.mjs:1092`) holds, and it is true: one counted attempt, counters 1 and 0. The wrong-uid comment is true: the served payload is unchanged, so `dicomweb.rs`'s triple check and the provider's receipt pass, and the stage itself refuses.

**The rest**
- AC14's source check counts exactly the comment at `render-worker.js:289` and the call at `:2141`, inside `countedRequestAdapter` (`:2139`). An added uncounted call site changes the count.
- AC24: one decode stage carrying only `ArrayBuffer`, decode frames `[0, 1, 2]`, no `body` key on a frame message, and every parse count 1.
- AC12's exact outbound set: the first stage carries `ArrayBuffer` and `MessagePort` to decode and `OffscreenCanvas` and `MessagePort` to render, later stages carry only the body or nothing, and every batch carries one `ArrayBuffer`, over 6 stages and 15 batches.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`, on the restored tree
- `cargo test -p ocelli-folder-viewer`: 646 passed, 0 failed, 0 ignored.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `npx vitest run examples/folder-viewer`: 8 files, 591 passed.
- `remote-display.mjs` and `worker.mjs` on their own: both exit 0, every slice V line printed. remote-display.mjs was rerun green on the rebuilt clean binary after the mutations.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN. `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2115 files.
- Duplicate scan over page.html: no duplicate top-level declaration.
- The gate created `target/` at the worktree root (`f216-runs`, `f245-launcher-debug`), and I removed it.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
