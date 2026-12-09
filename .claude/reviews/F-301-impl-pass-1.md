# F-301 review, implementation, pass 1

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-301-claude`) against HEAD `bf47c6f0`, staged tree `e141b3923f7bd37de8d312329b1a78027ef0b13f`, 33 files. Mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `bf47c6f0`. It gave the same tree hash. That worktree is removed. The F-301 index was not touched, and nothing in the canonical checkout was read or written.
**Author / reviewer**: author is the F-301 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code or the plan.
**Result**: 3 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **AC6 and AC7, by hand, PS3.3 C.11.2.1.2 and C.11.6.1.** For colour, D-29's `ColourWindow::new(128, 256, invert)` is LINEAR with `c - 0.5 = 127.5` and `w - 1 = 255`. The low boundary is `127.5 - 127.5 = 0` and the high one is `255`, so `y = ((x - 127.5) / 255 + 0.5) * 255 = x` on `0 ..= 255`. INVERSE then gives `255 - x`, so `(10, 128, 250)` becomes `(245, 127, 5)`, which is the fixture's expected value. With invert off the pair is D-29's skipped identity, so the bytes are unchanged. For MONOCHROME1, PS3.3 C.7.6.3.1.2 says the minimum displays white. The stack session is given no photometric interpretation and `SetInvert` is absolute (`public-api.md` "Commands"), so `inverse = invert != monochrome1` is correct. It is not an XOR inside the core. It is the worker choosing the absolute value. Chromium confirms MONOCHROME1 draws `255 - v` and inverts to `v`.
- **fitScale after a trap recovery, not covered by any test.** I traced this from the source and then reproduced it, see D1.
- **clear() racing destroy(), not covered by any test.** Reproduced, see D2.
- **AC25 as the plan states it**: "the render worker's `memory.buffer.byteLength` grows by at most one frame's bytes", with `stack.mjs --memory` as its instrument. See D3.
- **The implementer's eleven departures**, each judged under "Verified clean".

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npx vitest run packages/core packages/react` | F-301 worktree, staged tree | now | 0, 70 files, 1506 tests |
| `npx tsc --build --force` | same | now | 0 |
| `cargo test -p ocelli-wasm --lib`, `cargo test -p ocelli-render --lib` | same | now | 0, 115 passed. 0, 152 passed with 11 ignored |
| `cargo clippy -p ocelli-render -p ocelli-wasm --all-targets -- -D warnings`, and the `volume-worker` feature form | same | now | 0 and 0. The only warnings are vendored crates' `cfg` names |
| `node packages/core/browser/stack.mjs` with no flag, then `--dpr`, `--dpr-change`, `--session-clear` and `--memory` | same, `pkg` and `pkg-decode` built 12:24, after the last `session.rs` edit at 11:50. `pkg/*.js` names all three new exports | now, headless Chromium, Linux | 0 for all five. The F-301 AC6 to AC20, AC28, AC30 and AC31 lines printed. AC11 edges are within 1e-5 of the expected device px at ratios 1, 1.25, 1.5, 2 and 3. AC30 kept `[16 .. 9]` |
| `python3 scripts/pin_and_size_check.py --with-size` | same | now | 1. Render module 2,275,671 bytes against a 2,317,649 ceiling, so it is inside. The failures are the decode module over its ceiling (the known S52 decode re-baseline, not attributed to this story) and the absent video and mpeg2 packs. No export-tuple failure was printed |
| `python3 scripts/prose_check.py` | same | now | 0, clean |
| TS mutation: `invertFor` with `inverse = invert` | private worktree | now | red, the MONOCHROME1 SetInvert test. Restored |
| TS mutation: the camera read transposed (`m1` and `m4` swapped) in `cameraImageToCanvas` | same | now | red, only the quarter-turn test. The other AC9 rows are diagonal and cannot see a transpose, which is why that test exists. Restored |
| TS mutation: `sameWanted` ignores zoom | same | now | red, 3 tests (AC15, AC17, AC22). Restored |
| TS mutation: `show` without `flushPending` | same | now | red, "a show posts the pending display first". Restored |
| TS mutation: prefetch posted as a show | same | now | red, 3 AC28 and AC29 tests. Restored |
| TS mutation: a cached reply kept whatever its epoch | same | now | red, "setStack keeps no old prefetched frame". Restored |
| TS mutation: no `error` event on a refused display | same | now | red, the AC31 event test. Restored |
| React mutation: `useStackView` depends on the `options` object | same | now | red, both AC23 tests. Restored |
| React mutation: `setDisplay` keyed by object identity | same | now | red, "calls only on a change by value". Restored |
| Rust mutation: the `colour_invert` gate removed | same | now | red, `rgb_invert_draws_255_minus_...`. Restored |
| Rust mutation: invert never reaches colour | same | now | red, same test. Restored |
| Rust mutation: `clear_cpu_source` does not zero the bytes | same | now | red, `clear_cpu_source_drops_...`. Restored |
| Rust mutation: `cache_frame` epoch check removed | same | now | red, `cache_frame_keeps_a_frame_...`. Restored |
| D1 probe, a scratch copy of `stack-view.test.ts` plus one case | same | now | `fitScale after recovery: null`, red |
| D2 probe, a scratch copy plus one case | same | now | `clear settled after destroy: false`, red |

