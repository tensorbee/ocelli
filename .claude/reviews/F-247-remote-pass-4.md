F-247 remote, pass 4: 0 defects, 0 smells, 2 nitpicks. Verdict: ready.

# F-247 remote half, independent review pass 4

Commit under review: 8aec72fe, fix round 3 on 7b6daeb5, answering
`.claude/reviews/F-247-remote-pass-3.md` under the lead rulings at the end of
`.claude/plans/F-247-design.md`. Review only, nothing fixed. Cargo ran with
`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f247r-rev`,
and every wasm32 build and the browser gate with `target-f247r-rev-wasm`.
Every mutation was restored with `git checkout`. The browser gate created
`target/f245-launcher-debug` inside the worktree, the standalone resolution
of the release viewer for the D1 mutation built `target/release` there, and
the docs gate created `target/f216-runs`. Each was removed. The tree is as
found apart from this file.

## Size

`python3 scripts/pin_and_size_check.py --with-size` exits 0 after the
browser gate rebuilt the modules from this tree: render 2,223,929, decode
2,429,812, decode gzip 1,040,926, video 3,090,445, mpeg2 3,182,385, each
byte-identical to pass 3's reading and inside its ceiling. This round
changed only tests, comments and one page sentence, so no module moved. No
budget file is touched. The decode attribution pass 3 recorded still
stands, and `ci/wasm-decode-size.json` remains the measured step of the
sprint's measurement batch.

## Pass 3 findings

| Finding | Verdict | Evidence |
|---|---|---|
| D1 toggle left off before the AC15 omitted-mask case | closed | `worker.mjs:776` presses the toggle back on, waits for the 255 at the masked pixel, asserts the toggle reads on and the settled draw is `[255, 64, 128, 255]`. Mutation: the arm at `:793` changed from `omit` to `none`, `worker.mjs` run alone against the release viewer goes red at "an omitted mask buffer leaves the new frame unmasked" (actual 255, expected 0). Restored, and the full browser gate is green |
| S1 resident restore gate untested | closed | `a_resident_return_with_the_flag_disabled_restores_no_mask` (`session.rs:4872`). Mutation: `session.rs:788` `let applied = if self.mask_enabled { shown_mask } else { None }` replaced with `let applied = shown_mask`, the test goes red at `:4912`, 82 passed 1 failed. Restored |
| N1 F-202 pointers | closed | `.claude/plans/F-202-design.md:3065`, `:3097` and `:3201` now say "nonzero when the frame's notice is due" and name the record table under "1. The decode route in `ocelli-wasm`" |
| N2 `mask_ptr` wording in the size script | closed | `scripts/pin_and_size_check.py:101` says the buffer is reserved at the first masked decode. The same wording survives in `remote.rs`, see N1 below |
| N3 `wrong-length` sentence | closed | `page.html:4026` and `page-remote.test.ts:1570` read "the length the session expected" |
| N4 accept answer table | closed | the mapping moved to `accept_answer` (`session.rs:1886`), the bind export calls it, and `the_mask_accept_refusals_answer_the_codes_the_page_names` drives a real `Length` and a real `Mask` refusal through the session and pins 3, 2 and 0. Mutations, each red then restored: `Length => 3` to `0`, and `Mask => 2` to `3` |

The bind export's own call, `.map_or_else(super::accept_answer, ...)`, is
wasm32 only and is reached natively by nothing. It is one line with no
arithmetic and the worker tests pin the codes it forwards, so this is
recorded rather than raised.

## Fresh look at the remote half

`git diff sprint/s49...HEAD`, focused on the mask arithmetic and the
boundary.

- **One decision, both routes.** `frame_presentation_mask`
  (`ocelli-dicom/src/overlay.rs:545`) is the only builder. The remote
  `build_frame_mask` (`remote.rs:2230`) and the local `build_mask`
  (`preview.rs:1411`) both call it with the same 0-based frame index that
  `read_overlays` checks against the declared count, and both derive the
  colour flag from the same photometric test, MONOCHROME1 and MONOCHROME2
  monochrome, everything else colour.
- **C.9.2 arithmetic.** The mask extent is image Rows and Columns
  `(0028,0010)` and `(0028,0011)`, never the overlay's own rows and
  columns. Overlay Origin is read row then column, `image = overlay +
  origin - 1` in `overlay_index`, and the bit buffer is packed row major,
  low bit first, index `(row - 1) * columns + (column - 1)`, matching
  PS3.5 8.1.2's overlay packing. AC12's native fixture checks this by hand:
  Overlay Data `0x02` sets overlay pixel (1,2) at origin `1\1`, image
  row-major index 1, off the diagonal and off index 0, and the chain value
  for stored 40 through LINEAR centre 40 width 400 is
  `((40 - 39.5) / 399 + 0.5) * 255 = 127.82`, drawn 128, against the
  overlay's 255.
