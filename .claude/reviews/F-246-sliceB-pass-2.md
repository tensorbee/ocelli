# F-246 slice B, independent review, pass 2

Commit 66cffaed on 39afa17d, fix round 1 answering
`.claude/reviews/F-246-sliceB-pass-1.md`, with a final read of the whole
slice, `git diff 842af6ce..HEAD`. Review only. Every mutation below was
restored with `git checkout`, and no file in the tree was changed apart from
this report.

## Size

`CARGO_TARGET_DIR=.../target-f246b bin/ocelli.sh wasm-video`, then
`python3 scripts/pin_and_size_check.py --with-size`, no accept flag:

| Module | Bytes | Ceiling | Headroom |
|---|---:|---:|---:|
| render | 2,219,711 | 2,317,649 | 97,938 |
| decode | 2,415,054 | 2,531,440 | 116,386 |
| video | 3,090,266 | 3,090,962 | 696 |
| mpeg2 | 3,182,206 | 3,336,838 | 154,632 |

The video figure was rebuilt here and reproduces the implementer's 3,090,266
and pass 1's scratch measurement of the reuse exactly. The render, decode and
mpeg2 modules were not rebuilt in this pass: their `pkg` directories date from
17:11 to 17:13, before the 17:50 commit, so those three rows are the
implementer's builds of the working tree, not a measurement of HEAD made here.
The D1 change only removes code those modules also link, so it cannot push
them toward their ceilings.

## Pass 1 findings

Labels in this section are pass 1's. The sections after it number this
pass's own findings.

**Pass 1 D1, closed.** The masked Stops tail
(`crates/ocelli-render/src/cpu.rs:1039`) now calls `write_color_linear`, and
`fill_rgb_planes`, `write_blended_planes`, `blended_display` and the
`blend_display` import are gone. Read before and after:

- Visible texels: the old plane held `rgb_scratch[index]`, and the new corner
  read returns `scratch.get(texel)` for the same index, because the plane
  index `row * width + column` is `pixel_index(column, row, source[0])`.
- Masked texels: old `shutter.unwrap_or([0, 0, 0])`, new
  `shutter.unwrap_or(overlay...)`. A `MaskHit::Shutter` exists only with a
  shutter display, so the fallbacks never run. The overlay arm is the same.
- The blend: old `blend_display(width, plane, x, y, Linear)` derives the
  height from the plane length, which is `source[1]`, then calls `linear`,
  which is `blend_points` over the same corner read. New calls `blend_points`
  directly with `source[1]`. Same weights, same `w00, w10, w01, w11` order,
  same `Outside` to `OPAQUE_BLACK` mapping, and the channels evaluate in the
  order red, green, blue in both.

So where both versions draw, the pixels are identical. The refusal surface is
narrower, see N1 below. `cargo test` over `ocelli-render` (283),
`ocelli-wasm` (78) and `ocelli-folder-viewer` (620) passes.

**Pass 1 D2, closed.** `dropSource` (`examples/folder-viewer/src/render-worker.js:1287-1316`)
captures whether either record was set before clearing them, then calls
`setCpuInterpolation(0)` when the canvas is bound. It runs on the replacement
stage (`:1372`) and on release (`:1680`), and the raster only leaves Nearest
through this worker's own setter, which always leaves a record, so the
condition cannot miss a Linear raster. Replacing the call with `void 0` fails
both new tests ("returns the raster to Nearest when a source is replaced" and
"... on release"), and the replacement test also orders the reset before
series B's first publish.

**Pass 1 D3, closed.** Recomputed by hand. PS3.3 C.7.6.3.1 puts the integer index on
the pixel centre, so a 2x2 source fitted to 4x4 maps target pixel (1, 2),
css centre (1.5, 2.5), to centre-origin (0.25, 0.75). Fractions tx 0.25 and
ty 0.75 give w00 0.75 * 0.25 = 0.1875, w10 0.0625, w01 0.5625, w11 0.1875,
that is 3/16, 1/16, 9/16, 3/16. With the identity bypass the stored channels
are the display channels (PS3.3 C.11.2.1.2 is not reached on this route):

- r (3 * 0 + 192 + 9 * 128 + 3 * 48) / 16 = 1488 / 16 = 93
- g (3 * 64 + 32 + 9 * 240 + 3 * 176) / 16 = 2912 / 16 = 182
- b (3 * 160 + 96 + 9 * 16 + 3 * 208) / 16 = 1344 / 16 = 84

