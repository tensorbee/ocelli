# F-247 remote half, independent review pass 2

Commit under review: ac7cf5fb, fix round 1 on 1f38191c, answering
`.claude/reviews/F-247-remote-pass-1.md` under the lead rulings at the end of
`.claude/plans/F-247-design.md`. Review only, nothing fixed. Cargo ran with
`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f247r`,
and the video module with `target-f247r-wasm`. Every mutation was restored
with `git checkout` and the tree is as found.

## Size

`bin/ocelli.sh wasm-video` rebuilt this session: **3,090,445**, 517 under
the 3,090,962 ceiling. `python3 scripts/pin_and_size_check.py --with-size`
exits 0 with render 2,223,909, decode 2,429,812, decode gzip 1,040,926 and
mpeg2 3,182,385, all inside their ceilings, no budget file touched and no
`--accept` flag. Only the video module was rebuilt here, and the other three
are the implementer's builds from this tree.

`accept_presentation_mask` appears in `pkg/ocelli_wasm.js` and in none of
`pkg-video`, `pkg-mpeg2` or `pkg-decode`. `packages/core/src/video.worker.ts`
and `video-folder.worker.ts` import only `holdSessionBytes`, `writeCommands`
and `packCommands` from the session glue, and no video worker calls
`show_resident`, `commit_cached_frame` or the accept. The resident restore is
`#[cfg(not(feature = "video-worker"))]` and the video build clears instead,
which is the same behaviour because no video session can hold a mask once the
only export that sets one is compiled out.

## Pass 1 findings

| Finding | Verdict | Evidence |
|---|---|---|
| D1 video over ceiling | closed | 3,090,445 measured, both cfg gates at `session.rs:2104` and `:785`, the two restore tests gated the same way, `cargo test -p ocelli-wasm --no-default-features --features video-worker` 251 passed |
| D2 `maskEnabled` never written | closed, with D1 below | `render-worker.js:1590` assigns it on an applied flag-only accept. Mutation (assignment removed) turns `keeps a fresh frame's accept off after the toggle turned the flag off` red |
| D3 toggle batch | closed | `remoteQueueMaskFlag` folds into a pending replay, waits out a step through `remoteMaskPending`, and queues with `remoteWindowCandidate`. Mutation to `null` window turns `keeps the owner's remote window through the toggle's flush` red. Mutation removing the fold and the replay's pending flag turns `rides the frame step's own replay` and `folds the flag into a pending camera replay` red |
| D4 `remote-display.mjs` red | closed | expectation is now the empty notice, `bin/ocelli.sh gate viewer-browser` ALL GREEN |
| D5 mask wire pre-sized for unmasked | closed | reserved at the first masked decode, `remote.rs:1251`. Mutation restoring the stage-time reservation turns `an_unmasked_instance_allocates_no_mask_wire` red |
| S1 route glue twice | closed | one `frame_presentation_mask` in `ocelli-dicom/src/overlay.rs:195`, called by `preview.rs` `build_mask` and `remote.rs` `build_frame_mask`, each now only a mapping onto its own vocabulary. AC12 still runs the local preview and the decode route's own wire through the real accept and `draw_committed_mono` |
| S2 no worker mask test | closed for the worker, see S1 below | six cases in `render-worker.test.ts`: mask-only batch, frame-less refusal, mask plus interpolation ordering, D2's fresh frame, code 2, code 0, and the throw |
| S3 mask held three times | closed | one `Rc<PresentationMask>` built at `session.rs:670`, shared by the session, `CpuRaster::set_mask` and `CommittedFrame::set_mask`, the restore takes `mask_shared()`. No deep clone of a mask remains in the session. The charge is one holding, pinned by `a_committed_frame_holds_one_mask_by_reference_and_charges_it_once` (pointer-equal handle) and `an_accepted_mask_is_held_once_and_charged_once_across_the_restore`. See N3 |
| S4 shared `refused-mask` | closed | code 8 is `refused-reader`, the session's wire refusal (export answer 2) and a caught throw are `refused-mask`, a stale accept (answer 0) is `stale-mask`. Page sentences: `refused-*` maps to "The overlay and shutter could not be read: " plus the suffix, `absent-value` and `stale-mask` to their own sentences, `none` to the empty notice. `remote.rs` codes 0 to 9 and `PRESENTATION_TOKENS` agree index for index with `OverlayReason::token`. See N4 |
| S5 index-0 fixture | closed | the set bit is overlay (1,2), image index 1. Mutation transposing `overlay_bits`' index turns `the_two_routes_draw_one_masked_frames_grey_bytes` red at the hand bytes |
| S6 throw fails the frame | closed | `render-worker.js:1843` catches, the wrapper releases the ticket in its own catch. Mutation rethrowing turns `draws the committed frame unmasked when the accept throws, and names the refusal` red |
| N1 | closed | the comment says `mask` is independent of the interpolation pair |
| N2 | closed | `MASK_PTR = 32768`, clear of the panic record at 16384 |
| N3 | closed | CHANGELOG line rewritten, see below |
| N4 | closed | per-axis compare at `session.rs:660`, pinned by `a_mask_extent_that_only_swaps_the_axes_refuses` |
| N5 | closed | the line break is restored |

## The rulings

- Cfg gates keep the mask path out of the video build: done as ruled.
- Closed notice code, each outcome its own code: done. The F-202 record table
  at `.claude/plans/F-202-design.md:1220` names it and is true of
  `remote.rs` (0 none, 1 absent value, 2 to 7 the six reader reasons, 8 an
  unnamed reader reason, 9 extent) and of `decode-worker.js`, which refuses a
  code past the table. See N2.
- The remote notice on the remote cell's corner: done, `paintOverlays`
  writes BR, and `#remote-state` keeps F-202's sentence (`state.textContent`
  is still `SHOWN` in the stale-mask case).
