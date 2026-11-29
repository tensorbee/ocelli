# F-246 slice B, independent review, pass 1

Commit 39afa17d on 842af6ce, Approach step 5 of `.claude/plans/F-246-design.md`.
Review only. No file in the tree was changed apart from this report.

## Size attribution

Shipping video modules, built the `bin/ocelli.sh wasm-video` way in separate
target directories (`target-f246b-v0`, `target-f246b-v1`, both deleted after):

| Build | Bytes | Against ceiling 3,090,962 |
|---|---:|---:|
| 842af6ce, base | 3,088,944 | 2,018 under |
| 39afa17d, slice B | 3,092,080 | 1,118 over |
| Slice B delta | +3,136 | |

The slice B figure reproduces the implementer's 3,092,080 exactly.

Unstripped raw cdylibs (`RUSTFLAGS='--cfg web_sys_unstable_apis'`,
`CARGO_PROFILE_RELEASE_STRIP=none`, `--no-default-features --features
video-worker`), the AC13 method in `docs/lld/build-targets.md`: 8,977,470 to
8,984,160 raw bytes, `twiggy diff` net +6,690, of which 2,135 is function names
and 809 is `__wasm_bindgen_unstable`. The code rows, in raw bytes:

| Symbol | Delta | Cause |
|---|---:|---|
| `CpuRaster::raster_into` | +971 | the per-corner mono loop inlined, and `fill_rgb_planes` plus `write_blended_planes` now inlined into it through their single remaining caller, the masked Stops path |
| `CpuRaster::write_color` | +630 | `write_color_linear`'s per-corner loop inlined |
| `fill_rgb_planes`, `write_blended_planes` | -549, -536 | not removed, only inlined into `raster_into` above |
| `blend_points::<write_color_linear closure>` and its two `optional_neighbour` | +517, +338 | a new monomorphization |
| `blend_points::<blended_display_per_corner closure>` and its two `optional_neighbour` | +494, +338 | a second new monomorphization |
| the two closures themselves | +349, +271, +163 | |
| `reserve_rgb_source`, `display_of`, `set_interpolation`, `fill_display`, `reserve_source` | +152, +65, +52, -110, -66 | |
| `setCpuInterpolation` export path (`with_session` closure, catch_unwind shim, export, describe, `Session::set_interpolation`, `canvas_is_bound`) | about +661 | the new export |

So the growth is the rework adding two new per-corner blend paths while the old
plane-based blend (`fill_rgb_planes`, `write_blended_planes`, `blended_display`,
and `blend_display`'s slice instantiation of `blend_points`) stays alive for
the one remaining masked Stops caller, plus roughly 520 shipped bytes of export.

**Does the video route call the reworked code.** No, at runtime. The video
route draws through `Session::draw_cpu_converted` (`session.rs:1148`) into
`CpuRaster::raster_converted_rgb_into`, which calls `write_color`, which enters
`write_color_linear` only when `self.interpolation == Linear`. The only setter
is `CpuRaster::set_interpolation`, reached from `setCpuInterpolation`, and no
consumer of the video module calls it (the only JS callers are
`render-worker.js`, which loads `/lib/ocelli-wasm/`, and the tests). The code
is present because the mode is a runtime field the optimizer cannot prove
constant, and it was already present at base in its plane form. A cfg gate is
therefore not the right tool: `ocelli-render` has no video feature, and gating
only the export saves about 520 bytes, which the implementer measured as
3,091,557, still over.

**Proposed fix, measured.** In `write_mono_linear_colour_domain`
(`cpu.rs:997`), replace the tail `self.fill_rgb_planes(pixels)?; self.write_blended_planes(source, target, map, out)` (`cpu.rs:1038-1039`) with
`self.write_color_linear(source, target, map, out)`, and delete
`fill_rgb_planes`, `write_blended_planes` and `CpuRaster::blended_display`,
plus the now-unused `blend_display` import. `write_color_linear` performs the
identical per-corner substitution: a `MaskHit::Shutter` only occurs when
`shutter_display` is `Some` (`ocelli-pixel/src/mask.rs:150-155`), so its
`unwrap_or(overlay...)` fallback and the old `unwrap_or([0,0,0])` never differ,
and the plane index `row * width + column` equals `pixel_index`. Built in a
scratch copy of 39afa17d, the shipped video module measures **3,090,266 bytes,
696 under the ceiling** (a 1,814 byte saving), and `cargo test -p
ocelli-render -p ocelli-wasm` passes on that copy unchanged. It also removes
the masked Stops path's need for the second and third display planes. An
optional further step, routing both new per-corner closures through one
`&mut dyn FnMut(u32, u32) -> Option<f32>` so `blend_points` has one
instantiation for both, measured 3,089,827 (1,135 under), but adds an
indirect call per corner read, so it needs the harness before it is taken
under the no-slowdown rule.

## Defects

**D1. The video module is 1,118 bytes over its ceiling.** `ci/wasm-video-size.json`
`ceiling_bytes` 3,090,962 against a measured 3,092,080. Failure: `pin_and_size_check.py
--with-size` refuses and the project rule forbids moving the budget. Fix: the
measured reuse above, `crates/ocelli-render/src/cpu.rs:1038-1039`.

**D2. A source replacement leaves the raster drawing the previous source's
mode while the worker's record says nearest.** `examples/folder-viewer/src/render-worker.js:1301-1302`
(`dropSource`) clears `interpolationPublished` and `interpolationTrial`, and
the comment at `:469-473` says null means "the raster's own default is
nearest". But the canvas binds exactly once per spawn (`:1338-1352`,
`Session::bind_cpu` is the only `CpuRaster::open`), so the `CpuRaster`
persists across stages and keeps `Interpolation::Linear` after a replacement.
Scenario: Linear published on series A, page stages series B, the plan's state
table (lines 404-405) says "start Nearest", the page's selector shows Nearest,
and series B's first frame draws bilinear. Pixels quietly follow a mode the
selector does not show, and a later terminal failure reports
`previousInterpolation: 0` against a canvas showing linear pixels. Fix: when
the canvas is bound, have the stage (and release) path return the raster to
nearest through `setCpuInterpolation(0)` before the new source's first draw,
or record the raster's actual mode instead of null, and add a worker test that
publishes Linear, restages and asserts `setCpuInterpolation:0` precedes the
next source's publish.

