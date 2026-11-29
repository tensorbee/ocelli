# F-247 remote half, independent review pass 1

Commit under review: 1f38191c on b017cf1b, rows AC12, AC14, AC15 and AC24 of
`.claude/plans/F-247-design.md`. Review only, nothing fixed. Every build and
test ran with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f247r`.
The scratch target directories and the archive copies of b017cf1b and 1f38191c
used for attribution were deleted afterwards.

## Size attribution

Shipped modules, measured this session by `bin/ocelli.sh wasm`, `wasm-decode`,
`wasm-video` and `wasm-mpeg2` on the rebased tree, and on an archive of
b017cf1b built the same way with its own target directory:

| Module | b017cf1b | 1f38191c | Delta | Ceiling | Verdict |
|---|---:|---:|---:|---:|---|
| render | 2,219,649 | 2,224,256 | +4,607 | 2,317,649 | within |
| decode | 2,415,967 | 2,429,602 | +13,635 | 2,536,765 | within |
| decode gzip | n/a | 1,040,895 | n/a | 1,084,987 | within |
| video | 3,090,204 | 3,094,997 | +4,793 | 3,090,962 | **over by 4,035** |
| mpeg2 | 3,182,144 | 3,186,948 | +4,804 | 3,336,838 | within |

`python3 scripts/pin_and_size_check.py --with-size` exits non-zero on the
video module: "video wasm module is 3,094,997 bytes, over the 3,090,962 byte
ceiling". The base figure 3,090,204 matches the coordinator's sprint-tip
figure exactly.

**Attribution.** Unstripped raw cdylib builds by the AC13 method in
`docs/lld/build-targets.md` (`cargo build --release --target
wasm32-unknown-unknown -p ocelli-wasm --no-default-features --features
video-worker`, `RUSTFLAGS='--cfg web_sys_unstable_apis'`,
`CARGO_PROFILE_RELEASE_STRIP=none`), base 8,981,367 raw bytes and tip
8,991,939. `twiggy diff` nets +10,572 raw. Of that, 3,953 is the function-name
subsection and 461 the `__wasm_bindgen_unstable` section, both of which the
shipped build removes. The remaining code growth is all F-247 session-side
mask code:

| Symbol | Raw delta |
|---|---:|
| `Session::accept_presentation_mask` | +1,063 |
| `PresentationMask::decode` | +668 |
| `PresentationMask::new` (reached through `decode`) | +633 |
| `mask::decode_slot` | +412 |
| `accept_presentation_mask` export shim | +361 |
| `LocalKey::with` closure for the export | +291 |
| `Option<&PresentationMask>::cloned`, show_resident's restore | +250 |
| `maybe_catch_unwind` for the export | +235 |
| `PresentationMask::clone` | +230 |
| `CommittedFrame` cache instantiations, net of a `Brick` re-monomorphisation | about +240 |
| `[u8]::to_vec`, `Option<Box<[u8]>>` clone and eq, `MaskDisplay` eq, `f32` slice eq | +360 |
| `show_resident` +85, `CpuRaster::set_mask` +83, describe +82, `check_display` +79, `with_session` +77, `Budgeted::bytes` +62, `apply_mask_to_raster` +55, `clear_displayed_mask` +50 and smaller | about +650 |

**The video route never reaches any of it.** `packages/core/src/video.worker.ts`
and `video-folder.worker.ts` call only `alloc`, `bulk_ticket`,
`video_open_input`, `video_show`, `video_error`, `video_error_code`,
`copy_state` and `publishCpuConvertedRgb`. No video worker calls
`accept_presentation_mask`, `commit_cached_frame` or `show_resident`, and no
file under `crates/ocelli-wasm/src/video*` reaches the frame cache, the mask
setter or the accept. The render worker loads `/lib/ocelli-wasm/ocelli_wasm.js`,
the render module, never pkg-video. The bytes ship in the video module only
because `video-worker` implies `render-worker` and the `bind` export is
compiled under `render-worker`.

**Smallest fix, measured.** Two `#[cfg(not(feature = "video-worker"))]`
gates, applied in a scratch archive of 1f38191c and built with
`bin/ocelli.sh wasm-video`:

1. On the `bind::accept_presentation_mask` wasm-bindgen export
   (`crates/ocelli-wasm/src/session.rs:2078`). Alone this measured
   3,091,027, -3,970 bytes, still 65 over the ceiling.
2. Also on the resident restore block in `show_resident`'s Hit arm
   (`session.rs:768` to `:773`), with the video build calling
   `clear_displayed_mask()` there instead, which is the same behaviour
   because no video session ever holds a mask. Together these measured
   **3,090,658, -4,339 bytes, 304 under the ceiling** and 454 over the base.

