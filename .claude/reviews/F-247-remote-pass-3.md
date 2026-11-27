F-247 remote, pass 3: 1 defect, 1 smell, 4 nitpicks.

# F-247 remote half, independent review pass 3

Commit under review: 7b6daeb5, fix round 2 on ac7cf5fb, answering
`.claude/reviews/F-247-remote-pass-2.md` under the lead rulings at the end of
`.claude/plans/F-247-design.md`. Review only, nothing fixed. Cargo ran with
`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f247r-rev`,
and every wasm32 build and the browser gate with `target-f247r-rev-wasm`.
Every mutation was restored with `git checkout`. The docs gate and the
browser gate created `target/` inside the worktree (`f216-runs` and
`f245-launcher-debug`, both born during this review), and it was removed.
The tree is as found apart from this file.

## Size

`python3 scripts/pin_and_size_check.py --with-size` exits 0 after the
browser gate rebuilt the render and decode modules from this tree: render
2,223,929 (pass 2 read 2,223,909, the 20 bytes are this round's `Length`
arm), decode 2,429,812, decode gzip 1,040,926, video 3,090,445, mpeg2
3,182,385, all inside their ceilings, no budget file touched.

Decode against the sprint tip's record of 2,415,967 is +13,845 raw (0.57
percent, ceiling 2,536,765) and +7,605 gzip. Attribution: both trees built
with `cargo build --release --target wasm32-unknown-unknown -p ocelli-wasm
--no-default-features --features decode-worker` and
`CARGO_PROFILE_RELEASE_STRIP=false`, the sprint tip from a `git archive` in
scratch, then `twiggy diff`. Of +22,709 unstripped, 5,909 is the name
section the shipped strip removes. The rest is the mask builder this branch
links into the decode build: `ocelli_dicom::overlay::read_overlays` 6,277,
`presentation_mask` 804, `Shutter::hides` 703, `is_values` 508,
`frame_presentation_mask` 363, `has_presentation_mask` 341 and the small
overlay helpers, `PresentationMask::new` 633, `encode` 296 and
`encode_slot` 297, `cie_lab_to_linear_srgb` 307 for the CIELab display
values, `decode_staged` +457 and the two exports `mask_ptr` and `mask_len`.
No render, session or accept code appears, and nothing outside the mask
path grows. This is expected: the plan has the decode worker build the
frame's mask from the parse it already holds and send the wire, and
`.claude/plans/F-247-design.md:1034` names the two exports and the builder
as the cause of a decode re-measure through F-202's AC11 accept path. That
accept has not run, so `ci/wasm-decode-size.json` is stale against the
built module, which is the plan's measured step at the sprint's measurement
batch rather than a finding here.

## Pass 2 findings

| Finding | Verdict | Evidence |
|---|---|---|
| D1 flag never reaches a fresh session | closed | `page.html:2911` puts `mask` on the stage, `render-worker.js:1475` records it after a successful stage, `:1119` admits only 0 or 1, and `page.html:3605` passes the page's flag as the first replay's override for every remote frame. Mutations, each red then restored: stage field removed (2 page-remote cases red), stage field fixed at 1 (1 red), first-replay override removed (2 red), the worker's stage record removed (`records the stage message's mask flag for a fresh frame's accept` red) |
| S1 stepped-frame browser case | closed, see D1 and S1 below | `worker.mjs:741` toggles off, steps to frame 1 and back, and asserts `[0, 64, 128, 255]` on each with the toggle reading off |
| N1 decode-worker comment | closed | `decode-worker.js:946` now says the buffer is reserved at the first masked decode. See N2 for the same wording elsewhere |
| N2 F-202 plan lines | partly closed, see N1 | pointers added at `:3065`, `:3097` and `:3200` |
| N3 `Rc` counters | closed | see below |
| N4 `Length` refusal code | closed, see N3 and N4 | `session.rs:2122` answers 3, `render-worker.js:1864` names `wrong-length`, `page.html:4026` gives it its own sentence, a render-worker case and a page-remote case pin both ends |

N3 by hand. `Rc<T>` allocates `RcBox<T>`, `repr(C)` with two `Cell<usize>`
counters before the value. `PresentationMask` (`ocelli-pixel/src/mask.rs:74`)
holds two `u32`, two `Option<Box<[u8]>>` and the display slots, so its
alignment is at most `usize` on both targets, no padding follows the
counters, and the allocation is exactly `2 * size_of::<usize>() +
size_of::<PresentationMask>()`. On this aarch64 host that is 16 plus the
descriptor, and on wasm32 `usize` is 4 bytes, so 8. The charge is written
as `2 * size_of::<usize>()` in `ocelli-cache/src/image.rs:493`, evaluated
for the compiling target, so the render module the page ships charges 8,
and the four tests compute the same expression rather than a literal.

## The S1 question

The browser case tests what pass 2 asked: real drawn bytes on a fresh
frame and on a resident return with the toggle off. Frame 1 is fresh
because the preceding AC15 retry restaged and released the session's
cache, so only frame 0 was resident.

The implementer's observation is expected and is not a weakness of the
case. After this round a fresh frame is kept unmasked by two independent
prongs: the commit-time accept carries the worker's record
(`render-worker.js:1862`), and the frame's first replay carries the page's
flag, whose flag-only accept runs before the frame is eligible to publish
(`publication.eligible` is false until a commands batch applies). Either
prong alone produces the right pixel, so only the compound mutation goes
red. I confirmed each prong is pinned on its own: the commit accept forced
to `true` turns `keeps a fresh frame's accept off after the toggle turned
the flag off` and `records the stage message's mask flag for a fresh
frame's accept` red, and the replay and stage mutations are listed above.
The browser case is therefore not redundant: it is the one observation of
the drawn pixel, and the unit tests pin the parts.