All sums are integers over 16, exact in binary32. The mask half: linear
(0.0, 1.0, 0.5) encodes to 0, 255 and 0.5^(1/2.4) = 0.749154, 1.055 *
0.749154 - 0.055 = 0.735357, times 255 is 187.516, byte 188. Every texel is
masked and the weights sum to 1, so the pixel is (0, 255, 188). Both rows
are right. Mutations: `1 => rgb.g` to `1 => rgb.b` fails
`the_linear_rgb_blend_reads_each_channel_and_the_mask_bytes_per_plane` in
`ocelli-render` and, run on its own, `the_remote_rgb_draw_needs_no_display_plane_for_linear`
in `ocelli-wasm`. `bytes.get(plane)` to `bytes.get(0)` fails the render row.
Pass 1 also asked for the masked half through `Session::draw_cpu_rgb`. The
session never sets a raster mask (no `set_mask` in `crates/ocelli-wasm/src`),
so that half is not reachable remotely and the raster row is enough.

**Pass 1 S1, closed.** `runSettle` (`render-worker.js:1649-1652`) promotes a pending
trial after a successful publish, and that and the trial publish are the
worker's only two publish sites. Removing the promotion fails "commits a
pending trial when an ordinary settle publishes".

**Pass 1 S2, half closed.** See S1 below.

**Pass 1 S3, closed.** Reverting `session.rs:1114` to `reserve_source` fails
`the_remote_rgb_draw_needs_no_display_plane_for_linear` through the new
`cpu_allocations() == before + 1` assertion.

**Pass 1 S4, closed for the pixels.** The new built-target row in
`packages/core/src/boundary.wasm.test.ts` fails one `putImageData`, retries,
and reads 167, then shows the identical-mode repeat blits nothing. Its
comment about the status is wrong, see S2 below.

**Pass 1 N1, closed.** 512 * 255 / 1023 = 127.6246 and 769 * 255 / 1023 = 191.6862.

**Pass 1 N2, closed.** The helper is now `native_rule_byte` and both comments say it
is a test-local restatement, pinned independently by the folder viewer's row.

**Pass 1 N3, open and raised to a smell, see S3 below.**

**Pass 1 N4, closed.** The test now names what it pins.

## Defects