**D3. The reworked remote RGB per-corner blend has no discriminating
fixture.** `crates/ocelli-render/src/cpu.rs:913-985`. Mutating `1 => rgb.g`
to `1 => rgb.b` at `:959`, and separately making the masked colour texel
return channel 0 for every plane at `:952`, both leave `cargo test -p
ocelli-render -p ocelli-wasm` fully green. The slice's own remote RGB row
(`crates/ocelli-wasm/tests/remote_display.rs:278-314`) asserts only
`drawn.wrote`, and its 2x2 to 2x2 geometry samples texel centres exactly, so
it could not discriminate Linear from Nearest anyway. The same green-channel
mutation survives at base too, but this slice rewrote the function and the
project rule requires every pixel-arithmetic function to carry a hand-computed
fixture, and AC5 names remote RGB. Failure: a channel or mask-channel error in
the remote colour blend ships quietly. Fix: a fixture with three distinct
channels at a fractional coordinate, for example a 2x1 RGB source drawn at
4x1 so pixel 1 samples centre-origin 0.375, hand-computed per channel, plus a
`MaskDisplay` overlay whose three channels differ, through both
`raster_color_into` and `Session::draw_cpu_rgb`.

## Smells

**S1. A pending trial is never committed by an ordinary successful publish.**
`render-worker.js:1531-1553`. After a retryable blit failure the raster holds
the trial mode and `interpolationTrial` stays set. If the next successful
publish is a `show` or `settle` rather than a resent mode batch, the trial's
pixels are on the canvas but `interpolationPublished` still names the old
mode, so a later terminal refusal restores and reports the pre-trial mode.
The plan (line 464) commits the drawable mode "only after successful
publication", which that publish is. Fix: promote `interpolationTrial` to
`interpolationPublished` wherever a CPU publication succeeds, and test
blit failure, then settle, then terminal failure.

**S2. The trial's publish route is unpinned.** `render-worker.test.ts:2877-2901`
counts any `publishCpu*` call. Forcing the monochrome branch at
`render-worker.js:1539` to call `publishCpuColor` leaves all 112 tests green.
Fix: assert the exact export (`publishCpuCanvas` for kind 0,
`publishCpuColor:<code>` for colour).

**S3. The session's RGB-only reservation routing is unpinned.** Reverting
`crates/ocelli-wasm/src/session.rs:1114` to `reserve_source` leaves every
test green, so the plan's "selecting Linear does not allocate the now-unused
full display plane" (lines 453-457) is only pinned at the raster level. Fix:
observe the raster's `allocations()` (or the plane length) in
`the_remote_rgb_draw_needs_no_display_plane_for_linear`.

**S4. The blit-failure retry is pinned only against the glue mock.** The plan
(lines 335-336) asks for "retryable blit failure -> status -> successful
retry with both selector and pixels checked". The worker test checks call
names and the built-target test has no failing blit, so no test shows the
real staging redrawing the trial after `blit_retained` fails and the
identical-mode setter invalidates nothing. If the page and browser rows of
slice C are meant to carry it, name that in the slice handoff.

## Nitpicks

**N1.** `crates/ocelli-render/tests/cpu.rs:728` says `512 * 255 / 1023 =
127.7478`, which is 127.6246. `:693` says bin 769 gives 191.7478, which is
769 * 255 / 1023 = 191.6862. The asserted bytes 128, 127 and 192 are right.