- **C.7.6.11 shapes and value.** Rectangular hides outside the inclusive
  left, right, upper and lower edges, circular outside the radius,
  polygonal outside the contained region, bitmap where the shutter plane's
  bit is set. Shutter Presentation Value `(0018,1622)` on a monochrome
  frame, the CIELab `(0018,1624)` on a colour frame with `(0018,1622)` as
  the fallback, and absent both draws nothing and names `absent-value`.
  The encoder sends no shutter bits when no display value resolved, so the
  undefined case never rides the wire.
- **Wire bound.** `mask_wire_max` reserves `44 + 2 * ceil(pixels / 8)` from
  the same image Rows and Columns the builder uses, and `encode` writes the
  44-byte header plus at most two planes of exactly that size, so the
  `clear` then `encode` never reallocates and the address taken at
  reservation stays the write address.
- **Boundary.** No drawn pixel crosses. The mask wire is bit planes and two
  display slots, travelling decode worker to render worker on the same
  port hop F-202's samples use, and it is never relayed to the page: the
  facts object carries only the plain `presentation` token, and the
  browser case asserts the page never sees a mask byte.
- **Session state.** A commit clears the mask before its own accept, a
  source clear clears it, a resident show restores the cached handle under
  the enable gate now pinned by S1's test, and the video build clears.
  `CommittedFrame::bytes` charges the one `Rc` holding with its two
  counters.

## Defects

None.

## Smells

None.

## Nitpicks

**N1.** Pass 3's N2 corrected the "pre-sized" wording in the size script,
but two `remote.rs` comments still describe the mask wire as reserved at
stage. `remote.rs:141`, the doc of `mask_wire_max`, says "pre-sized once at
stage time", and `remote.rs:2403`, the `mask_ptr` export's doc, says "the
pre-sized mask wire buffer, or 0 when nothing is staged". Since fix round 1
the buffer is reserved at the instance's first masked decode, and the
export also answers 0 on a staged instance that has not decoded a masked
frame, which `an_unmasked_instance_allocates_no_mask_wire` asserts. Say
"reserved at the first masked decode" in both, and add "or before the
first masked decode" to the export's 0 case.

**N2.** The More page's feature index still marks the row "Overlay and
shutter" as `not yet` (`examples/folder-viewer/src/more.html:228`), while
the section it links to says "Drawn in the viewer" (`:250`) and the
comparison row says Implemented (`:159`). The mark predates both halves, it
is on `sprint/s49` unchanged since S46, but this half is what makes the
drawing complete on both routes, and the user docs are updated by every
story. Set it to `implemented`, or `partial` if the lead holds the mark
until `/complete-feature`.

## Verified clean

- Commands, all exit 0: `cargo test -p ocelli-wasm` (92 passed, pass 3's
  90 plus the two new tests), `--no-default-features --features
  decode-worker` (53), `--no-default-features --features video-worker`
  (252, the N4 test compiles there too and the S1 test is gated out with
  the restore it drives), `-p ocelli-folder-viewer` (634), `-p
  ocelli-cache` (113), `-p ocelli-dicom` (492), clippy `--all-targets --
  -D warnings` on each of those six lines, `cargo fmt --all --check`,
  `python3 -m unittest scripts/tests/test_pin_and_size_check.py` (89),
  `pin_and_size_check.py --with-size`, `npm run lint`, `npm run
  typecheck`, `npx vitest run examples/folder-viewer` (580 passed),
  `bin/ocelli.sh gate viewer-browser` (ALL GREEN), `bin/ocelli.sh gate
  docs` (ALL GREEN), `python3 scripts/prose_check.py` and the parse-based
  duplicate scan (clean).
- The first browser gate run failed in `corners.mjs:371`, "enhanced
  frame3: exact held request admission timed out", with the host at load
  average 3.6. `corners.mjs` is not in this branch's diff. It passed run
  alone, and the full gate rerun was ALL GREEN, including `worker.mjs`'s
  F-247 line. Recorded as a timing flake, not a finding.
- Mutations, each red then restored: D1's `none` tamper, S1's resident
  gate, N4's `Length` and `Mask` codes.
- No `as` cast and no new rounding in the round.

F-247 remote half, pass 4: 0 defects, 0 smells, 2 nitpicks.

Verdict: ready. Every pass 3 finding is closed and each fix's test was
shown to go red under its mutation. The fresh look found the overlay and
shutter arithmetic, the wire bound and the boundary as the plan and PS3.3
C.9.2 and C.7.6.11 require. The two nitpicks are wording, and neither
blocks.