No route changes behaviour: the render and decode modules do not set
`video-worker`, the video module's session mask is always `None`, and mpeg2
implies `video-worker` so it sheds the same bytes. The session's F-247 unit
tests that drive the resident restore need the same cfg, or the restore must
stay ungated in `cfg(test)`, so `cargo test -p ocelli-wasm --features
video-worker` does not go red. The alternative of a new cargo feature is
larger than this and buys nothing. No budget file is touched by either.

## Defects

**D1. The video module is 4,035 bytes over its ceiling.**
`crates/ocelli-wasm/src/session.rs:2078` and `:768`. Failure scenario:
`bin/ocelli.sh gate wasm` and `pin_and_size_check.py --with-size` fail on the
rebased tree, at 3,094,997 against 3,090,962. The growth is the session-side
mask code above, compiled into a module whose route never calls it. Fix: the
two cfg gates in the size section, measured at 3,090,658. No `--accept-video`.

**D2. The render worker's mask flag is never written, so hiding overlays is
undone by the next fresh frame.** `examples/folder-viewer/src/render-worker.js:438`
declares `let maskEnabled = true;` and nothing assigns it. `:1831` passes it
to every frame's accept, and the session's nonzero-ticket path sets
`self.mask_enabled = enable` (`session.rs:661`). Failure scenario: on a remote
masked series, press the overlay toggle off (the flag-only accept sets the
session flag false and the frame draws unmasked), then ArrowRight onto a frame
not yet resident. `commitHeld` accepts that frame's mask with `enable` true,
the session flag flips back to true, and the frame draws the shutter and
overlay while the toolbar button reads off. Every later resident return draws
masked too, because the restore reads the session flag. Fix: set
`maskEnabled = request.mask === 1` in `runCommands` when the flag-only accept
applies, or have the page send its flag on every frame batch. Add a browser
case for toggle off, then step to a fresh frame, then step back.

**D3. The toggle's batch clears the remote window and can be dropped or
overwrite a pending replay.** `examples/folder-viewer/src/page.html:4325`
queues `remoteQueueBatch(pair, owner, [], null, ...)`, and
`remoteFlushBatch` writes `batch.owner.remoteWindow = batch.remoteWindow`
(`page.html:3912`) unconditionally. Failure scenarios: (a) after one overlay
toggle on a remote grey frame, `owner.remoteWindow` is null, so a W/L drag
refuses with "The remote frame has no usable window." (`page.html:3707`).
(b) `remoteQueueBatch` returns early while `owner.queuedFrame !== null` or
`owner.facts` is null, so a press during a frame step flips the page flag and
never reaches the worker, leaving page and session disagreeing. (c) the
batch is not a full replay, so it replaces a camera replay queued in the
same animation frame. Fix: pass `remoteWindowCandidate(pair, owner)` and the
pending preset, or fold the mask flag into the next full replay rather than
an empty batch, and resend the flag on the next batch when a press is dropped.
Pin (a) in page-remote.test.ts by asserting `owner.remoteWindow` survives the
toggle.

**D4. An existing browser suite is red.**
`examples/folder-viewer/tests/browser/remote-display.mjs:437` still asserts the
removed sentence "This instance's shutter or overlay is not applied to the
remote display." on the BR corner. Run this session with the release viewer
from `ensureViewerBinary`: it fails with `text: ''` against that sentence.
`bin/ocelli.sh gate viewer-browser` runs this suite before `worker.mjs`
(`bin/ocelli.sh:362`), so the gate goes red. AC17 requires unchanged suites to
pass. Fix: the quadrant instances carry no mask, so the expectation becomes
the empty notice, with a comment naming F-247's remote half as the reason.

**D5. Every staged instance pre-sizes the full mask wire, masked or not.**
`crates/ocelli-wasm/src/remote.rs:834` allocates `vec![0_u8; max]` for every
image stage. The plan's remote section reserves the wire maximum "when
staging a masked instance" and says "Unmasked frames retain no mask buffer"
(plan, remote route bullets). Failure scenario: a 4096 by 4096 unmasked CT
instance costs 4,194,348 zeroed bytes of decode-worker linear memory, and an
8192 by 8192 instance 16,777,260, which wasm memory never returns. Fix:
reserve at stage only when a whole-object presence probe finds an overlay
group or a shutter, or reserve lazily at the first masked decode, which the
plan allows outside the render loop, and take the address then.

## Smells