## Defects

### D1, `fitScale()` answers null after a trap recovery whenever the caller's display is the default

**Where**: `packages/core/src/stack-view.ts:637-650` (`recover`), with `:390` (`takeReadback` prunes `zoomBySeq`) and `:936` (`fitScale` looks up the readback's seq).
**What**: `zoomBySeq` starts as `{0: 1}`. The first accepted display, seq 1, deletes key 0. After a trap, `recover` sets `sent = INITIAL_DISPLAY` and calls `flushDisplay`. When `wanted` equals `INITIAL_DISPLAY` (zoom 1, pan 0, no window, no invert, file LUT on), nothing is posted. The new render worker's `displaySeq` is 0, so every later readback carries `seq: 0`, `zoomBySeq.get(0)` is undefined, and `fitScale()` stays null until the caller changes the display.
**Why it is wrong**: the plan says `fitScale` "divides the presented image-to-canvas column length by the zoom of the batch that readback reflects". That readback reflects a known zoom of 1, and `public-api.md` says the three readers answer null only "before the first" readback. F-306's guide converts the incumbent's absolute scale through `fitScale()`, so after a recovered trap a port loses that conversion.
**Evidence**: scratch test. Show 0, `setDisplay` zoom 2 then zoom 1 (`fitScale` reads 50), `show(5)`, trap, then answer the refetch. `show` resolves `shown` and `fitScale()` returns `null`. Expected 50.
**Scope and regression**: present on the staged tree, in the view only. The smallest regression is that probe: a trap with the default display, then `fitScale()` close to 50. One possible fix is to put `zoomBySeq.set(0, 1)` back in `recover`, since a fresh worker's seq 0 is the initial display.

### D2, `clear()` never settles when `destroy()` runs before the render worker's `cleared` reply

**Where**: `packages/core/src/stack-view.ts:957` (`clear` awaits `request({ kind: "clear" })`) and `:981` (`destroy` calls `waiters.clear()` and then terminates the worker).
**What**: `destroy` drops every waiter without settling it. The `clear` request's promise neither resolves nor rejects, so `Promise.all` and the returned `clearing` promise hang for good. Any show still waiting for a fetch outcome is settled by `destroy`. Only this request is left hanging.
**Why it is wrong**: `public-api.md` says `clear()` "resolves when every one answered", and `destroy` makes it impossible for the render worker to answer. A session-clear routine that awaits `view.clear()` while React unmounts the view never resumes. The target's `onClear` order (plan item 10, `clear.ts:66-75`) is exactly that kind of caller, and `blankDocuments` would never run.
**Evidence**: scratch test. A render fake that holds its `cleared` reply, `view.clear()`, the decode workers answer their releases, then `view.destroy()`. After 50 ms `clear()` has not settled.
**Scope and regression**: present on the staged tree. The smallest regression is that probe asserting `clear()` settles after `destroy`. Settling each waiter in `destroy` with a terminal reply, as the trap path already does at `:407-412`, would close it.

### D3, AC25's memory half has no instrument, and the bench subject describes a reading no driver takes

**Where**: `packages/core/browser/stack.mjs:1093-1095`, `tools/bench/subjects.json:368` (`stack_view.worker_memory`), `docs/lld/benchmarks.md:407-409`.
**What**: the plan's AC25 gives the instrument as `stack.mjs --memory` and requires that "the render worker's `memory.buffer.byteLength` grows by at most one frame's bytes over the second 100 shows". `--memory` records only the cache half. The subject's `definition` says "The memory half reads the render worker's memory.buffer.byteLength after the first 100 shows and after the second 100", and its note hands that reading to "the operator's equipped observation", but no driver, message or export exposes the figure. The render worker already answers `status`, and it could report `memory.buffer.byteLength` there.
**Why it is wrong**: slice F is the implementer's measurement driver, and the operator only runs it. As shipped, the equipped Mac batch has nothing to run for half of AC25, so the criterion can be met only by an unmeasured claim. HLD section 26 and the "no unmeasured numbers" rule both forbid that.
**Scope and regression**: AC25 and the bench subject only. The smallest regression is a `--memory` line that prints the render worker's byte length after shows 100 and 200 and asserts the bound.

## Smells

None.

## Nitpicks

- **N1**, `packages/core/src/stack-render.worker.ts:309-318`. Two JSDoc blocks sit back to back above `invertFor`. The first describes `windowFor` ("The window `frame` draws through") and is attached to no function, while `windowFor` at `:323` has none.
- **N2**, a plausible concern that I have not reproduced. `prefetch` decides "already requested" from `queue` and `inflight`, and the cached facts come from the render worker's `cached` reply. The decode worker's `fetched` reply reaches the main thread from a different worker. When `fetched` arrives first, the slot is freed before `kept` is set, so a `prefetch([i])` in that gap fetches `i` a second time. The cost is one wasted fetch and nothing is drawn wrong.
- **N3**, AC26 says the export tuple "grows by exactly `clearCpuCanvas`". It grows by three. I judge the departure justified (item 2 below), but the plan's AC26 text should be amended by the lead so that the completion record matches it.

## Verified clean

The implementer's departures, each judged:

1. **Files outside the write list.** Each is needed and none is scope creep. `cpu.rs`: `raster_rgb_into` took no window, so routing D-29's existing `map_colour` step through `raster_color_windowed` is the smallest way to reach it. No formula is added and `ColourWindow::initial()` keeps the old entry byte-identical. The plan's "What invalidates evidence" already names `cpu.rs`. `stack-decode.worker.ts`: the `prefetch` echo is needed so the render worker can tell a prefetched frame from a show. `stack-workers.ts`: skipping `request` for a prefetch keeps the view's newest show from going stale, and `postStackRelease` is how `clear` reaches the decode workers under F-300's port scoping. I checked that `onFailed` matches only the told generation, so a failed prefetch never fails a show. `serve.rs` `LIBRARY_FILES`: `index.js` now imports `stack-view.js`, and without the entry the folder viewer's library route would miss the module. `events.test.ts`: an allowlist entry with a reason, and no second catalogue.
2. **Three exports in `VOLUME_EXPORTS`.** The plan's `:966` falls inside that tuple, so this is the tuple AC26 means. `cache_frame` is the "one new Session method" slice B allowed, and `set_colour_invert` follows from item 3. The render module stays inside its budget. Justified, with N3 for the AC text.
3. **Colour invert opt-in.** Justified. Without it, a session invert left set by an earlier MONOCHROME1 frame would invert colour on the folder viewer's remote route, which refuses colour invert by name. The plan's consumer map requires that route's bytes to stay unchanged. The Rust fixture asserts default off, then on.
4. **`invert` composed with MONOCHROME1 in the worker.** Justified, PS3.3 C.7.6.3.1.2. Verified by hand, by mutation and in Chromium (AC7).
5. **`show` flushes a pending display.** Justified. Without it the frame a show commits draws under the previous display. It is documented in `public-api.md` and `use.html`, and a test goes red when it is removed. `voi-lut-active` at commit follows plan item 13.
6. **AC9 to 1e-4.** Justified. The camera is `f32`, so "exactly" can only mean `f32` rounding, and the LLD says so.
7. **`error` as a direct `CustomEvent`.** Justified. `dispatchOnElement` refuses names outside `OCELLI_EVENTS`, and the plan asks for an `error` event named `voi-lut-active`.
8. **The window `resize` listener.** Justified. Chromium's emulated ratio change fires no media query change, and `resize()` posts nothing unless the box or ratio moved. A test covers both, and `destroy` removes the listener.
9. **`viewRef`** gets only a non-null view, and null on cleanup. Consistent with the plan's signature.
10. **A displayed frame evicted from the cache stays drawn.** The plan's premise, "outside the cache", was wrong, since a committed frame is cached. The visible contract holds because the committed samples are separate from the cache. `--memory` asserts the bitmap is unchanged after the 16-frame prefetch.
11. **The F-300 test change.** Justified. F-301 deliberately re-applies a kept wire at a resident show, because a prefetched frame was cached with no table. `accept_voi_lut` with an identical item returns `Ok(1)` before installing (`session.rs:890-892`), so for a frame that has one the extra accept is a no-op. The F-300 assertion is kept for a frame without a wire, and a new test covers the re-apply.

Also checked:

- **`cache_frame`** checks ticket, length, viewport, epoch, stack key and the one-or-three-sample shape in the same order as `commit_current_frame`. It decodes samples with `f32::from_le_bytes` as `remember_frame` does, and leaves committed samples, generation, state and drawn bytes unchanged (fixture asserted). The `Vec` it builds is on the prefetch path, not the draw loop, and `cache_committed_frame` already clones in the same way.
- **The colour draw** builds a `ColourWindow` per draw. Its `VoiTransform` window variant holds plain `f32` fields, so nothing is allocated in the render loop. No new `as` cast in Rust or TypeScript. `clear_cpu_canvas` uses `f64::from(u32)`.
- **Boundary**: `wasm-bindgen` only in `ocelli-wasm`. Only facts, the 96-byte state and the ring copy go up, so no pixels cross. The ring is drained at most once per animation frame (test and code).
- **Tiers**: `feature-availability.md` gives A, B and C rows for all three features. Without `OffscreenCanvas` the view refuses by name and draws nothing.
- **`README.md`, `use.html`, `more.html` and both package READMEs**: every API name, signature and behaviour sentence checked against the source. `openStackDecodePool(owner, options)`, the `5.8` numbering and the `#js-stack` anchor are correct.
- **`public-api.md` and `viewport.md`**: sentences checked against the code, apart from the `clear` sentence that D2 falsifies.

## Limitations and handoff

- `gate viewer-browser` and `gate viewer-browser-hosted` were not run, on the lead's instruction. `stack.mjs --cine` (AC24) was not run. It is the operator's measurement, and a Linux run is only a diagnostic. `bin/ocelli.sh wasm` was not rebuilt, so the size reading is from the existing `pkg`, built after the last Rust edit.
- The `--memory` AC30 row saw 2 pressure readings over 16 prefetches. The bound held at both, and the kept set is right.
- No GPU path is involved. Every observation is on the CPU raster in headless Chromium on Linux.
- The next owner is the implementer, for D1 to D3, followed by a fresh independent pass over the changed material.
