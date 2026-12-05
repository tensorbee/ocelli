# F-246 slice A, independent review pass 2

Diff: `git diff b533ddfe..587dfaaa`, the coordinator correction 275021dd and
fix round 587dfaaa, read closely. The whole slice, `git diff
847fb56a..587dfaaa`, was re-read for anything new. Plan:
`.claude/plans/F-246-design.md`, with the section "Coordinator fixture
correction, 2026-11-24, slice A review pass 1" applied over AC12.

## Pass 1 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1, corner read failure drawn black at 200 | closed for monochrome, see S1 for colour | `mono_corner_byte` propagates with `?` and `mono_corner_float` writes the refusal into `failed`, which the Linear arm returns before it looks at the kernel result. `colour_corner` returns `Result`, and the Nearest arm propagates it with `?`. Black is drawn only for `texel_of` `None` and the kernel's own `Err` after `failed` was checked empty. `a_corner_read_failure_refuses_the_display_draw_by_name` compares against `render_held` and kills M11 and M12. A truncated RGB frame, checked with a temporary test, refuses `decode` on the source draw and on both display modes, the same name |
| D2, no palette or ICC fixture | closed | `the_palette_display_looks_each_corner_up_before_it_blends` and `the_icc_display_applies_the_profile_and_the_window_once`, recomputed below |
| S1, colour admission predicates skipped | closed in structure, see N1 | `RasterColor::supported` runs before the loop, and `stored_colour_is_a_display_byte` runs on every row `ensure_row` maps. `bands.stored` is cleared and resized to the band by `unpack_band`, so the predicate sees exactly the row it maps |
| S2, constant bounded-row source | closed | Rows now store red 0, 100 and 200. M8 is killed |
| S3, Hit path source headers untested | closed | `a_cached_frame_still_names_its_source_extent` runs two rounds on each viewer. M5 is killed |
| S4, display headers parsed on every route | closed | See item 4 below |
| S5, AC12 control corrected only in a comment | closed in the plan, see S2 for the test comment | The coordinator section records the stored 100 control at LINEAR_EXACT 100/255 and leaves F-247's AC21 unchanged |
| S6, scratch capacity sequence missing | closed | `the_scratch_sequence_stays_within_the_existing_terms` runs mono N_max, then colour at 65535 columns, then mono. It asserts the scratch capacity is unchanged and the colour step grows the workspace by no more than the band terms, plus a compile-time `3 * 65535 <= N_MAX_PIXELS` |
| N1, leading `+` admitted | closed | `parse_display_number` takes digits only. There is a route row for `+4` |
| N2, empty target named `window` | closed | `PreviewError::DisplayExtent`, token `interpolation`, with a unit test |
| N3, cache key deferral unrecorded | closed | `docs/lld/cache.md`, new paragraph. Every sentence checked true: GreyGate charges target bytes, no native reply cache exists, and the key lands with step 6 |
| N4, no duplicate-extent row | closed | Duplicate width and duplicate height rows added |

## Defects

None.

## Smells

### S1. The colour half of D1's fix is not pinned by any test

`examples/folder-viewer/src/display.rs`, the Linear arm of `colour_display`,
`let blended = (blend(0), blend(1), blend(2)); if let Some(error) = failed`.

Mutation M10 replaces that check with `failed.filter(|_| false)`, so a row
provider refusal reaches the kernel as `None` and draws black. The whole
suite stays green. The state can be reached: an RGB 2x2 frame with its
packed samples truncated to 11 bytes makes row 1's `map_band` fail. Today
both display modes refuse it `decode`, the same as the source draw, which I
confirmed with a temporary test that I then removed. With M10 applied, the
Linear 1x1 draw would answer 200 with black. Pass 1's D1 asked for the
refusal test, and the fix added only the monochrome case.

Fix: add the colour twin of `a_corner_read_failure_refuses_the_display_draw_by_name`
over a truncated RGB source, with both modes and the same source-draw
comparison.

### S2. The AC12 invert-control test comment contradicts the coordinator correction

`examples/folder-viewer/src/display.rs:1169-1176`, the doc comment on
`the_linear_invert_applies_to_the_unmasked_float`.

The comment says the correction "replaces AC12's centre 64 row ... with
this stored 0 control that both modes draw as 192, and carries the replaced
value to F-247's AC21". The plan section says the opposite on both points.
The replacement control is stored 100 at centre 100, which is
`the_nearest_invert_rounds_the_byte_before_it_inverts`, and the plan
expressly leaves F-247's AC21 unchanged. This test is still the centre 64
row, and it is kept as a pinned value rather than a discriminator. A reader
of the code would carry a wrong fixture into F-247, which is the cross-story
confusion that S5 was raised to prevent.

