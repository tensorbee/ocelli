# F265 boundary browser preflight

**3D / 4S / 2N** in the AC23 boundary observer. The registration line is correct and the observer runs under the matched binary it requires. The three defects are each an assertion that a wrong implementation named by the plan would pass. None of them is a product finding, the product was read only to decide what the observer can and cannot see.

Reviewed composition tree `56d674388ec778a62426f53f5a675df9dcfa97db` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`, staged in `/private/tmp/ocelli-s48-f265-f202-composition`. Two paths: new `examples/folder-viewer/tests/browser/waveform-boundary.mjs`, SHA256 `7a74efea13cb27783534fade5c59a29c71e04268a84c142d2f5413eae82bda40`, 284 lines, and the one `waveform-boundary.mjs` line in the `viewer-browser` arm of `bin/ocelli.sh` at line 351, staged file SHA256 `78303e2382aec674fce43aae675375acfb0f9d0a464b377a37392153f41ba4ce`, which is the hash the author's `results.json` records. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review. `node --check` and `eslint` on the one file both clean, run by me. No browser, build, viewer, Cargo or probe work, and no tree touched. The author's `results.json`, `results-first-run-failed.json`, both logs and the sensitivity `notes.json` were read, not rerun.

Specification read first: F-265 AC23 at `.claude/plans/F-265-design.md:1555`, Boundary and tier at lines 1723 to 1753, S4 at lines 184 to 186 and item 11 at lines 967 to 970, the batch paragraph at lines 1420 to 1428, F-202 AC12 at `.claude/plans/F-202-design.md:1772` and AC14 at `:1774`. The AC23 row cites F-202 line 1751 for AC12, the row now sits at 1772, a stale pointer in the plan and not in the file.

## D1. The inbound walk is a closed allowlist and misses carriers structuredClone delivers

Lines 101 to 116. The walk names a binary only when `v instanceof ArrayBuffer`, `ArrayBuffer.isView(v)`, or `v` is a `MessagePort`, `OffscreenCanvas`, `ImageBitmap` or `Blob`, and it descends only through array indices and `Object.keys`. It stops silently at depth 12. The page's `remoteRenderReply` returns without effect on any kind it does not name (page.html, the `reply.kind !== "status"` return), and lines 192 to 193 filter the inbound kinds to `waveform` and `ecg-view` before counting, so an extra inbound message is never seen by any assertion except the binary walk at line 194 and the ports count at 195.

Plan sentence violated: AC23, "The page's `message` listener walk finds no ArrayBuffer from worker to page during an ECG display", with the row's named wrong implementation "A pixel style export of samples".

Concrete wrong implementations that pass every assertion in the file:

- `post({ kind: "samples", data: new Map([[0, new Float32Array(501)]]) })` after each draw in render-worker.js. A `Map` is cloned with its entries but `Object.keys(map)` is empty, so the typed view inside is never visited. This is literally an ArrayBuffer crossing worker to page that the walk reports as nothing.
- `post({ kind: "pixels", image: new ImageData(w, h) })`. `ImageData` is not a view, its `data` is a prototype getter invisible to `Object.keys`, and it is the plan's pixel export.
- The same with a `Set`, a `VideoFrame`, a `ReadableStream`, or a buffer nested 13 levels deep.

The liveness control at lines 155 to 158 proves the three shapes it names and nothing about these. The sensitivity attempt in `notes.json` attached the buffer to the `ecg-view` reply, where the page's exact-key check refuses it before the display completes, so it tested the product's defence and not the walk, as the author's own reading says.

Fix, observational and in-file: invert the test. Walk `Map` and `Set` entries, and report any object whose prototype is neither `Object.prototype` nor `Array.prototype` nor `null` by its constructor name, so every platform object is named rather than only the five listed. Report the depth cutoff as a finding instead of returning. Then assert the whole inbound kind list, not only the two ECG kinds, so an extra kind of any payload is itself a failure. Extend the liveness control to a `Map`-wrapped view and an `ImageData`.

## D2. The outbound kind inventory is asserted only before the first gesture

Lines 181 to 183 take the exact per-role kind list from `first`, the snapshot at line 176, before any pointer event. After that, line 240 counts only `ecg-view` posts, lines 244 to 252 count transfers and `ecg-view` frames, and lines 267 to 270 count `ecg-view` again. No assertion after line 183 says anything about outbound messages of another kind.

Plan sentences violated: S4 at line 184, "Item 11 names `waveform` and `ecg-view` only, the readout request and reply being fields of the `ecg-view` batch", and AC23's named wrong implementation "a per event readout message".

Concrete wrong implementation that passes: `remoteWaveformReadout` keeps the batch field and additionally posts `{ kind: "readout", x: point.x, y: point.y }` to the render worker on every mouse move, or a `{ kind: "status", id }` per wheel event. The render worker's `dispatch` answers an unknown kind through `replyRefusal` without poisoning, the page drops a status whose id is not pending, the display completes, line 209 sees the batch readout, and `postedAfterSync` at line 238 counts only `ecg-view`. The transfer multiset at line 251 is unchanged because the extra message carries no transfer.

Fix: at the end of the run assert the complete outbound kind sequence per role, decode `stage, decode`, render `stage, show, ecg-view` repeated exactly `after.count` times and nothing else, and make the synchronous check at lines 229 to 240 count all posts rather than `ecg-view` posts.

## D3. The zero adapter count cannot see the plan's own named wrong implementation

Lines 174 to 175 and 271 read `self.__ocelliWorkerCounters()` and assert zero. In render-worker.js the adapter counter increments only inside `countedRequestAdapter` at line 1794, a wrapper function the normal route never calls. Nothing patches `navigator.gpu.requestAdapter` itself, unlike the WebGL2 counter, which is a prototype patch at lines 1817 to 1828 and does see any caller in the realm.

Plan sentence violated: AC23, "the render worker's counted adapter wrapper reads zero `requestAdapter` calls during the ECG display", with the rejected shape "a signal path that resolves a tier or requests an adapter". F-202 AC14 at `:1774` names the same shape precisely: "a `resolvedTier` call that quietly requests an adapter (`canvas.rs:634` to `:662`)".

Concrete wrong implementation that passes: the render worker's stage or `ecg-view` handler calls the wasm tier resolution export, whose wasm-bindgen glue reaches `navigator.gpu.requestAdapter` through the `Gpu` object directly and never through `countedRequestAdapter`. The counter reads zero in both reads, the trace is a Canvas2D draw and still appears, and the file passes. This is a reading of the generated glue's shape, not a run.

The root is the wrapper shape F-202 shipped, and it is out of this component's scope to change the worker. What the observer can do without arming anything: as soon as Playwright surfaces the render worker, `render.evaluate` an observational wrapper over `navigator.gpu.requestAdapter` in that realm that counts into `self.__f265Adapter`, and assert it at the end alongside the module counter. Record `typeof navigator.gpu` in the worker in the report line so a host without WebGPU is distinguished from a host where no request happened. If the coordinator rules this outside the operator's restriction, the handoff must say the AC23 adapter clause is observed only for JavaScript call sites.

## S1. The "proved live elsewhere" claim at lines 6 and 7 names nothing and is narrower than it reads

The only arming evidence in the tree is `render-worker.test.ts:1715`, a vitest realm with `vi.stubGlobal("navigator", ...)`. No file under `examples/folder-viewer/tests/browser/` reads `__ocelliWorkerCounters` or sets `probe-adapter` except this one, so F-202 AC14's browser armed case does not exist in the composition. The comment should name the unit test and say it is a stubbed realm, not a browser worker, and the handoff should carry that as an unavailable browser observation in WORKFLOW's sense rather than as "elsewhere".

## S2. The gate description omits the new observer

`bin/ocelli.sh:70`, the `viewer-browser` entry of `GATES`, lists every other viewer observer by name including `remote-waveform.mjs at DPR1/2` and does not list `waveform-boundary.mjs`. `gate --list` is the documented answer to what each gate covers and it now under-reports by one file. The run line at 351 is correct: after the DPR=2 line, chained on `&&`, with `F265_VIEWER_BINARY` set, which line 82 of the observer requires.

## S3. One spawn, one stage, one Display, and the lifecycle the row implies is never driven

The whole-run transfer multiset at line 251 is a one-Display inventory. AC12's set is stated per spawn and per stage, and AC23 says the ECG route's set "is exactly" that set. Release then Display again, a source switch, a poisoned pair and its respawn, and a hidden cell are all unobserved.

This is the combination I challenged by reading: Show local, then Display the same ECG again. `remotePairEnsure` (page.html 2179 to 2184) returns the live pair, so the second decode stage sends the body alone with `first` false (2387 to 2401) and the second render stage sends neither canvas nor port because `renderBound` is already true (2531 to 2543). The multiset becomes exactly one more `ArrayBuffer` and nothing else, so AC12's per-stage rule holds by reading. It also exercises AC22's release of the kept record, because a decode worker that kept the record after `release` would answer the second stage's `alloc` with 0 and the re-Display would refuse, which only a driven lifecycle shows. The observer should click `#remote-local`, re-Display, and assert the transfers are `ArrayBuffer, ArrayBuffer, MessagePort, MessagePort, OffscreenCanvas`, the two `release` kinds carry empty transfer lists, and the second decode stage's binaries are `$.body:ArrayBuffer` only.

