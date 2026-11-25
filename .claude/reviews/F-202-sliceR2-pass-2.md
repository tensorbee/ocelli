# F-202 slice R2, review pass 2

Reviewed commit `69a943cc` ("F-202, slice R2 fix round 1, AC28's colour
fixtures through the real session draw and AC8's reply code") in
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`. It answers
`.claude/reviews/F-202-sliceR2-pass-1.md`. Tests and one dev-dependency
feature only: `crates/ocelli-wasm/tests/remote_independent.rs`,
`examples/folder-viewer/Cargo.toml`,
`examples/folder-viewer/tests/browser/worker.mjs` and
`examples/folder-viewer/tests/remote_route.rs`. No product source and no
page change. I read the AC8, AC22, AC23 and AC28 rows and both progress
notes of `.claude/scratch/F-202-sliceR.md`.

## Defect

None.

## Smell

### S2. AC28's colour fixtures are all neutral, so a channel-order drift on one route stays green in the cross-route comparison

`examples/folder-viewer/tests/remote_route.rs:389`, and the claims at
`:517` and `:566` to `:569`.

Every pixel of `rgb_instance` stores R equal to G equal to B (5, 64, 128,
192, 255, each tripled). A permutation of the channels on one route leaves
the bytes unchanged, so it cannot move `drawn` away from `preview.grey` or
from the hand rows. For the ICC fixture the same holds for the colourant
matrix: a neutral input maps through rXYZ plus gXYZ plus bXYZ, which is the
D50 white, so a column permutation of the matrix is also invisible there.
The RGB test's docstring says "A colour or ICC transform applied on one
route only, render side or decode side, would leave one side's bytes
somewhere else". For a channel permutation that is false.

Failure scenario, measured. Each mutation applied alone, run, and restored
with `git checkout`:

- The decode route's `write_rgb_samples` writes B into the R slot and R
  into the B slot (`crates/ocelli-wasm/src/remote.rs:1858`).
  `remote_route` stays 5 of 5 green. Only AC21's palette test in another
  crate catches it
  (`remote_independent.rs:1326`), because its palette entries are not
  neutral.
- The render draw's `write_color` swaps R and B
  (`crates/ocelli-render/src/cpu.rs:797`). `remote_route` stays 5 of 5
  green. Only `crates/ocelli-render/tests/colour_bytes.rs:263` catches it.

Today both cases are caught by another suite. But a swap confined to the
RGB photometric path of one route, for example a decoder that reports BGR
for one syntax, would be caught by neither, and this test exists to catch
one-route colour drift. It is a smell rather than a defect because the row's
named ICC hand rows are per channel and neutral, and the two measured swaps
are caught elsewhere.

Fix: give the RGB fixture at least one non-neutral pixel, for example
distinct codes in R, G and B. With no profile, the hand bytes are the
stored codes themselves, so no new arithmetic is needed. Leave the ICC
fixture's neutral hand rows as they are, or add one non-neutral pixel only
if its bytes are hand-computed and measured from ICC.1:2022 and IEC
61966-2-1. In either case, narrow the `:517` claim to what the fixtures
can see.

## Nitpick

- **N5.** `examples/folder-viewer/tests/remote_route.rs:568`. "a second
  application on either route would darken the drawn bytes". Measured, it
  brightens them. A second gamma-1.0 to sRGB encode moves 38, 137, 188 and
  225 to 108, 194, 223 and 241 (mutations M2 to M4 below). Say "lighten",
  or "move".
- **N6.** `examples/folder-viewer/tests/remote_route.rs:449`. "exactly as
  the decode worker commits them". The decode worker transfers the samples,
  and the render worker's session commits them through `commit_frame` or
  `commit_selected_frame`. Both reach `commit_current_frame`, so the test is
  right and the sentence names the wrong worker. The real path also runs
  `select_supported_color(1)` before `stage_color`. That is a trivial
  photometric gate the test skips, which is worth one clause.

## Pass 1 findings

- **D1, closed.** `committed_colour_bytes` (`remote_route.rs:460`) builds a
  host-side `ocelli_wasm::Session`, calls `bind_cpu(1.0, 5.0, 1.0)` and
  asserts the device is `[1, 5]`, the fixture's Columns 1 and Rows 5. It
  copies the transferred bytes into a bulk slot, calls `commit_frame` with
  `FrameMeta { columns: 1, rows: 5 }` and draws with `draw_committed_rgb`.
  That is `stage_color`'s call (`canvas.rs:1076`), and from there the path
  is `draw_requested(CpuShade::Rgb)`, `draw_cpu_rgb` and
  `CpuRaster::raster_rgb_into`. The read takes the first three bytes of
  each RGBA pixel of `presented_frame()`, row-major over the one by five
  grid. That is the same u8 layout as `Preview.grey`, which is row-major
  RGB. `render-worker` is added to a dev-dependency only. Resolver 3 does
  not unify it into the product build, and the folder viewer has no normal
  dependency on `ocelli-wasm`. No `decode-worker` cfg branch touches the
  session or the RGB draw. The mutations, each applied alone and restored
  with `git checkout`:
  - **M1.** `raster_rgb_into` refuses every non-empty frame. Both colour
    tests go red at the draw (`:493`). This was pass 1's survivor.
  - **M2.** Stage 4 applied a second time on the remote side, render half,
    by an sRGB encode after `map_colour` in `prepare_color`. Both colour
    tests go red against `preview.grey`. RGB gives 38, 137, 188, 225, 255
    against 5, 64, 128, 192, 255. ICC gives 108, 194, 223, 241, 255 against
    38, 137, 188, 225, 255.
  - **M3.** Stage 4 applied a second time on the remote side, decode half,
    by the same encode after `map_into` in `remote.rs`'s colour branch.
    Both go red with the same values as M2.
  - **M4.** Stage 4 applied a second time on the local side. The same
    encode in `examples/folder-viewer/src/colour.rs`'s `map_band` stayed
    green, but `map_band` is the readout path and not the draw. Moved into
    `ocelli_render::colour_bytes_into`, the local draw's byte path
    (`cpu.rs:1265`), both go red against the hand rows (`:536` and
    `:582`).

  M2's output independently reproduces AC22's hand rows 38, 137, 188, 225
  and 255 from the device codes, through the IEC 61966-2-1 encode over a
  linear code divided by 255.
  **Do the routes agree?** Yes. Unmutated, the remote draw and the local
  `Preview.grey` are byte-identical on both fixtures, at all fifteen bytes.
  RGB gives 5, 64, 128, 192, 255 per channel and ICC gives 38, 137, 188,
  225, 255 per channel. Each equals its hand row. There is no cross-route
  divergence to report.
- **S1, closed.** `watchStageRefusalCodes` (`worker.mjs:177`) wraps
  `window.remoteStageReply` and records `reply.code` for any reply that is
  not ok. The page's classic-script top-level function at `page.html:2803`
  is resolved by name at call time from the closure at `:2710`, so the
  wrapper is the one invoked. Both passes, after a settled draw and on a
  fresh page, assert `unsupported-syntax`. With the JS fixture's Rows set to
  0 (`worker.mjs:133`) the suite goes red at `:388` with actual
  `'attribute'` and expected `'unsupported-syntax'`. Restored, it passes.
  The hook is the same in-test wrap-the-global pattern that
  `auto.mjs:1001` to `:1003` uses for `askSeriesWindow`. It lives in the
  suite only, `page.html` is unchanged in this commit, and nothing reaches
  product behaviour. A reply that is ok but not staged would record
  nothing, so `lastStageRefusalCode` would return null and the assertion
  would go red, which is the safe direction.
- **N1, closed.** The clause "refused even beside the matrix tags" is
  dropped (`remote_independent.rs:1783`).
- **N2, closed.** The comment now says the release's 1 shows a staged body
  or an admitted slot was held, which is what `release_body`
  (`remote.rs:891` to `:898`) returns.
- **N3, closed.** The wrong `columns` of 5 went with the removed helper.
  The grid is now the instance's one by five, and the test asserts it.
- **N4, closed.** The fix-round note in the scratch file records that
  AC22's browser pixel read, AC23's browser status read and AC36's page
  half are still open, and that no tracked file claims them.

## Runs

All Cargo runs used
`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202`.

- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`:
  green, with `remote_independent` 22 of 22.
- `cargo test -p ocelli-folder-viewer --test remote_route`: 5 of 5.
- `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings`:
  clean.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
  clean.
- `rustfmt --check --edition 2024` on the two changed `.rs` files: clean.
- `npm run lint`: clean.
- `worker.mjs` passed with `F202_VIEWER_BINARY` set. The setup matched the
  viewer-browser chain: `bin/ocelli.sh wasm`, `wasm-decode`, the core build,
  and `ensureViewerBinary("release", true)`. The page did not change, so no
  bundle rebuild was needed beyond that chain. The AC8 line printed.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: OK.

Every mutation was restored with `git checkout`. `git status` is as found
apart from this report.

F-202 slice R2, pass 2: 0 defects, 1 smell, 2 nitpicks.

Verdict: not clean. D1 and S1 are properly closed. The real session draw
is exercised, both routes agree byte for byte on both colour fixtures, and
double stage 4 on either route is red. S2 is the one thing left: the
neutral fixtures cannot see a channel-order drift on one route, and the RGB
fixture can fix that with stored codes that need no new arithmetic. N5 and
N6 are comment fixes.
