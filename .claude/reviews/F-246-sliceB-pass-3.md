# F-246 slice B, independent review, pass 3

Commit b332e47d on 66cffaed, fix round 2 answering
`.claude/reviews/F-246-sliceB-pass-2.md`, with a final read of the whole
slice, `git diff 842af6ce..HEAD`. Review only. Every mutation below was
restored with `git checkout`, and no tracked file was changed apart from this
report.

## Size

`CARGO_TARGET_DIR=.../target-f246b bin/ocelli.sh wasm-video`, then
`python3 scripts/pin_and_size_check.py --with-size`, no accept flag:

| Module | Bytes | Ceiling | Headroom |
|---|---:|---:|---:|
| render | 2,219,649 | 2,317,649 | 98,000 |
| decode | 2,415,054 | 2,531,440 | 116,386 |
| video | 3,090,204 | 3,090,962 | 758 |
| mpeg2 | 3,182,144 | 3,336,838 | 154,694 |

The video module was rebuilt here at 22:31 and reproduces the implementer's
3,090,204. The other three `pkg` directories date from 22:16 to 22:18, the
implementer's builds of the tree the 22:28 commit recorded, and match the
implementer's figures. The check prints OK.

## Pass 2 findings

**Pass 2 D1, closed.** New row
`the_masked_stops_linear_path_blends_the_mask_bytes_after_the_colormap`
(`crates/ocelli-render/tests/cpu.rs:802`). Recomputed by hand:

- Window. LINEAR_EXACT (PS3.3 C.11.2.1.3.2) at centre 127.5 width 255 gives
  y = ((x - 127.5) / 255 + 0.5) * 255 = x, so stored 0, 128, 128, 255 are
  display 0, 128, 128, 255. The Stops table (`colour.rs:324-331`) is black
  everywhere but 128 red and 255 white, addressed by `display_index`, the
  round of the display value.
- Mask. Shutter bit `0b0000_0010` hides texel 1. PS3.4 N.2 keeps the
  shutter a display value: P-value 0x8000 gives 32768 * 255 / 65535 =
  127.502, byte 128, grey (128, 128, 128), never passed through the table.
- Geometry. PS3.3 C.7.6.3.1 puts the index on the pixel centre. 4x1 fitted
  into 2x1 puts target x's centre at index 2x + 0.5, weights 0.5 and 0.5.
- Pixel 0 = 0.5 * black + 0.5 * grey 128 = (64, 64, 64). Pixel 1 = 0.5 *
  (255, 0, 0) + 0.5 * (255, 255, 255) = (255, 127.5, 127.5), and
  `byte_from_channel` rounds ties even to 128. The row's (64, 64, 64, 255)
  and (255, 128, 128, 255) are right.

Mutations:

- Route disabled, `if false && let Colormap::Stops` at `cpu.rs:851`: red,
  pixel 0 reads (0, 0, 0). That is the Grey per-corner path blending display
  0 and 128 to 64 and addressing Stops at 64, black, as predicted.
- Skip-only, the `continue` at `cpu.rs:1026` removed so the masked texel's
  scratch is colormapped to red: green, as the implementer reported. Read
  confirms why: `write_color_linear`'s corner closure (`cpu.rs:938-948`)
  tests `mask.hit(pixel)` and returns the mask bytes before
  `scratch.get(texel)`, so a masked texel's scratch slot is never read.
- Skip removed plus the closure's substitution removed, a true
  colormap-before-blend: red, pixel 0 reads (128, 0, 0), the 127.5 the
  row's comment predicts.

**Pass 2 S1, closed.** Forcing `render-worker.js:1553` to `if (true)` sends
the kind-1 trial through `publishCpuCanvas` and fails the new row "publishes
a colour source's trial through publishCpuColor(1) by name" (1 of 116).

**Pass 2 S2, closed.** `loadModule` now takes `publishCpuCanvas` and
`publishCpuColor` from the glue (`boundary.wasm.test.ts:234-235`), the row
asserts `toThrow("canvas blit failed")` (the string `canvas.rs:1230`
produces), and the false claim is gone. Deleting the `publishCpuCanvas`
glue line, so the raw flag-pair export is used, fails the row with
"expected [Function] to throw an error".

