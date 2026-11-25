# F-246 slice A, independent review pass 3

Diff: `git diff 587dfaaa..ff2f2559`, fix round 2, read closely. The whole
slice, `git diff 847fb56a..ff2f2559 -- examples/folder-viewer/src
crates/ocelli-render/src`, was re-read for any error that becomes a drawn
byte and for any unchecked cast or rounding decision. Plan:
`.claude/plans/F-246-design.md`, with the section "Coordinator fixture
correction, 2026-11-24, slice A review pass 1" applied over AC12.

## Pass 2 findings

| Finding | State | Evidence |
|---------|-------|----------|
| S1, colour half of D1 untested | closed | `a_colour_corner_read_failure_refuses_the_display_draw_by_name` over `short_colour_source`. I reran M10 (`if let Some(error) = failed.filter(\|_\| false)` in the colour Linear arm) and the test went red with "the Linear display draw answered 200 with [0, 0, 0]". I also mutated the colour Nearest arm to `colour_corner(...).unwrap_or(None)`, and the same test went red with "the Nearest display draw answered 200 with [0, 0, 0]". Both mutations were restored with `git checkout` |
| S2, AC12 test comment contradicting the plan | closed | The comment now matches the plan section. The replacement control is stored 100 at LINEAR_EXACT 100/255, pinned by `the_nearest_invert_rounds_the_byte_before_it_inverts` (Nearest 127, Linear 128), and AC21 is unchanged. I recomputed the binary32 numbers in `lut.rs:829`'s order: (0 - 64) / 255 = -0.2509804, plus 0.5 = 0.2490196, times 255 = 63.499996. `display_index` adds 0.5, giving 63.999996 and byte 63, which inverts to 192. 255 - 63.499996 is 191.5 in binary32, plus 0.5 is 192.0, so the byte is 192. Every number in the comment is right |
| N1, colour admission checks untested, overclaiming sentence | closed | The sentence now says "on the terms each route reaches them" and names both differences. See N1 below for a remaining wording point. I verified M13 and M14 unreachable myself, see below |
| N2, identity window reason | closed | Both comments now say `ColourWindow::new(128, 256, false)` is the identity and is skipped |
| N3, "both wrong orders" | closed | The comment names the second ICC pass and the second window-and-invert pass. It also says a second window pass alone is idempotent at 0 and 255, which is true |
| N4, mask hit with no bytes, three behaviours | closed | See item 2 below |
| N5, cache.md date | closed | `**Last updated:** 2026-11-25` |

### M13 and M14, unreachability checked

The implementer says no frame reaches either check. I tried to build frames
that do, using a temporary test I then removed.

- **M14, `RasterColor::supported`.** For a palette entry to fail, it would
  have to be negative, fractional or above 255 after its display scale.
  `LutDescriptor::new` (`lut.rs:65-104`) refuses non-finite, negative,
  fractional and over-range values. `channel_scale` (`color.rs:283-294`)
  refuses entries above `2^bits - 1` and depths outside 8 to 16. The
  `DisplayScale` floor shift (`color.rs:309-345`) then maps any integer in
  `0..=2^n - 1` into `0..=255`. Ruling R1's identity is chosen only when
  every wide entry is at most 255. The probe palette `[65535, 257]` at
  `n\0\16` drew 255 and 1 on both modes. The claim holds.
- **M13, the per-row display-byte predicate.** `ColourRecipe::new`
  (`colour.rs:225-232`) refuses signed samples and Bits Stored outside 8 to
  16. `StoredBits::stored_sample` (`stored_pixel.rs:257`) masks to Bits
  Stored, and the scale is `from_bits(bits_stored)`. I probed 16-bit RGB with
  Bits Stored 12 and containers 0x0FFF, 0xF0FF and 0xFFFF. They drew 255, 15
  and 255 on both modes, because the masked values are 4095, 255 and 4095,
  shifted right by 4. No stored value leaves 0 to 255. The claim holds. Both
  checks stay as defence in depth.

## Defects

### D1. A display reply under a hidden mask reports a mask outcome it did not draw

`examples/folder-viewer/src/display.rs`. Both `monochrome_display` and
`colour_display` set `mask = None` when `request.hide_presentation_mask` is
true, but still pass `(resolved.bits, resolved.state)` to
`finish_preview_with`. The source-size path, `finish_preview` in
`preview.rs:1847-1851`, reports `(0, ShutterState::None)` under the same
request. `tests/preview.rs`'s `the_local_route_draws_the_ac3_shutter`
expects that case to "name the defaults".

I checked this with a temporary probe, now removed. The 2x1 frame has
`shutter_first_column(0x8000)`, and the request carries
`hide_presentation_mask: true`.
- The source-size preview drew `[0, 0]` and reported state `None`.
- Nearest and Linear at 2x1 drew `[0, 0]`, the unmasked bytes, and reported
  state `Applied`.

The route reaches this. `X-Ocelli-Overlays: 0` sets the flag (`serve.rs:4893`).
The display path then writes `preview.shutter_state` and `overlay_bits` into
`X-Ocelli-Shutter` and `X-Ocelli-Overlay-Bits` (`serve.rs:3194-3195` and
`:3526-3537`). The result is a 200 reply that says `X-Ocelli-Shutter:
applied` over pixels with no shutter. An overlay frame would also report
non-zero overlay bits, and a refused mask would name its refusal token,
under a request that asked for no mask. The module doc says the only
difference between a display reply and its preview is the sampling grid,
and this breaks that. No test covers a display draw with the mask hidden.