**N2.** `remote_display.rs:108` and `:199-229` call the comparison "the
cross-route row", but `native_route_byte` is a test-local re-statement of the
native rule, not the native consumer. The native consumer's own 120 is pinned
independently at `examples/folder-viewer/src/display.rs:1218-1244`, so the
cross-route equality holds through the two hand-computed rows. Say that in
the comment rather than calling the local helper the native route.

**N3.** `cpu.rs:521-526`, `raster_converted_rgb_into` still refuses Linear
without the three-plane display buffer that `write_color_linear` no longer
reads. Latent, because the video route never selects Linear, and pinned by
the existing `converted_idle_still_refuses_unreserved_growth_and_linear_scratch`,
so changing it needs plan text. Worth a line in the slice note.

**N4.** `render-worker.test.ts:3020` "never rolls a newer committed intent
back to an older failed trial" sends generation 7 after generation 8 and the
worker applies it (`setCpuInterpolation:1` runs). It pins that the restore
targets the published record, not the race the plan names, which is an old
failure status reaching the page after a newer intent (the page half,
`page-remote.test.ts`). Rename it to what it pins.

## Verified clean

- Hand arithmetic, PS3.3 C.11.2.1.2 LINEAR, centre 2.75 width 4: lower 0.75,
  upper 3.75, corners 0, 191.25, 106.25, 255. Pixel (1, 2) of 4x4 samples
  centre-origin (0.25, 0.75), weights .1875/.0625/.5625/.1875, blend
  3825/32 = 119.53125, ramp coordinate 0.46875, bin 480, byte
  round(119.648) = 120, native floor(120.03125) = 120. Nearest reads
  corner-origin (0.75, 1.25), texel (0, 1), stored 2, 106.25, ramp bin 426,
  byte 106. The remote test asserts 120 and 106 at index 2*4+1.
- PS3.3 C.11.2.1.3.2 identity window (LINEAR_EXACT 127.5/255): AC1 138.75 to
  bin 557 to 139, Nearest 255. AC2 166.5625 to bin 668 to 167, swapped
  116.5625 to bin 468 to 117. Built-target row: Nearest at pixel (1, 2) reads
  texel (0, 1), 200, Linear 167. AC12 mask 191.5 to bin 769 to 192, unmasked
  64 to bin 257 to 64. Invert control 127.5: 128 upright, 511/1023*255 =
  127.375 to 127 inverted.
- The two rewritten tests. Plan lines 445-458 require exactly the new
  behaviour: monochrome Linear "needs no new full-source reservation" and
  remote RGB blends "directly from its already prepared rgb_scratch ...
  avoiding a second full three-plane display buffer". The old Extent
  expectations were the plane draw's. Both replacements still assert the
  allocation counts, and `linear_mono_draws_per_corner_without_a_source_reservation`
  keeps the no-allocation half. No other existing expectation changed.
- The mono per-corner rework is value-identical to the plane path
  (`chain.apply` per corner, same `blend_points` order), and the Grey mask
  substitution kept its post-chain position.
- No JavaScript LUT, window or blend arithmetic was added to
  `render-worker.js`. Pixels do not cross: the worker calls the setter and the
  existing publish exports only.
- Mutations that went red, each restored with `git checkout`: corners rounded
  before the mono blend (3 tests), Grey mask substitution removed (1),
  RGB reservation also growing the plane (4), setter always invalidating (1),
  refusal generation off by one (3), refusal source generation zeroed (3),
  terminal classification always false (2), published record committed before
  publication (2), cancel restoring the trial mode (2), trial publish removed
  (4).
- Envelope validation: partial pair, mode 2, non-integer and negative
  generation all refused before any export call.
- Checks, `CARGO_TARGET_DIR=.../target-f246b`: `cargo test` for
  `ocelli-wasm`, `ocelli-render` and `ocelli-folder-viewer` pass, `cargo
  clippy` on the three with `--all-targets -D warnings` clean, `cargo check -p
  ocelli-wasm --target wasm32-unknown-unknown` clean, `rustfmt --check
  --edition 2024` on the five changed `.rs` files clean, `npm run lint` and
  `npm run typecheck` clean, `python3 scripts/prose_check.py` clean,
  `bin/ocelli.sh gate docs` green. `npx vitest run` on the two named files
  collects only `render-worker.test.ts` (112 pass), because
  `vitest.config.ts` excludes the boundary file. After a fresh dev
  `wasm-pack build --out-dir target/boundary-wasm`, `npx vitest run --config
  vitest.boundary.config.ts` passes 23 of 23, including the new built-target
  row and the generated `setCpuInterpolation(mode: number): void` declaration.

F-246 slice B, pass 1: 3 defects, 4 smells, 4 nitpicks.

Verdict: not clean. D1 blocks the slice. Take the measured reuse in
`write_mono_linear_colour_domain`, fix D2's replacement reset and add D3's
channel fixture, then re-review.