## S4. The batching expectation is computed from the live view and the page's rule

Lines 229 to 237 read `view.timeSpan` and `view.timeStart` from `remoteOwner.waveform.view` and apply the halving in the page's order, and the comment at 226 says the page's rule "is replicated here". AC16 fixes the rule, so this is not an implementation-only expectation, but the start values are the product's and a default-fit view that was wrong before the gesture would be carried into the expectation unchallenged. The plan's numbers give the fixture a 1.002 s record at 500 Hz over 501 samples, so the expected span after three centre-anchored halvings is the default fit over 8 and the start is three eighths of the way across, which the test could state as numbers before touching the page.

## N1. `first.inbound.length >= 4` at line 191 is loose

Lines 192 to 193 then pin the two ECG kinds to exactly one each, so the check is not vacuous, but a stage or show reply that never arrives is not distinguished by it.

## N2. The recorded run is against a debug viewer, the gate runs release

Both `results.json` scopes say "matched debug viewer". The gate at line 342 to 345 resolves `ensureViewerBinary("release", true)`. The recorded exit 0 is evidence for the file's logic and not for the gate's configuration.

## What holds

The same-frame batching proof discriminates. A synchronous per-event post fails line 240, three per-event `requestAnimationFrame` posts in one task share one timestamp and fail lines 248 and 250, and a queue that drains one post per frame fails 248 after `waitView` has seen the composed view. The separated-frames control at 257 to 267 makes the one-batch count a coalescing observation rather than a counter that cannot see a second post. The `requestAnimationFrame` wrapper returns the real handle, so `cancelAnimationFrame` at page.html 2965 and 3634 still cancels, and a throwing callback propagates as before. `page.on("worker")` is the right side of the boundary for the counter read. The exact stage binaries at 187 and 188 catch a body copied beside its transfer. The port count at 195 covers `event.ports`, which is where a transferred port arrives, and `MessagePort.prototype.postMessage` is patched before the page's two ends are transferred away. The author's first failed run was a wrong gold at line 244 of that revision, repaired without changing the product, and the final hash matches the staged file.

No acceptance of AC23 is granted until D1 to D3 are repaired or the handoff states, in WORKFLOW's three categories, which clause of the row each unrepaired item leaves as an unavailable observation.
