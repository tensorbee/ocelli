# F-202 slice R2, review pass 1

Reviewed commit `7aecfd7f` ("F-202, slice R2, the remote route rows AC22,
AC23, AC28's colour fixtures and AC8") in
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`. Tests only:
`crates/ocelli-wasm/tests/remote_independent.rs`,
`examples/folder-viewer/tests/remote_route.rs` and
`examples/folder-viewer/tests/browser/worker.mjs`. The rows are AC8, AC22,
AC23 and AC28 of `.claude/scratch/F-202-sliceR.md`, which I read in full.

## Defect

### D1. AC28's colour fixtures do not run the decode route's draw, so a render-side colour or ICC drift stays green

`examples/folder-viewer/tests/remote_route.rs:446` to `:497`
(`colour_bytes_from_samples`), used at `:536` and `:576`.

The row says the decode route's samples are "committed through a host-side
render session and drawn by the same `CpuRaster`, read as u8 at the same
positions". The stage is "Implementation" only, so no later browser slice
owns this half. The two colour tests do neither. They rebuild the bytes with
`ocelli_render::converted_rgb_bytes_into`. They also feed it the local
route's own window (`preview.window_center` and `preview.window_width`,
128/256) rather than anything the remote record carries, which is the colour
no-window form 0/0.

The docstring at `:446` to `:452` calls this "the geometry-free counterpart
of `CpuRaster::raster_converted_rgb_into`". That is the video route's entry.
It is reached only through `Session::draw_cpu_converted`, which refuses
anything that is not `viewport.is_video()`
(`crates/ocelli-wasm/src/session.rs:1141`). The remote colour route really
publishes through `publishCpuColor`
(`examples/folder-viewer/src/render-worker.js:1485`). That calls
`publish_cpu_color` (`crates/ocelli-wasm/src/canvas.rs:883`), then
`draw_committed_rgb` and `draw_cpu_rgb`
(`crates/ocelli-wasm/src/session.rs:1072`), and finally
`CpuRaster::raster_rgb_into` (`crates/ocelli-render/src/cpu.rs:431`). That
function runs a second stage 4 through `interleaved_native_rgb` and
`raster_color_into`. None of that path is exercised.

Failure scenario, measured. I made `raster_rgb_into` return
`RasterError::Unavailable` for every non-empty frame, so the remote route
can no longer draw any colour frame, and ran
`cargo test -p ocelli-folder-viewer --test remote_route`. All 5 tests stayed
green. The same blind spot hides the row's named failure modes "a colour or
ICC transform applied on one route only" and AC22's "applies it render side
a second time". For example, a `with_icc` or a sample scale added to
`interleaved_native_rgb`, or a change to `raster_color_into`'s stage 4,
would draw different remote bytes while these tests compare equal.

R1's monochrome cross-route test has a similar rebuild, using `VoiTransform`
and `display_index` (`:350` to `:374`). It defers the real draw in so many
words ("Running the route's CpuRaster draw is the integrated browser row's
job, AC36"). These colour tests make no such deferral, and AC28 has no
browser stage to defer to.

Fix:

1. Commit the decode route's transferred samples into a host-side
   `ocelli_wasm::Session`, which is public (`crates/ocelli-wasm/src/lib.rs:73`)
   and already driven host-side in
   `crates/ocelli-wasm/tests/committed_shape_independent.rs`. Use
   `bind_cpu`, a `commit_frame` with the record's colour `FrameMeta`, and
   `draw_committed_rgb`.
2. Read the RGBA buffer as u8 at the five pixel positions over the
   fixture's real 1 by 5 grid. The helper's `columns` argument of 5 does not
   match the instance's Columns 1, Rows 5.
3. Compare those bytes against `preview.grey` and against the hand rows.
4. If the session draw cannot be reached from this test crate, record the
   gap against the row as a deviation or a row amendment. Do not describe
   the converted entry as the route's draw.

## Smell

### S1. AC8's browser case cannot tell an `unsupported-syntax` refusal from any other stage refusal

`examples/folder-viewer/tests/browser/worker.mjs:358`, `:365` and `:387`.

The page appends a code to "The remote instance could not be staged." only
for the waveform codes (`page.html:2809` to `:2810` and
`remoteWaveformRefusalCode` at `:3117`). The `state` helper matches the
status text exactly (`worker.mjs:167`). The browser case therefore passes
for any non-waveform stage refusal, and that includes a refusal caused by a
broken fixture.

Failure scenario, measured. Set the JS fixture's Rows to 0. In the Rust
mirror of that fixture, Rows 0 refuses `attribute` rather than
`unsupported-syntax`. `worker.mjs` still passed end to end, with the same
`AC8: the JPEG XL stage refusal ...` line. The fixture is a separate
JavaScript builder from the Rust one, so the Rust test's named-code
assertion does not cover these bytes.

Fix: read the decode worker's stage reply code in the page. For example,
wrap the stage reply handler, or have `page.evaluate` read the last refusal
code the remote owner received, and assert `unsupported-syntax` on both
passes. Alternatively, load the JS fixture's exact bytes into the Rust test
and assert the code there.

## Nitpick

- **N1.** `crates/ocelli-wasm/tests/remote_independent.rs:1783`. The comment
  says the lookup-table kind is "refused even beside the matrix tags". The
  fixture carries only `A2B0` and no matrix tags. Either add the six matrix
  and TRC tags beside `A2B0`, which would prove the claim, or drop the
  clause.
- **N2.** `crates/ocelli-wasm/tests/remote_independent.rs:1832`. "The
  refusal left the slot droppable and nothing staged". `release_body()`
  returning 1 shows only that a slot or a stage was held
  (`remote.rs:891` to `:898`), not that nothing was staged. Assert that
  `decode_staged(0, ...)` refuses before the release, or soften the comment.
- **N3.** `examples/folder-viewer/tests/remote_route.rs:538` and `:578`.
  `columns` is 5 for a fixture whose Columns is 1 and Rows is 5
  (`rgb_instance`, `us(0x10, 5)`, `us(0x11, 1)`). This is harmless to a flat
  sink but wrong as geometry. It goes away with D1's fix.
- **N4.** `.claude/scratch/F-202-sliceR.md`, "Slice R2 progress". The note
  says AC22 and AC23 are "implemented and green" but does not record that
  their browser reads, and AC36's page half, are still open. R1's note did
  record its open browser reads. The file is untracked, so this is a
  hand-off clarity point only.

## Verified clean

- **AC22's hand rows.** Recomputed from IEC 61966-2-1 over the u8Fixed8
  gamma 1.0 TRC of ICC.1:2022 Table 7, where the linear value is code over
  255:
  - device 5 is 38.2513, which rounds to 38
  - device 64 is 137.2066, which rounds to 137
  - device 128 is 187.8450, which rounds to 188
  - device 192 is 224.9999, which rounds to 225
  - device 255 is 255

  The device-5 row takes the power branch, and the decode-threshold misread
  would give 64.6 there. These agree with `crates/ocelli-pixel/tests/icc.rs`
  `:309` to `:344`. `gamma1.icc` is the 312-byte profile `icc.rs:944`
  asserts equal to `srgb_profile(curv 0x0100 x3)`. The viewer's
  `icc_gamma1.icc` (560 bytes) has the same rXYZ, gXYZ, bXYZ and TRC tags,
  which I parsed by hand, plus wtpt, desc and cprt, as its
  `ICC-PROVENANCE.md` says.
- **The no-profile twin.** It transfers the exact device codes, with `icc` 0
  and kind 0.
- **AC23's kinds.** `colour.rs:89` to `:117` lists 15 kinds in this order:
  lookup-table, printer, device-link, colour-space, abstract, named-colour,
  unsupported-class, greyscale, unsupported-colour-space, Lab PCS,
  unsupported-PCS, incomplete, unsupported-curve, malformed, oversized. So
  lookup-table is 1, unsupported-colour-space is 9 and Lab PCS is 10, and
  `remote.rs:275` to `:291` and `icc_kind_of` match. The refused profiles
  use `icc.rs:133`'s shape byte for byte: the 7.2 header, version 4.4,
  `acsp`, D50 and the tag table. The facts offsets are confirmed from
  `write_facts`'s order: 44 is `icc` and 48 is `icc_kind`.
- **AC8.** 1.2.840.10008.1.2.4.111 is in `KNOWN_TRANSFER_SYNTAXES`. The Rust
  fixture is encapsulated per PS3.5 A.4: OB with undefined length, an empty
  Basic Offset Table item, one 16-byte fragment, and (FFFE,E0DD) with length
  0. The JS fixture has the same shape, with item tags and the delimiter
  little-endian. The refusal comes from `prepare_instance`'s registry
  lookup. The route recovers both before and after a decode.
- **Fixture standard.** RGB uses SamplesPerPixel 3, PlanarConfiguration 0
  (interleaved), 8/8/7, an even OB pad, and `(0028,2000)` before Pixel Data.
- **Mutations, each confirmed red and then restored with `git checkout`.**
  - Skip the decode-side `with_icc`: AC22 and AC28-ICC go red.
  - Apply the ICC twice at decode: AC22 and AC28-ICC go red, and so does
    AC21's palette.
  - `icc` 1 changed to 2: AC22 and AC28-ICC go red.
  - Kinds 9 to 8, 10 to 11, and 1 to 12: AC23 goes red each time.
  - `unsupported-syntax` changed to `decode`: AC8 goes red.
- **Item 4.** Leaving AC22's and AC23's browser reads to a later stage fits
  their "Implementation, then integrated browser" stage. Nothing tracked
  claims them done: the commit subject names the rows only, and no ledger
  is touched.
- **Runs, with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202`.**
  - `cargo test -p ocelli-wasm --no-default-features --features decode-worker`:
    green.
  - `cargo test -p ocelli-folder-viewer --test remote_route`: 5 of 5.
  - Both clippy lines with `--all-targets -- -D warnings`: clean.
  - `rustfmt --check --edition 2024` on the two changed `.rs` files: clean.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK.
  - `worker.mjs`: passed after `bin/ocelli.sh wasm`, `wasm-decode`, the core
    build, and `ensureViewerBinary("release", true)` into
    `F202_VIEWER_BINARY`, the same way the viewer-browser chain runs it.

F-202 slice R2, pass 1: 1 defect, 1 smell, 4 nitpicks.

Verdict: not clean. D1 is the blocker. AC28's colour comparison has to run
the decode route's real draw (`draw_committed_rgb`, then `raster_rgb_into`)
or record why it cannot. S1 should land with it.