- AC15's browser retry: `worker.mjs:711` toggles the retried frame 0 off and
  on and waits for each settled draw, `[0, 64, 128, 255]` then
  `[255, 64, 128, 255]`, so the retried frame's settled draw carries its own
  mask. The same-frame retry stays pinned in Rust.
- One builder, one held copy: done, see S1 and S3 above.

The `cargo fmt --all` write run: every file in ac7cf5fb is either a file of
the slice or one the two rulings require (`overlay.rs`, `lib.rs` re-export,
`preview.rs`, `cpu.rs` and its two test files for the `Rc` handle,
`image_cache.rs`). The test-file hunks are the `Rc::new` wraps and an import
reorder, with no assertion moved. The tree has no other change.

CHANGELOG.md:740 is true of the default-on state and of the corner notices,
except where D1 below makes "through the same toggle" untrue.

## Defects

**D1. A remote render session never learns the page's mask flag unless the
toggle is pressed while it owns the cell, so the remote frame can draw the
opposite mask state from the toolbar.**
`examples/folder-viewer/src/render-worker.js:442` starts `maskEnabled` at
`true`, the stage message (`page.html:2766`, `:2907`) carries no flag, and
the page sends one only through `remoteQueueMaskFlag`, which the toggle calls
only for a viewport the remote owner already holds (`page.html:4363`).
`remoteReplayView` adds the flag only while `remoteMaskPending` is non-null,
which it is not once a press has been sent. Failure scenarios: (a) press the
overlay toggle off on the local study, then Display a remote masked instance.
`remotePairEnsure` (`page.html:2551`) spawns a fresh render worker, the first
frame's `acceptPresentationMask` runs with `enable` true, and the remote frame
draws the overlay and shutter while the button reads off. (b) toggle off
while the remote cell is shown (worker records false), Show local, toggle on
(local only, nothing sent), Display again on the reused pair: the remote frame
draws unmasked with the button on, so a file's shutter and overlay are
silently absent. Pass 1's D2 fix offered this second route ("or have the page
send its flag on every frame batch") and the chosen worker-side record does
not cover a session that never saw a press. Fix: send the page's flag on the
stage message, or on every remote frame's initial presentation replay, so the
worker's record is always the page's. Add a page-remote test that toggles off
before Display and asserts the first replay carries `mask: 0`, and the
browser case in S1.