Fix: reword the comment. This row is the original centre 64 value, kept
because binary32 draws 192 in both orders. The correction's discriminator is
the next test, and AC21 is unchanged.

## Nitpicks

- **N1.** The two new colour admission checks have no test. M13 removes the
  row predicate and M14 removes `RasterColor::supported`, and both survive.
  As in pass 1, I could not construct a frame that reaches either one, so
  this is a nitpick. The `colour_display` doc says "the two replies cannot
  disagree about availability", which claims more than the code does. The
  row predicate runs only on rows the display reads, while `colour::draw`
  checks every band. Also, `supported` runs before `colour_window` here and
  after it in `colour::draw`, so a frame that fails both checks gets a
  different name on each route. Fix: either move `supported` after
  `colour_window`, or soften the sentence to "the same checks, on the rows
  this draw reads".
- **N2.** The palette and ICC test comments say the initial colour window
  "maps 0 to 0 and 255 to 255 exactly by C.11.2.1.2's ymin and ymax
  branches". `colour_window` builds `ColourWindow::new(128, 256, false)`,
  which returns `ColourWindowKind::Identity` and skips the window entirely
  (`crates/ocelli-pixel/src/color.rs:402` and `:429-433`). Even if the
  formula were applied, 255 would take the linear branch, not ymax. The
  bytes are right and the reason given is wrong.
- **N3.** The ICC comment says that, on the inverted swap row, "both wrong
  orders draw bytes this row refuses". The row does reject a second ICC
  pass and a second window-plus-invert pass. A second window pass alone is
  idempotent at 0 and 255, so it draws the correct bytes there. Window twice
  is still caught elsewhere: M15 is killed by the RGB, bounded-row and route
  colour fixtures and by this test's own identity-window case, which is
  identity only while the window is skipped. Fix: name the second window
  and invert pass, not "the window order".
- **N4.** A mask hit whose `DisplayMask::bytes` is `None` is handled three
  ways. `colour_corner` returns `Ok(None)`, which draws black. Monochrome
  `mono_mask_value` falls through to the stored sample. The source-size
  `apply_mask_post_pass` refuses `decode`. The state cannot be reached,
  because `display_mask` always sets `overlay: Some` when the mask is
  `Ok(Some)`. Fix: refuse `decode` in both display arms, to match the
  post-pass.
- **N5.** `docs/lld/cache.md`'s header now lists F-246 but still says
  `**Last updated:** 2026-11-23`.

## Verified clean

- **Palette fixture, by hand, from PS3.3 C.7.6.3.1.5 and C.7.9.**
  - Descriptor `2\0\16`, entries 0 and 65535. F-239's truncating scale
    gives 65535 >> 8 = 255, so the entries are 0 and 255.
  - The initial colour window is skipped.
  - The 1x1 target on the 2x1 source: the centre origin is (1.0, 0.5), the
    kernel point is (0.5, 0.0), and the weights are 0.5 on texels (0, 0)
    and (1, 0).
  - Lookup then blend: 0.5 * 0 + 0.5 * 255 = 127.5, which round-ties-even
    (`byte_from_channel`, `cpu.rs:1581`) puts on 128. The test asserts 128.
  - Wrong order built by hand: the blended index is 0.5. Nearest-index
    lookup by ties-even or truncation reads entry 0 and draws 0. Ties-up
    reads entry 1 and draws 255. Interpolating the 16-bit entries gives
    32767.5 >> 8 = 127. All three differ from 128.
  - Nearest reads texel (1, 0), index 1, and draws 255, which is asserted.
  - The implementer is right that no production mutation reaches
    index-before-lookup, because `map_band` looks up before any blend
    exists. The fixture's expected byte nonetheless differs from every
    wrong-order byte.
