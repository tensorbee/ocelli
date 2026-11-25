# F-246 slice A, independent review pass 4

Diff: `git diff ff2f2559..38f2efdb`, fix round 3, read closely. The whole
slice, `git diff 847fb56a..38f2efdb -- examples/folder-viewer
crates/ocelli-render docs`, was re-read as the final pass. Plan:
`.claude/plans/F-246-design.md`, Approach steps 2 to 4, the 2026-11-20 lead
amendment (lines 21 to 168) and the section "Coordinator fixture correction,
2026-11-24, slice A review pass 1" applied over AC12.

## Pass 3 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1, a hidden mask reported as drawn | closed | See item 1 below |
| N1, the `colour_display` doc wording | closed | The doc now says "a palette that `RasterColor::supported` refuses, drawn with a window that `colour::colour_window` refuses, answers a different name on each route", the wording pass 3 proposed |

### D1, checked

- **The fix.** `reported_mask_outcome` (`display.rs:189-195`) returns
  `(0, ShutterState::None)` when `request.hide_presentation_mask` is set,
  and `(resolved.bits, resolved.state)` otherwise. `monochrome_display` and
  `colour_display` both pass it to `finish_preview_with`. Nearest and Linear
  share that one call in each function, so all four arms report through it.
  `finish_preview` (`preview.rs:1847-1851`) reports `(0, None)` when the mask
  is hidden, and `apply_mask_post_pass`'s `(resolved.bits, resolved.state)`
  when it is shown. `apply_mask_post_pass` and the display arms resolve that
  pair through the same `display_mask`, so the two paths agree in both cases.
- **The new test.**
  `a_display_reply_reports_the_mask_outcome_the_source_size_reply_reports`
  covers four fixtures: an applied mono shutter, a mono overlay with one set
  bit, a refused per-frame overlay group, and a colour shutter. It runs
  Nearest and Linear with `X-Ocelli-Overlays` set to 1 and to 0. Each
  source-size reply is pinned to a spec-derived pair, and every display reply
  must equal the source-size reply. The colour fixture's geometry comment is
  correct. Shutter left 2, right 4, upper 1 and lower 4 hide one-based
  column 1 only.
- **Mutations**, each restored with `git checkout`:
  - Mono arm back to `(resolved.bits, resolved.state)`: red with "shutter:
    mode 0 with overlays 0 named X-Ocelli-Shutter applied, not the
    source-size reply's none".
  - Colour arm back to `(resolved.bits, resolved.state)`: red with "colour
    shutter: mode 0 with overlays 0 named X-Ocelli-Shutter applied".
  - Hidden branch `(resolved.bits, ShutterState::None)`: red on "overlay:
    ... X-Ocelli-Overlay-Bits 1, not the source-size reply's 0".
  - Hidden branch keeping only a `Refused` state: red on "refused: ...
    X-Ocelli-Shutter refused-frame-overlay-unsupported, not ... none".
- **Every other reply header, by temporary probe, now removed.** The probe
  compared every header line except `X-Ocelli-Width`, `X-Ocelli-Height`,
  `X-Ocelli-Source-Width`, `X-Ocelli-Source-Height` and `X-Ocelli-Source`
  (held against decoded is cache state). It also compared the body of every
  200 reply at a target equal to the source extent. It ran over nine fixtures
  (mono shutter, MONOCHROME1, mono overlay, refused overlay, enhanced without
  overlay, colour shutter, matrix ICC, lookup-table ICC and 16-bit RGB) and
  nine request variants (none, hidden mask, invert, LINEAR_EXACT 50/1,
  numeric 100/80, preset lung, window index 0, SIGMOID, and width 0). Both
  modes were run for each. The window labels, window index and count,
  function, auto window, `X-Ocelli-ICC`, `X-Ocelli-Palette-Fallback`,
  channels, calibration, edges, exposure, status line and `X-Ocelli-Error`
  token all agreed, and the bodies matched. With the D1 fix reverted, the
  same probe went red on exactly the eight hidden-mask rows (four fixtures,
  two modes), so it was live. The colour route's palette fallback and ICC
  flags come from `packed.palette_fallback` and `packed.icc.present()`, which
  for a `Packed` recipe are exactly `ColourRecipe::palette_fallback()` and
  `icc_present()`, and `colour_window` is the one function both colour paths
  call.

## Final pass over slice A

- **Step 2.** `blend_points`, `texel_of`, `byte_from_channel` and
  `stored_colour_is_a_display_byte` are public with unchanged signatures.
  The `blend_points` doc is true: `w00` is never zero because the fraction
  is below 1, `p10` and `p01` are skipped exactly when their weight is zero,
  `p11` is read only when both fractions are non-zero, and the sum is
  evaluated left to right in the stated order.
- **Step 3.** The monochrome window resolves once through
  `monochrome_chain`. Nearest keeps byte-then-invert, and Linear inverts each
  unmasked float before substituting the mask and quantizes once. The colour
  path uses `map_band` once per needed row and the channel window once, then
  blends per channel. The palette and ICC fixtures from round 1 and the
  corrected AC12 control stand as pass 3 recorded them.
- **Step 4.** Display headers are parsed once each, digits only, and a
  duplicate or partial set refuses `interpolation`. A target above
  MAX_PIXELS refuses `too-large`. They resolve after the frame, window and
  held-file checks on all four paths. GreyGate admits by target length,
  including on the congested retry, where `CongestedWork::grey_len` and the
  re-entered `pooled_preview` both carry `display`. Source-size replies are
  unchanged and write no source-extent header.
- **Docs.** `docs/lld/cache.md`'s new paragraph is true: no reply cache
  holds display replies, the gate charges target length, and the full key
  is deferred to step 6. `more.html` lines 157 and 287 still say there is no
  mode selector, which is true at this slice. No LLD or More sentence the
  slice touches is false.
- **Acceptance rows slice A owns.** AC1, AC2, AC3 (route half), AC4
  (native consumer), AC5 (native palette, ICC and window fixtures), AC10
  (native target cap and counted capacities) and AC12 (native rows) are met
  on the native consumer. Their remote, browser and measured halves belong
  to later slices and the measurement batch.
- **Casts and rounding.** No `as` in production lines. Fix round 3 adds no
  rounding decision.

## Defects

None.

## Smells

None.

## Nitpicks

- **N1.** The `reported_mask_outcome` doc (`display.rs:184-188`) attributes
  the hidden case to "`apply_mask_post_pass`'s hidden arm". That function has
  no hidden arm and takes no request. The `(0, None)` default is in
  `finish_preview` (`preview.rs:1847-1849`), which skips the post-pass. The
  same doc also writes `(0, [`ShutterState::None`])` with a code span nested
  inside a code span. Rustdoc renders that as `(0, [` then plain text then
  `])`, with no link.

## Checks

With `CARGO_TARGET_DIR=.../target-f246`:

- `cargo test -p ocelli-render`: green, 270 passed.
- `cargo test -p ocelli-folder-viewer`: green, 318 lib tests and 173 in
  `tests/preview.rs`.
- `cargo clippy -p ocelli-render -p ocelli-folder-viewer --all-targets -- -D warnings`:
  exit 0. The only warnings come from the vendored `ritk-codecs`.
- `cargo check -p ocelli-render --target wasm32-unknown-unknown`: exit 0.
- `rustfmt --check --edition 2024` on every changed `.rs` file of the slice:
  clean.
- `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean.

Every mutation and the probe were restored with `git checkout`, and the
tree was clean before this report was written.

F-246 slice A, pass 4: 0 defects, 0 smells, 1 nitpick.

Verdict: ready. The nitpick is a doc wording fix and does not block.