## Smells

**S1. Pass 1's D2 browser case is still absent.** Pass 1 asked for "a browser
case for toggle off, then step to a fresh frame, then step back", and S2 for
"the browser toggle case in D2". `worker.mjs` presses the toggle only on the
retried frame 0 (`:716`, `:728`) and never steps after a press. The worker
test pins the enable flag sent, but no test observes the drawn bytes of a
fresh frame or a resident return after the toggle turned the flag off, which
is where D2's pixel went wrong. Fix: after the AC15 toggle pair, toggle off,
step to a not-yet-resident frame and back, and assert unmasked bytes at both.

## Nitpicks

**N1.** `examples/folder-viewer/src/decode-worker.js:946` still says the mask
is written "into the pre-sized buffer the stage reserved". It is now reserved
at the first masked decode.

**N2.** `.claude/plans/F-202-design.md:3065`, `:3097` and `:3199` still say
the facts record's reserved field "remains 0" and "RESERVED0 bytes remain
unchanged", which the amended table at `:1220` now contradicts for a masked
frame. A one-line pointer to the F-247 amendment beside each keeps the plan
consistent.

**N3.** `CommittedFrame::bytes` charges `heap_bytes()` plus
`size_of::<PresentationMask>()`, but the one holding is now an `Rc`
allocation carrying two counters beside it, 16 bytes on a 64-bit host and 8
on wasm32, which the comment "the one holding's own bytes" does not count.

**N4.** `session.rs` `bind::accept_presentation_mask` maps every error other
than `Mask` to 0, so a `SessionError::Length` would reach the page as
`stale-mask` ("The frame changed before its mask was accepted."). The worker
always passes the allocation's own length, so this is unreachable today, but
the token would then name the wrong outcome. A distinct answer for `Length`
keeps each outcome its own code.

## Verified clean

- AC12 compares real draws through the shared builder, with the bit off index
  0 and off the diagonal, and the two-quantizer working holds unchanged.
- The lazy mask reservation never grows the buffer past the first
  reservation: one instance has one extent, and the address is taken at full
  length. The JS reads `mask_ptr` and `mask_len` after each decode against
  the current `memory.buffer`.
- `frame_presentation_mask` answers a mask only beside `None` and
  `AbsentValue`, and both callers' `unreachable!` arms match that.
- No `as` cast and no new rounding in the fix.
- Commands, all exit 0: `cargo test -p ocelli-wasm` (90 passed),
  `--no-default-features --features decode-worker` (53),
  `--no-default-features --features video-worker` (251),
  `-p ocelli-folder-viewer` (634), `-p ocelli-pixel` (200), `-p ocelli-dicom`
  (492), `-p ocelli-cache` (113), `-p ocelli-render` (284), clippy
  `--all-targets -- -D warnings` on each of those eight lines,
  `cargo fmt --all --check`, `npm run lint`, `npm run typecheck`,
  `npx vitest run examples/folder-viewer` (575 passed),
  `bin/ocelli.sh gate viewer-browser` (ALL GREEN, including
  `remote-display.mjs` and `worker.mjs`), `bin/ocelli.sh gate docs`,
  `python3 scripts/prose_check.py`, `pin_and_size_check.py --with-size` and
  the parse-based duplicate scan (clean).
- Mutations, each red then restored: D2, D3 (window and fold or step), D5,
  S5, S6.

F-247 remote half, pass 2: 1 defect, 1 smell, 4 nitpicks.

Verdict: not ready. Every pass 1 finding is closed and the video module is
inside its ceiling, but D1 leaves a remote frame able to draw the opposite
mask state from the toolbar, and S1's browser case is the test that would
have shown it. Fix both before pass 3.