One prong is untested by any test, which is S1 below.

## Defects

**D1. The new S1 block leaves the overlay toggle off, so the AC15 omitted
mask browser case that follows it no longer tests anything.**
`examples/folder-viewer/tests/browser/worker.mjs:747` presses the toggle off
and the block ends without pressing it on. The next case (`:776`) arms the
`omit` tamper, re-displays and asserts `[0, 64, 128, 255]` with "an omitted
mask buffer leaves the new frame unmasked". With the toggle off, the
re-display's stage and first replay both carry `mask: 0` after this round's
D1 fix, so frame 0 draws unmasked whether or not the mask was omitted.
Mutation: the tamper mode changed from `omit` to `none`, so the real mask
travels, and `worker.mjs` stays green (`F202_VIEWER_BINARY` set to the gate's
release viewer). With one added `page.click("#toggle-overlays")` before the
arm, the same `none` mutation goes red at that assertion and the real
`omit` passes. AC15 (`.claude/plans/F-247-design.md:1172`) names the
browser case as half of its evidence, and CLAUDE.md asks that a test fail
when the code is wrong. Fix: press the toggle back on at the end of the S1
block and assert it reads on, or move the block after the omit case, then
confirm the `none` mutation turns the omit case red.

## Smells

**S1. The resident restore's enable gate has no test.**
`crates/ocelli-wasm/src/session.rs:788`, `let applied = if self.mask_enabled
{ shown_mask } else { None }`, mutated to `let applied = shown_mask`, leaves
`cargo test -p ocelli-wasm` green (90 passed). The browser case cannot see
it, because the return's first replay now sends the flag and its flag-only
accept reapplies the session's state before the frame may publish. The
session contract the doc comment states, a disabled session draws a resident
frame unmasked, is therefore held only by a page behaviour, and any other
caller of the session that does not resend the flag on a resident show
would draw the opposite state silently. Fix: a session test that accepts a
mask on frame 0, turns the flag off with the flag-only accept, steps to an
unmasked frame, returns through `show_resident`, and asserts the raster
holds no applied mask with no further accept. Mutate the gate and confirm
it goes red.

## Nitpicks

**N1.** The three F-202 pointers (`.claude/plans/F-202-design.md:3065`,
`:3097`, `:3200`) say the reserved word carries the code "for a masked
frame" and send the reader to "the amended record table under F-247". The
codes that are nonzero are mostly frames with no applied mask: codes 2 to
9 are reader refusals and the extent refusal, which build no mask, as pass
2 recorded. No heading is named F-247. The table is at `:1220`, under
"### 1. The decode route in `ocelli-wasm`". Say "carries the closed
presentation notice code, nonzero when the frame's notice is due" and cite
the line.

**N2.** `scripts/pin_and_size_check.py:101` still calls `mask_ptr` "the
pre-sized wire buffer's address", the wording pass 2's N1 corrected in
`decode-worker.js`. The buffer is reserved at the first masked decode.

**N3.** The `wrong-length` sentence, "The overlay mask was not the length
the session accepted." (`page.html:4026`), uses "accepted" for a refusal.
"the length the session expected" says what happened.

**N4.** The export's error-to-answer table (`session.rs:2120` to `:2124`,
`Mask` 2 and `Length` 3) is exercised only through the worker tests' fake
glue, which returns a chosen code. No Rust test calls
`bind::accept_presentation_mask`, so a change of `Length => 3` back to 0
would be caught by nothing. The outcome is unreachable from the shipped
worker, as pass 2 said, so a nit, but one bind-level case over a
mismatched `len` pins the code the page now names.

## Verified clean

- The stage `mask` key is in the stage allowlist and validated before
  anything is recorded, a refused stage records nothing, and a mask value
  other than 0 or 1 is refused by name.
- The first replay's override and `remoteMaskPending` agree: the pending
  value is always the page's current flag, so the send that carries the
  override answers a pending press of the same value and never strands a
  different one.
- Every remote image frame now sends a flag-only accept on its first
  replay, including unmasked and RGB frames. The session answers 1 for any
  displayed identity and applies `None` when it holds no mask, and the
  browser gate's unmasked and RGB remote cases stay green.
- No `as` cast and no new rounding in the round.
- Commands, all exit 0: `cargo test -p ocelli-wasm` (90 passed),
  `--no-default-features --features decode-worker` (53),
  `--no-default-features --features video-worker` (251),
  `-p ocelli-folder-viewer` (634), `-p ocelli-cache` (113),
  `-p ocelli-dicom` (492), clippy `--all-targets -- -D warnings` on each of
  those six lines, `cargo fmt --all --check`, `npm run lint`,
  `npm run typecheck`, `npx vitest run examples/folder-viewer` (580 passed),
  `bin/ocelli.sh gate viewer-browser` (ALL GREEN), `bin/ocelli.sh gate
  docs` (ALL GREEN), `python3 scripts/prose_check.py`,
  `pin_and_size_check.py --with-size` and the parse-based duplicate scan
  (clean).
- Mutations, each red then restored: the stage field removed and fixed at
  1, the first-replay override removed, the worker's stage record removed,
  the commit accept forced on, and D1's tamper and toggle pair. Green, and
  reported: S1's resident gate, D1's `none` tamper with the toggle left off.

F-247 remote half, pass 3: 1 defect, 1 smell, 4 nitpicks.

Verdict: not ready. Pass 2's D1 is closed on both prongs with each prong
pinned, and the decode growth is the mask builder the plan puts in the
decode build. The new browser block, though, silently empties the AC15
omitted-mask case after it, and the session's resident enable gate is held
by no test. Both are small test fixes. Fix them before pass 4.