**D1. The masked Stops linear path this round rewrote has no test at all.**
`crates/ocelli-render/src/cpu.rs:854-866` routes a masked Stops frame to
`write_mono_linear_colour_domain`, whose tail this round replaced. Changing the
guard to `if self.mask.is_some() && false` sends that frame through the Grey
per-corner path, which feeds the mask byte through the Stops preset table, the
tint the comment at `:850-853` names ("tints a grey 128 mask to the Stops
colour at 128"), and every `ocelli-render` test stays green
(`cargo test -p ocelli-render --no-fail-fast`, 283 pass). The only mask plus Stops row,
`crates/ocelli-render/tests/mask.rs:455`, is the nearest AC22 row. The gap
predates slice B (F-247), but the D1 fix's "behaviour identical" claim now
rests on code reading alone, and the rule pass 1 applied to D3 applies here:
the slice rewrote a pixel-arithmetic function, so it carries a hand-computed
fixture. Failure: a wrong blend or a mask value tinted by the palette in this
path ships quietly. Fix: a Linear row with Colormap::Stops and one masked
texel at a fractional coordinate, the expected RGB hand-computed per channel
from the Stops entry for the visible texel and the mask's own display bytes
(PS3.4 N.2's order note), so removing the route or substituting before the
colormap each fails a byte.

## Smells

**S1. The colour half of the trial's publish route is still unpinned.**
`render-worker.js:1551-1556`. Forcing the branch to `if (false)` (mono source
through `publishCpuColor`) fails "applies a mode-only batch through the setter
and publishes once", so the mono half is pinned. Forcing it to `if (true)`
(a colour source's trial through `publishCpuCanvas`) leaves all 115 tests
green. Pass 1 asked for `publishCpuColor:<code>` for colour too. Fix: the same
by-name assertion on a kind-1 publication's trial.

**S2. The built-target retry row's comment states a false property of the
build, and hides a pinnable status.** `boundary.wasm.test.ts:1003-1009` says
"This build's wrapped export answers that refused publish without throwing the
canvas error string ... the putImageData exception reaches the module's
exception store and is consumed there", and names the status for slice C.
Measured here: the test calls `wasm.publishCpuCanvas`, which `loadModule`
(`:211-213`) spreads from the raw instance exports, and the raw export of a
`Result<(), String>` returns a flag pair without throwing (the comment at
`:232-233` says exactly that for `setCpuInterpolation`). The generated wrapper
(`target/boundary-wasm/ocelli_wasm.js:318-323`) throws: a temporary edit
calling `glue.publishCpuCanvas()` for the failed publish passed
`toThrow("canvas blit failed")` with every later assertion of the row still
green. So the failed blit's refusal string is observable at the built target
today, and the row's comment would send slice C after a non-problem. Each raw
error call also leaks its externref slot, harmless in a test. Fix: take
`publishCpuCanvas` (and `publishCpuColor`) from the glue like
`setCpuInterpolation`, assert the throw, and delete the claim.

**S3. N3's deferral leaves a dead three-plane requirement whose doc is now
false.** After D1 the masked Stops path reads one display plane
(`fill_display` needs `stored.len()` floats, `cpu.rs:1113-1118`) and no linear
draw reads planes two and three. Yet `reserve_source` still grows
`3 * pixels` under Linear (`:326-337`) and its doc says that plane "is the
masked Stops monochrome draw's own input", and `raster_converted_rgb_into`
still refuses Linear without `3 * pixels` (`:518-524`) that
`write_color_linear` never reads. The only production caller of
`reserve_source` is `Session::draw_cpu_converted` (`session.rs:1182`), the
video route, so the plan's "avoiding a second full three-plane display
buffer" (plan lines 449-451) is met today only because the video route never
selects Linear. The implementer's reason, that the pinned test needs plan
text, does not hold: the plan's ownership section says nothing about the
converted route, and `converted_idle_still_refuses_unreserved_growth_and_linear_scratch`
pins the implementation, not a plan line. It is a smell rather than a nit,
because a reviewer reading the doc would believe the plane is live. Fix,
either: shrink the Linear growth to one plane and drop the converted guard's
display term, changing that test's linear half with a one-line note, or keep
both and record a line in the slice note (or the plan's ownership section)
saying the converted route keeps a dead three-plane guard because the video
route never selects Linear, and correct the `reserve_source` doc.

## Nitpicks

**N1. The D1 fix narrows the refusal surface, so "behaviour identical" is
pixels only.** The old tail refused `Extent` when `display_scratch` held fewer
than `3 * pixels` floats. The new one needs `pixels`. With public calls only,
reserve Linear at 1x1 (display 3), select Nearest, `reserve_source(3, 1)`
(colour scratch 3, display stays 3), select Linear, draw a masked Stops 3x1:
the old code refused and the new one draws. The drawn pixels are the ones the
old code would have drawn, so this is the intended relaxation, but the commit
message and the doc comment should say pixels rather than behaviour.

**N2.** `render-worker.js:1297-1299` says the setter's transaction makes "an
already-Nearest raster a no-op", true, but the reset also runs when the
published record is Nearest (mode 0, non-null). Harmless, the comment could
say "a record of either mode".

## Verified clean

- Final read of `git diff 842af6ce..HEAD` against plan lines 417-474. Remote
  mono Linear samples per corner through `display_of` with no reservation,
  the remote RGB draw reserves through `reserve_rgb_source`, the setter
  refuses before it changes and an identical repeat invalidates nothing, the
  worker commits its drawable mode only after a successful publish and rolls
  back to the published record on a terminal refusal, and no JavaScript
  window, LUT or blend arithmetic was added. Pixels do not cross.
- The mono per-corner Grey substitution reads `bytes[0]`, the post-inversion
  P-value, before the preset table, as AC21 pins.
- Mutations that went red, labels from pass 1: D2 reset removed (2 tests),
  S1 promotion removed (1), D3 green read swapped (1 render, 1 wasm), D3 mask
  channel 0 (1), S2 mono branch through colour (1), S3 reservation reverted
  (1).
- Checks with `CARGO_TARGET_DIR=.../target-f246b`: `cargo test` for
  `ocelli-render`, `ocelli-wasm` and `ocelli-folder-viewer` pass (981 tests),
  `cargo clippy` on the three with `--all-targets -- -D warnings` clean (the
  only warnings are the `ritk-codecs` dependency's four unused functions),
  `cargo check -p ocelli-wasm --target wasm32-unknown-unknown` clean,
  `rustfmt --check --edition 2024` on the five changed `.rs` files clean,
  `npm run lint` and `npm run typecheck` clean, `npx vitest run
  examples/folder-viewer/src/render-worker.test.ts` 115 of 115, a fresh dev
  `wasm-pack build --out-dir target/boundary-wasm` then `npx vitest run
  --config vitest.boundary.config.ts` 24 of 24, `bin/ocelli.sh gate docs`
  green, `python3 scripts/prose_check.py` clean.

F-246 slice B, pass 2: 1 defect, 3 smells, 2 nitpicks.

Verdict: not clean. The size defect is gone and D2 and D3 are properly
closed. Add the masked Stops linear fixture (D1), pin the colour trial route
(S1), take the publish exports from the glue and assert the blit refusal
(S2), and either shrink or record the dead three-plane requirement (S3), then
re-review.
