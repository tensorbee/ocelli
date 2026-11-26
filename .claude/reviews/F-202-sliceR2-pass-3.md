# F-202 slice R2, review pass 3

Reviewed commit `83f4a35c` ("F-202, slice R2 review pass 2, the RGB
fixture's rotated channels so a channel swap on either route is red, and two
comments") in `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`.
It answers `.claude/reviews/F-202-sliceR2-pass-2.md`, which I read whole.
The change is confined to `examples/folder-viewer/tests/remote_route.rs`
plus the pass 2 report. No product source changed.

## Defect

None.

## Smell

None.

## Nitpick

- **N7.** `examples/folder-viewer/tests/remote_route.rs:474`. "without the
  page's `select_supported_color(1)` step". The step is not the page's.
  `select_supported_color` runs inside the wasm export `publishCpuColor`
  (`crates/ocelli-wasm/src/canvas.rs:883` to `:893`), and the caller that
  passes 1 is the render worker (`examples/folder-viewer/src/render-worker.js:1485`,
  `COLOUR_PHOTOMETRIC`). This is the same naming slip N6 was about, moved
  one clause along. The substance is right: the test skips that step, and
  the step is a pure gate that returns `Ok(())` for 1 and draws nothing
  (`crates/ocelli-wasm/src/session.rs:1273` to `:1278`), so skipping it
  cannot hide a byte difference. Say "`publishCpuColor`'s
  `select_supported_color(1)` step". The neighbouring "the page's
  `publishCpuColor`" at `:476` is older text with the same slip.
- **N8.** `examples/folder-viewer/tests/remote_route.rs:413`.
  `rgb_instance_of`'s docstring says "one row of five". The data set writes
  Rows (0028,0010) 5 and Columns (0028,0011) 1, and `committed_colour_bytes`
  asserts "Columns 1, Rows 5", so it is one column of five rows. Separately,
  "the codes i, i + 1 and i + 2" at `:397` and `:556` wraps modulo five
  (pixel 3 is codes 3, 4 and 0), which the code's `cycle` does and the
  prose does not say.
- **N9, pre-existing, not in this commit.** `remote_route.rs:443` to `:445`
  writes (0028,0006) Planar Configuration before (0028,0004) Photometric
  Interpretation. PS3.5 7.1 requires a data set in ascending tag order.
  Both routes parse it identically, so no assertion is affected, but the
  fixture is not strictly conformant. It dates from `7aecfd7f`.

## Required checks

1. **The rotated pixels.** Measured from the test's own failure output
   under mutation (below), the stored pixels are 5 64 128, 64 128 192,
   128 192 255, 192 255 5 and 255 5 64. That is code i, i + 1 and i + 2 of
   `CODES` modulo five in R, G and B, as the comment says (N8 aside), and no
   pixel is neutral. The fixture is still PS3.3 C.7.6.3 interleaved RGB:
   Samples per Pixel 3, Planar Configuration 0, Photometric Interpretation
   RGB, Bits Allocated 8, Bits Stored 8, High Bit 7, Pixel Representation 0.
   Pixel Data is 15 bytes plus one pad to 16, PS3.5 6.2's even length for
   OB. The expected bytes are the stored codes because the local window is
   LINEAR at centre 128 and width 256, and PS3.3 C.11.2.1.2.1 gives
   ((x minus 127.5) / 255 plus 0.5) times 255, which is x exactly. The test
   asserts those two window bits. The remote route applies no window.
2. **Channel swaps, each applied alone and restored with `git checkout`.**
   - R and B swapped in `write_rgb_samples`
     (`crates/ocelli-wasm/src/remote.rs:1858`). Red:
     `the_two_routes_draw_one_rgb_frames_bytes` at `:574`, left
     `[128, 64, 5, 192, 128, 64, ...]` against right
     `[5, 64, 128, 64, 128, 192, ...]`. The ICC test stays green, which is
     expected for its neutral pixels.
   - R and B swapped in `write_color`'s nearest path
     (`crates/ocelli-render/src/cpu.rs:820`,
     `rgba_from_rgb(Rgb { r: rgb.b, g: rgb.g, b: rgb.r })`). Red at the same
     line with the same values. The local route's draw goes through
     `colour_bytes_into` and not `write_color`, so only the remote side
     moved, which is the one-route drift the test exists to catch.
   S2 is closed.
3. **The ICC test.** Its code is unchanged apart from the comment, and
   `rgb_instance` now feeds `rgb_instance_of` the same tripled neutral
   pixels, so the file bytes are identical by construction and the test is
   green on the same hand rows. A second stage 4 measured as a real
   mutation, an IEC 61966-2-1 encode applied to `rgb_scratch` after
   `map_into` in `remote.rs`'s colour branch (`:1111`), drew
   `[108, 194, 223, 241, 255]` per channel against the hand rows
   `[38, 137, 188, 225, 255]`. An independent Python encode of 38, 137,
   188 and 225 over 255 gives 108, 194, 223 and 241. The comment's figures
   and "lighten" are both right. N5 is closed. The same mutation also
   turned the RGB test red, at 38 137 188 and so on against the stored
   codes.
4. **N6.** "as the render worker's session commits them" is true:
   `render-worker.js:598` and `:603` wire `commit_frame` and
   `commit_selected_frame`, which the test's `Session::commit_frame` call
   mirrors. The skipped step is real and harmless. The attribution of that
   step to the page is N7. N6 is closed in substance.

## Runs

All Cargo runs used
`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202`.

- `cargo test -p ocelli-folder-viewer --test remote_route`: 5 of 5.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
  clean.
- `rustfmt --check --edition 2024 examples/folder-viewer/tests/remote_route.rs`:
  clean.
- `python3 scripts/prose_check.py`: OK.

Every mutation was restored with `git checkout`. `git status` is as found
apart from this report.

F-202 slice R2, pass 3: 0 defects, 0 smells, 3 nitpicks.

Verdict: clean on defects and smells. S2, N5 and N6 are closed, and both
channel swaps and a second stage 4 now go red in `remote_route`. The three
nitpicks are comment and fixture-order wording, one of them pre-existing.