- **ICC fixtures, against the F-240 matrix/TRC subset**
  (`scripts/corpus_synth.py:860-930`: sRGB D50 colourants, `curv`
  gamma 1.0, and the red and green colourants exchanged for the swap
  profile).
  - Swap, initial window: [255,0,0] gives [0,255,0] and [0,255,0] gives
    [255,0,0], matching `tests/preview.rs:8864`. A double pass returns the
    stored bytes, which are rejected.
  - Swap, at LINEAR 128/100 with invert: c' is 127.5 and w' is 99, with
    bounds 78 and 177. 0 maps to 0 and then inverts to 255. 255 maps to 255
    and then inverts to 0.
    - Pixel 0 draws [255,0,255] and pixel 1 draws [0,255,255], both
      asserted.
    - Double ICC on pixel 0 draws [0,255,255]. Double window and invert
      draws [0,255,0]. Both are rejected.
  - Gamma 1.0: encoded 64 is linear 0.25098. sRGB encoding gives
    1.055 * 0.25098^(1/2.4) - 0.055 = 0.53806, times 255 is 137.2, byte
    137, which is asserted. A second pass on 137 gives 193.6, byte 194, so
    it is rejected.
  - The order matches the source draw. `map_band` runs
    `transform.map_into`, which applies the ICC once. `ensure_row` then
    applies the window once per mapped row.
- **Bounded-row fixture.**
  - At LINEAR 128/100, f(0) = 0, f(100) = 56.667 and f(200) = 255.
  - Target row 0 has kernel y 0.25, with weights 0.75 on row 0 and 0.25 on
    row 1, giving 14.17 and byte 14.
  - Target row 1 has kernel y 1.75, with weights 0.25 on row 1 and 0.75 on
    row 2, giving 205.42 and byte 205.
  - Reading the previous row from the wrong band draws 255.
- **D1 and other silent paths.** The remaining zero and black writes are
  these:
  - `texel_of` `None` and the kernel's `Outside`, which are true outside
    footprints.
  - `u8::try_from(display_index(value, 255)).unwrap_or(0)` on a mask value,
    where `display_index` is bounded to 255.
  - The unreachable mask `None`, which is N4.

  No other error path maps to 0 or `None`.
- **S4, display headers.**
  - `HeaderParts` and `Request` now carry raw `DisplayHeaders`, and
    `parse_header` never refuses on them. A duplicate sets `unusable`, and a
    non-digit value becomes `None`.
  - `display_request_from` is called only from `/preview`.
    - Direct body path: after `validate_frame_request`.
    - Scheduled body path: after `validate_frame_request`.
    - Direct held path: after `validate_frame_request` and the held lookup,
      with `Gone` and `VideoRequired` answered first.
    - Scheduled held path: after `validate_frame_request` and the per-round
      held match.
  - M16, which resolves the display request before the gone check, is killed
    by `a_gone_file_with_an_overlarge_display_target_answers_gone`.
  - README.md, use.html and more.html are untouched and claim no display
    header. more.html still says "No mode selector", which remains true.
    Other routes never read `display`.
- **Casts and rounding.**
  - There is no `as` among the added lines.
  - New `try_from` with `unwrap_or` appears only in test fixture builders.
  - The one new rounding decision is the palette's 127.5 tie, and it runs
    through the shared `byte_from_channel`.
- **Mutations**, each restored with `git checkout`. Killed means at least
  one test went red.

  | Mutation | Result |
  |----------|--------|
  | M5, source header dropped on the pooled Hit path | killed by `a_cached_frame_still_names_its_source_extent` |
  | M8, previous-row read disabled | killed by `the_colour_display_slides_its_bounded_rows` |
  | M10, colour Linear `failed` ignored | **survived**, see S1 |
  | M11, mono Linear `failed` ignored | killed |
  | M12, mono Nearest read failure drawn 0 | killed |
  | M13, row display-byte predicate removed | survived, see N1 |
  | M14, `RasterColor::supported` removed | survived, see N1 |
  | M15, colour window applied twice per row | killed by four tests |
  | M16, display resolved before the gone check | killed |

- **Checks**, with `CARGO_TARGET_DIR=.../target-f246`.
  - `cargo test -p ocelli-render`: green, 270 passed.
  - `cargo test -p ocelli-folder-viewer`: green, with 317 lib tests and 172
    in `tests/preview.rs`.
  - `cargo clippy -p ocelli-render -p ocelli-folder-viewer --all-targets -- -D warnings`:
    exit 0. The only warnings come from the `ritk-codecs` dependency.
  - `cargo check -p ocelli-render --target wasm32-unknown-unknown`: clean.
  - `rustfmt --check --edition 2024` on every changed `.rs` file: clean.
  - `bin/ocelli.sh gate docs`: green.
  - `python3 scripts/prose_check.py`: clean.

F-246 slice A, pass 2: 0 defects, 2 smells, 5 nitpicks.

Verdict: not ready. Fix S1 and S2, then run pass 3.