Fix: when `hide_presentation_mask` is set, pass `(0, ShutterState::None)`
from both display arms, matching `finish_preview`. Add a test that compares
the display reply's `overlay_bits` and `shutter_state` against
`preview_frame` for both modes, on a shutter frame and on an overlay frame.

## Smells

None.

## Nitpicks

- **N1.** The `colour_display` doc says "a frame both checks refuse can
  answer a different name on each route". The check that runs in a
  different order from `RasterColor::supported` is `colour::colour_window`,
  and that refuses the request's window, not the frame. Clearer wording:
  "a palette that `supported` refuses, drawn with a window that
  `colour_window` refuses, answers a different name on each route". The
  behaviour is as described and cannot be reached for the palette half, as
  M14 shows.

## Verified clean

- **N4, a mask hit with no display bytes, across all three paths.**
  - Colour: `colour_corner` returns `Err(PreviewError::Decode)`. Nearest
    propagates it with `?`. Linear captures it in `failed` and returns it
    before reading the kernel result.
  - Mono: `mono_mask_value` now returns `Result<Option<f32>, PreviewError>`
    and maps `grey_value` `None` to `Decode`. `mono_corner_byte` propagates
    it with `?`, and `mono_corner_float` writes it into `failed` and
    contributes `None`. The Linear arm returns `failed` before the kernel
    result.
  - Post-pass: `apply_mask_post_pass` refuses `Decode` (`preview.rs:2032`).
  - All three now give `decode`. The `Ok(None)` fall-throughs in
    `mono_mask_value` (no mask, hidden mask, `held.mask` `Err` or
    `Ok(None)`, no hit) match `colour_corner`'s guards and the post-pass's
    early return for `Ok(None) | Err(_)`, so a refused mask draws the
    computed bytes on every path.
  - The new comments are true: `display_mask` sets `overlay: Some` for
    exactly the `Ok(Some)` mask, and `DisplayMask::bytes` falls back from
    shutter to overlay. The empty case cannot be reached, so no test can
    pin it.
- **The new test's comment.**
  - `unpack_band`'s interleaved branch (`colour.rs:378-394`) slices
    `start..start + len` per row. On the truncated 11-byte frame, row 0
    (bytes 0 to 6) reads and row 1 (bytes 6 to 12) refuses `Decode`.
  - On a 2x2 source, the 1x1 Nearest centre is (1.0, 1.0). `texel_of`
    gives texel (1, 1).
  - The Linear point is (0.5, 0.5), so its footprint covers rows 0 and 1.
  - The source-size draw refuses `decode`, which the test asserts.
- **`docs/lld/cache.md`.** Only the date changed. 2026-11-25 is today.
- **Errors that become drawn bytes, across the whole slice.**
  - `blend_points` returns only `InterpolationError::Outside`
    (`interpolation.rs:229-260`). The coordinate is always finite, so the
    two `Err(_) => 0` and `_ => [0, 0, 0]` arms are true footprints outside
    the image, reached only after `failed` was found empty.
  - `texel_of` `None` is a true outside coordinate.
  - The remaining fallbacks are not byte paths, or cannot be reached:
    - `u32::try_from(dx).unwrap_or(0)`: `dx` is below a `u32` target.
    - `usize::try_from(display.target[0]).ok().unwrap_or(1)`: the same
      conversion has already succeeded in `len`.
    - `u8::try_from(display_index(value, 255)).unwrap_or(0)`:
      `display_index` is bounded to 255.
  - `byte_from_channel` on a non-finite channel gives 0. That sink is
    shared with the source-size draw, and every input here is a finite
    windowed value or a mask byte.
  - `ensure_row` runs `map_band` before the predicate, where the source draw
    runs `accept_source` and then the predicate. Every failure on either
    side refuses `ColourUnavailable(Space)`, so the order changes no name.
- **Casts and rounding.**
  - No `as` in any added production line of the slice.
  - The rounding sinks are `display_byte`, which is `display_index`, and
    `byte_from_channel`. Both are shared with the source-size draw.
  - Fix round 2 adds no new rounding decision.
- **Checks**, with `CARGO_TARGET_DIR=.../target-f246`.
  - `cargo test -p ocelli-render`: green, 270 passed.
  - `cargo test -p ocelli-folder-viewer`: green, with 318 lib tests and 172
    in `tests/preview.rs`.
  - `cargo clippy -p ocelli-render -p ocelli-folder-viewer --all-targets -- -D warnings`:
    exit 0. The only warnings come from the vendored `ritk-codecs`.
  - `cargo check -p ocelli-render --target wasm32-unknown-unknown`: clean.
  - `rustfmt --check --edition 2024` on every changed `.rs` file of the
    slice: clean.
  - `bin/ocelli.sh gate docs`: green.
  - `python3 scripts/prose_check.py`: clean.

  Every mutation and probe was restored with `git checkout`, and the tree
  was clean before this report was written.

F-246 slice A, pass 3: 1 defect, 0 smells, 1 nitpick.

Verdict: not ready. Fix D1, then run pass 4.