**S1. The route glue around the shared decision exists twice.**
`crates/ocelli-wasm/src/remote.rs:2198` `build_frame_mask` copies
`examples/folder-viewer/src/preview.rs:1411` `build_mask`, including the
overlay display `MaskDisplay::PValue(0xFFFF)` and the absent-value rule. The
arithmetic itself stays once in `ocelli-pixel` and `ocelli-dicom`, but a
change to the overlay display in one copy would diverge the routes and only
AC12's one fixture would notice. Fix: one `frame_presentation_mask(parsed,
frame, colour)` in `ocelli-dicom` returning the mask and the outcome, called
by both routes.

**S2. No worker test touches the commands `mask` field.**
`examples/folder-viewer/src/render-worker.test.ts` has no mask case, and
`worker.mjs` never presses the toggle. The flag-only accept, the
"names the frame it toggles" refusal, a mask-only batch, and a batch carrying
both `mask` and F-246's `interpolation` pair are all unexercised at worker
level, and D2 would have gone red under the first of them. The merged
allowlist itself is correct: a mask-only batch validates and applies through
the frame branch, an interpolation batch is unchanged, and a batch carrying
both flips the flag first and then publishes the interpolation trial once
with the new mask state. Fix: render-worker.test.ts cases for each of the
four, plus the browser toggle case in D2.

**S3. Each accepted mask is held three times and charged once.**
`session.rs` keeps `self.mask`, `CpuRaster::set_mask` clones into the raster
(`crates/ocelli-render/src/cpu.rs:273`), and the cache entry holds a third
copy, the only one `Budgeted::bytes` charges. At 8192 by 8192 with both
planes that is 16 MiB per uncharged copy. Fix: one owner, with the raster
borrowing or the session dropping its copy once the raster and cache hold
one, or charge and document the extra copies.

**S4. Two different outcomes share the `refused-mask` token.**
`examples/folder-viewer/src/decode-worker.js:220` maps code 8, a reader
refusal with an unnamed reason, to `refused-mask`, and `render-worker.js:1832`
writes the same token for a session wire refusal and for a stale accept
(code 0). The page cannot tell an unread overlay from a rejected wire, and a
stale accept is not a mask refusal. Fix: a distinct token for code 8, such as
`refused-reader`, and no notice rewrite on code 0.

**S5. AC12's fixture cannot see a transposed index.**
`examples/folder-viewer/tests/remote_route.rs:604`. The frame is 4 by 4 and
the set bit is image (1,1), row-major index 0, which is invariant under a
row and column swap and under a columns-for-rows extent swap. A route that
indexed its mask column-major would still agree byte for byte. Fix: move the
bit to (1,2), or use a 4 by 2 frame, and recompute the hand bytes.

**S6. A throw from the mask accept fails the frame instead of drawing it
unmasked.** `render-worker.js:1831`. `acceptPresentationMask` throws on an
allocation refusal or an export trap after the frame has committed, and
`commitHeld` then never sets `keptFrames` or `publication`. D8 says a refused
accept leaves the new frame unmasked and names the refusal. Fix: catch around
the accept, release the slot and set the refusal token.

## Nitpicks

**N1.** `render-worker.js:385`, "present or absent together with nothing else
new" now sits beside F-246's `interpolation` pair and reads as a constraint
the code does not enforce. Say instead that `mask` is independent of the
interpolation pair.

**N2.** `examples/folder-viewer/src/decode-worker.test.ts:58` `MASK_PTR = 16384`
is the same address as `PANIC_PTR` at `:60`, so a masked decode fixture
overwrites the panic record region.

**N3.** `CHANGELOG.md:740`, under Unreleased, still says the remote display
does not apply shutters or overlays and that the story is in progress.

**N4.** `session.rs:651` checks the mask's pixel count only. The plan's
remote bullets name "current extent". Compare columns and rows.

**N5.** `examples/folder-viewer/tests/browser/worker.mjs:323`
`async function freePort() {  const server = createServer();` lost its line
break in the merge.

## The three departures

1. **The `presentation` field carries a closed notice code, not the overlay
   bit count and shutter state.** Within the constraints: the field stays
   plain, carries no mask byte, and gives the page exactly the conditions it
   must name (absent value, refusal by reason), which is all the page reads.
   The record's one reserved u32 cannot hold both a count and a state without
   changing F-202's approved 76-byte record. But it replaces F-202's
   "reserved is zero" validation and a named plan field, so it **needs a lead
   ruling recorded in the plan**, naming the token vocabulary and S4's
   collision.
2. **The remote notice goes to the cell's BR corner, not `#remote-state`.**
   Sound: it matches the local route's corner notice, it keeps F-202's status
   line at its exact-equality sentence, and the pre-existing review D1 put the
   unapplied-mask notice there. The plan names `#remote-state` in decision 4,
   the approach list and the consumer map, so it **needs a lead ruling
   recorded in the plan**.
3. **AC15's browser valid retry is a fresh decode, with the same-frame retry
   pinned in Rust.** Defensible: after a refused accept the frame is cached
   unmasked and the real route never redelivers that frame's mask short of
   restaging. The Rust test
   `a_wrong_length_mask_refuses_and_the_valid_retry_draws_its_own_mask`
   pins N+1's own mask, a distinct bit, through `draw_settled_committed`. The
   browser half retries frame 0 rather than N+1, its frames all carry the same
   top-level overlay so "N+1's own" is unobservable there, and it observes no
   settled draw. The AC text says otherwise, so it **needs a lead ruling
   recorded in the plan**.

## Verified clean

- AC12: `the_two_routes_draw_one_masked_frames_grey_bytes` runs the local
  preview and the decode route's own wire through the real
  `accept_presentation_mask` and `draw_committed_mono` at device extent equal
  to source extent, on the Grey preset. The mask changes the compared byte at
  index 0 from 128 to 255, so a route that drops the mask or drifts the
  overlay value goes red. The two-quantizer working recomputes: 127.819 gives
  `display_index` 128 and `reference_ramp_index` floor(513.28) = 513,
  513 x 255 / 1023 = 127.87, which rounds to 128. 0xFFFF gives 255.0 exactly on
  both.
- AC14: the Rust charge, identical-reaccept, eviction, refusal with a
  following resident miss, stale-before-accept, three-frame step with
  distinct masks, and cleared-source tests all assert bytes and charges. An
  omitted mask charge, a missing restore or a wrong-frame restore each fails
  one. The browser step 0, 1, 0 asserts decodes `[0, 1]` and the masked bytes
  `[255, 64, 128, 255]` on the return.
- AC15: the Rust refusal leaves `[128, 128, 128, 128]` and the retry draws
  `[128, 255, 128, 128]`. The browser shortened wire refuses by name and draws
  `[0, 64, 128, 255]`, and an omitted field draws unmasked.
- AC24: the page-inbound Worker wrap sees no ArrayBuffer and no `mask` field
  in any inbound message, every facts object carries a string token, the page
  posts on no port, and the source checks pass.
- Wire bound: 44 + 2 x ceil(8192 x 8192 / 8) = 16,777,260, checked
  arithmetic, matching the plan. The header is 12 + 2 x 16 = 44.
- No `as` cast and no new rounding in the diff. `u32::try_from`,
  `u64::from` and checked arithmetic throughout. The P-value 0xFFFF scale is
  exactly 255.0.
- The mask decision exists once in `ocelli-pixel`'s `display_value` and the
  reader, and the raster's substitution is the local half's code. No pixel or
  mask byte reaches the page.
- README.md and more.html describe the remote display as applying the mask,
  which holds for the default-on state. D2 and D3 make the toggle sentence
  untrue on the remote route until fixed. use.html makes no remote-specific
  claim and stays true.
- Commands run, all exit 0 unless stated: `cargo test -p ocelli-wasm
  --no-default-features --features decode-worker` (53 passed), `cargo test -p
  ocelli-wasm` (88 passed), `cargo test -p ocelli-folder-viewer` (633
  passed), clippy with `-D warnings` on ocelli-wasm in both feature sets,
  ocelli-folder-viewer, ocelli-cache, ocelli-pixel and ocelli-render, the
  decode-worker wasm32 `cargo check`, `cargo fmt --all --check`, `npm run
  lint`, `npm run typecheck`, `npx vitest run examples/folder-viewer` (563
  passed), `worker.mjs` with `F202_VIEWER_BINARY`, `bin/ocelli.sh gate docs`,
  `python3 scripts/prose_check.py`, `scripts.tests.test_pin_and_size_check`
  (89 passed) and the parse-based duplicate scan (clean). **Failed:**
  `pin_and_size_check.py --with-size` (D1) and `remote-display.mjs` (D4).
- Size: render, decode, decode gzip and mpeg2 are inside their ceilings with
  no budget file edited. The plan's single decode re-measure with a recorded
  cause is still open and belongs to the sprint-end measurement batch.

F-247 remote half, pass 1: 5 defects, 6 smells, 5 nitpicks.

Verdict: not ready. D1 blocks the slice, and D2 to D5 must be fixed before
pass 2. The three departures each need a lead ruling recorded in the plan.