**Pass 2 S3, closed per the coordinator ruling.** `reserve_source` grows
`pixels` display floats under Linear (`cpu.rs:333-337`), and
`raster_converted_rgb_into` checks the colour scratch alone (`:518-520`).
The display scratch has two readers left: `fill_display` (`:1123-1131`,
needs `stored.len()`, refuses Extent otherwise) and the masked Stops tail
(`:1017`, `floats.get(index)` for `index < pixels`). No reader indexes past
`pixels`, so nothing reads a plane that is no longer allocated. The
production callers of `reserve_source` are `session.rs:1182` and
`tools/oracle/src/produce_current.rs:2131`, and both draw through paths that
read at most `pixels`. The converted route draws through `write_color`,
which reads only the colour scratch. The pinned test
`converted_idle_still_refuses_unreserved_growth_and_linear_scratch` now
asserts that a reserved Linear converted draw succeeds with the same bytes,
that unreserved growth still refuses, and that `reserve_source` allocates
once, and its comment states the ruling. Re-adding the old three-plane guard
fails it at `tests/cpu.rs:1951`. No other existing ocelli-render, ocelli-wasm
or worker test changed, and all pass.

**Pass 2 N1, closed in substance, with a wording nit, see N2.** The doc
on `write_mono_linear_colour_domain` (`cpu.rs:991-997`) now names the
relaxed refusal surface.

**Pass 2 N2, closed.** `render-worker.js:1306-1314` says "a record of either
mode", and it says the reset still runs for a Nearest record.

## Final read of slice B

Read `git diff 842af6ce..HEAD`: the cpu.rs per-corner Grey and colour blends,
the masked Stops tail, `reserve_rgb_source`, `Session::set_interpolation`,
`setCpuInterpolation`, the worker's trial, commit, cancel, refusal envelope
and `dropSource` reset, and the tests. Nothing new beyond the nits below. No
`as` cast, no new rounding site (`byte_from_channel` and `display_index` are
the existing sinks), no JavaScript pixel arithmetic, and pixels do not cross.

## Defects

None.

## Smells

None.

## Nitpicks

**N1. The new fixture cites the wrong section for its window function.**
`tests/cpu.rs:804` says "PS3.3 C.11.2.1.2's LINEAR_EXACT identity window".
LINEAR_EXACT is C.11.2.1.3.2, which is the section the rest of the repository
cites (`ocelli-pixel/src/lut.rs:308`, `auto_window.rs:144`) and the section
the boundary row in this slice cites. Under C.11.2.1.2.1's LINEAR the same
centre and width map stored 128 to 128.5, not 128. So the citation names a
function the fixture does not use.

**N2. The relaxation sentence reads backwards.** `cpu.rs:996-997` says "the
relaxation is pixels only, not behaviour". What it means is that the pixels
are unchanged and only the refusal surface relaxed. Suggested wording: "the
drawn pixels are unchanged, only the Extent refusal is narrower".

**N3. Two names describe the ruling's predecessor.** The test name
`converted_idle_still_refuses_unreserved_growth_and_linear_scratch` still
says it refuses for linear scratch, but its Linear half now asserts a
successful draw. Separately, the `reserve_source` doc (`cpu.rs:316-317`)
says "Under Linear this grows the colour scratch and the one display plane".
The colour scratch grows in either mode.

## Checks

With `CARGO_TARGET_DIR=.../target-f246b`, all green:

- `cargo test`: `ocelli-wasm` 78, `ocelli-render` 284, `ocelli-folder-viewer` 620.
- `cargo clippy` on the three with `--all-targets -- -D warnings` is clean.
  The only warnings are the `ritk-codecs` dependency's four unused functions.
- `cargo check -p ocelli-wasm --target wasm32-unknown-unknown` is clean.
- `rustfmt --check --edition 2024` on the slice's changed `.rs` files is clean,
  and so is `cargo fmt --all --check`.
- `npm run lint` and `npm run typecheck` are clean.
- `npx vitest run examples/folder-viewer/src/render-worker.test.ts`: 116 of 116.
- After a fresh dev `wasm-pack build --out-dir target/boundary-wasm`, the
  boundary suite passes 24 of 24.
- `bin/ocelli.sh gate docs` is green and `python3 scripts/prose_check.py` is clean.

F-246 slice B, pass 3: 0 defects, 0 smells, 3 nitpicks.

Verdict: clean. Zero defects and zero smells. All of pass 2's findings are
closed. The three nitpicks are wording and a citation, and they can be fixed
without another review pass.
