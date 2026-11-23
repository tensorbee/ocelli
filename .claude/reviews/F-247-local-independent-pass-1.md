# F-247, overlays and shutters in the showcase, local half, independent review pass 1

**Reviewer**: Claude (independent, read-only, no build, no browser)
**Date**: 2026-11-20
**Base**: sprint composition tree `82d5cfa73875512a8a6355356cd0638a8e5781e1` over HEAD `6134e92e`
**Final tree**: `c4482789f66d25b15d7de45757b1dda35e89b81c`
**Handoff trees read**: `cfacf514`, `5af0345e`, `c4353a56`, `721c521d`, `423236a3`, `b939c1d2`, `c4482789`
**Authority**: `.claude/plans/F-247-design.md`, whole file, as amended 2026-11-20
**Coordinator receipts**: `/private/tmp/S48-claude-f247-checks/results7.txt`, every Rust check, clippy, nostd and the eight browser suites green on `c4482789`

All line numbers below are in the final tree. Every gold was recomputed from
the cited section in binary32 with a scratch script, not read back from the
tree. Every recomputation matched the fixture. No defect was found. Three
smells and eight nits follow, most severe first.

## 1. Pixel arithmetic, recomputed

| Row | My recomputation | Fixture | Match |
|-----|------------------|---------|-------|
| AC3, HLD 18.3 LINEAR c40 w400 | -160, -60, 40, 240 give 0.000, 63.910, 127.819, 255.000, `display_index` 0, 64, 128, 255. Rect left 2 hides column 1 alone under the inclusive edge. Drawn 255, 64, 128, 255 | `tests/mask.rs:159`, `tests/preview.rs` AC3 | yes |
| AC6, P-value scale | `0xFFFF` 255.0 to 255, `0x8000` 127.501953 to 128, `0x01FF` 1.988327 to 2. The shift gives 128, 128, 1, so only `0x01FF` separates the rules. No exact tie exists because `gcd(510, 65535) = 255` keeps every value at least 0.00195 from a half | `tests/mask.rs:133` | yes |
| AC6, MONOCHROME1 | 255 - chain gives 255.000, 191.090, 127.180, 0.000, bytes 255, 191, 127, 0. Column 1 at the un-inverted 128 | `tests/mask.rs:240`, route AC6 | yes |
| AC4, geometry | Rect opening columns 2 to 4. Circle `(r-2)^2 + (c-3)^2 <= 4` admits (4,3) at exactly 4 and rejects (4,2), (4,4) at 5. Hidden indices 0, 4, 8, 12, 13, 15. A row and column swap puts (2,4) at 5, hidden | `tests/mask.rs:193`, browser `shutter-combined` | yes |
| AC5, bitmap group | `0x20` is bit 5, row 2 column 2 on a 4 wide image. Group 6000 leaves the plane list, overlay count 1, shutter 0 wins at index 0 | `tests/overlay.rs` AC5, browser `shutter-bitmap-plane` | yes |
| AC9, contiguous planes | `0x09` sets bits 0 and 3. Plane 0 is bits 0 to 1, plane 1 bits 2 to 3, so frame 1 lights local bit 1, pixel (1,2). Byte 1's bit 0 is the byte-padded decoy | `tests/overlay.rs` AC9, browser `overlay-multiframe` | yes |
| AC8, CIELab | L* 50.000763, a* = b* = 0.0 exactly, fy 0.568972, XYZ 0.177602, 0.184193, 0.151998, linear 0.184176, 0.184191, 0.184273, encoded times 255 is 118.910, 118.915, 118.939, bytes 119, 119, 119. L* 0 gives 0, 0, 0. L* 100 gives 0.99991, 0.99999, 1.00044 clipped, bytes 255, 255, 255 | `tests/mask.rs:306`, `tests/overlay.rs` AC8 | yes |
| AC21, linear edge | LINEAR_EXACT c127.5 w255 maps 0 to 0.0 and 128 to 128.0 exactly. Blend 191.5 exactly. Ramp coordinate 0.750980, times 1024 is 769.004, floor 769, over 1023 times 255 is 191.686, half to even 192. The rejected 191.25 gives 191 | `tests/mask.rs:400` | yes |
| Grey ramp passthrough | `reference_ramp_index` is an identity on every integer byte 0 to 255 in both inversion states, checked exhaustively, so a substituted mask byte survives the post-blend preset table unchanged on the raster | underpins AC21, AC22, AC23 | yes |

The CIELab inverse at `crates/ocelli-pixel/src/icc.rs:482` is the CIE form:
epsilon `216/24389`, linear scale `3132/24389 = 116 * 27 / 24389`, the
ICC D50 white 0.96422, 1.0, 0.82521 the plan names, and the landed
`PCS_TO_SRGB`. The decode `v * 255 / 65535 - 128` sends `0x8080` to exactly
0.0 in f32, as the plan says.

## 2. The decisions where a fixture and the implementation disagreed

| Slice | Change | Wrong side | Does the final assertion still kill the plan's wrong implementation |
|-------|--------|------------|------------------------------------------------------------------|
| 3 | probe test `parsed(bare)` to `bare_object()` | fixture. `OverlayCase::plain()` builds on `hit()` and always writes group 6000, so the probe was right to fire | yes. The bare object asserts false, the three shapes assert true, and the per-frame item kills a probe that skips the functional groups |
| 3 | overlay display `PValue(255)` to `PValue(0xFFFF)` in `build_mask` | implementation. The slot is P-value units and raw 255 resolves to byte 1 | yes. The browser `overlay-hit` and the route AC1 fixture pin 255 at index 0 and 128 at index 5 |
| 4 | `reserve_source` added to the AC8 raster fixture | harness omission. The colour entry refuses `Extent` without a reserved source, before any arithmetic | yes. 119, 119, 119 exact kills one channel masked or the CIELab value ignored |
| 4 | AC23 toggled chain built with `Shape(Identity)` instead of `Absent` | fixture. `Presentation::new` stores the evidence for the next rebuild and does not rebuild, so the earlier toggled state drew the natural bytes | yes. The inverted natural state asserts 128 at index 0, where a mask passed through the inversion draws 127 |
| 4 | `overlays.mjs` comparison flattened | harness shape. `getImageData().data` is flat | yes, values unchanged |
| 5 | multiframe fixtures gained two samples | fixture. Two frames of two 16-bit pixels need 8 bytes, the codec refused 4 | yes |
| 6 | AC9 step opens its own object first | case sequence. ArrowRight steps the open series, the loop had left `mono1-invert` open | yes. Frame 1 asserts 128, 255, the byte-padded decoy draws 255, 128 |
| 7 | waits rest on the drawn frame rather than a fresh request after a checkpoint | harness. The page's prefetch and cache answer a return to a held state with no request | yes. A cache key without the flag term serves the masked bytes on toggle-off and fails `assertCanvas`, and `lastAnsweredRequest` demands a request carrying the wanted `X-Ocelli-Overlays` value |

## Smells

### S1. A builder refusal draws unmasked with no notice

`examples/folder-viewer/src/preview.rs:1275`, `Err(_) => (Ok(None), false)`.
When `presentation_mask` refuses, the frame draws with `X-Ocelli-Shutter:
none`, `X-Ocelli-Overlay-Bits: 0` and no corner line, although the file
carries a shutter or an overlay the probe found. The one reachable variant is
`MaskError::Extent` at or above 536,870,912 pixels, since rows and columns
are `u16` and the bound is `u32::MAX / 8`. That is a frame the viewer will
rarely hold, but the plan's invariant is that a present mask never goes
missing silently, and GLM's open question 2 in the slice 1 handoff asked for a
ruling that the tree does not record.

Correct content: carry a token through the existing refusal channel, for
example `(Err(reason), false)` cannot be used because `OverlayReason` is the
reader's, so widen `HeldFrame.mask`'s error side to a small enum with a
`token()` that includes `mask-extent`, and let `apply_mask_post_pass` write
`refused-mask-extent`. The page's `presentationNotice` then names it with no
further change.

### S2. The toggle has no remote or waveform guard

`examples/folder-viewer/src/page.html:3980` to `:3984`. The handler flips
`showPresentationMask`, flips the button and calls `showIndex(vp,
vp.viewIndex)` for every shown viewport. `showIndex` at `:5847` returns
`false` for a remote-owned viewport, so on F-202's composed remote display the
button changes state and nothing redraws and nothing is said, where every
sibling image control (`invert` at `:3931`, rotate, flips) goes through
`remoteLocalAction` and writes "Show local before using the local image
controls." On an F-265 waveform viewport the call reaches
`showLocalWaveform` and re-shows the waveform for a control that does not
apply to it, where the siblings say "Not available on a waveform."

Correct content: in the loop, skip a viewport with `signalDisplayed`, and
for a remote-owned viewport write `remoteState("Overlays and shutter on the
remote route wait for F-202.")` instead of calling `showIndex`. The page flag
may still flip, because it is page state the local cells read.

### S3. The shutter-versus-overlay decision is re-derived in four consumers

`crates/ocelli-render/src/cpu.rs:933`, `:1066`, `:1092` and
`examples/folder-viewer/src/preview.rs:1743`. Each site asks `display_value`
for the raw value and then decides which precomputed byte triple to use with
`Some(display) == mask.shutter_display()`. The answer is correct only because
equal raw displays resolve to equal bytes, and it is a second copy of the
decision the plan puts in `display_value` alone. Three more points ride on
it. The mono linear path at `:1071` writes `bytes[0]`, the red channel, for a
`LinearRgb` value the wire permits though no builder emits for a monochrome
frame. The masked Stops draw at `:840` runs `fill_display`'s substitution,
then its own loop, then `fill_rgb_planes`' substitution, three passes for one
answer. And `apply_mask_post_pass` walks every pixel, then
`overlay_set_bits` walks them again, on every reply including an
`is_empty()` mask.

Correct content: let the mask answer with a tag, `enum MaskHit { Shutter,
Overlay }` from a `hit(pixel)` beside `display_value`, and let each consumer
index a two-entry table resolved once. Return early from
`write_mono_linear_colour_domain` without the `fill_display` substitution,
and count the overlay bits once at decode onto `HeldFrame`.

## Nits

### N1. A wrong arithmetic comment

`crates/ocelli-render/tests/mask.rs:142`, "The shift `v >> 8` would give
127." `0x8000 >> 8` is 128. The shift separates from the decision only at
`0x01FF`, which is the plan's reason for that value. Correct the comment, the
assertion is right.

### N2. A remote-half claim in local-half text

`crates/ocelli-pixel/src/mask.rs:199` and `docs/lld/overlays.md:32`, "the
notice rides the facts object." No facts object carries a presentation
notice on this tree. Write "on the remote route, after F-202, the notice
rides the facts object."

### N3. The wire does not enforce its own zero rule

`crates/ocelli-pixel/src/mask.rs:231` onward. The plan's wire says "A
shutter slot absent by flags is all zero" and "Unused fields are zero", and
`decode` checks only the reserved byte and the kind. A nonzero raw value in
an absent slot decodes without complaint. Either refuse it as `Flags` or
soften the doc at `:196` to say the decoder ignores it.

### N4. Two formatting glitches

`examples/folder-viewer/tests/browser/overlays.mjs:82`, `}  elements.push(`
on one line, and `readout.mjs:660`, `{  main().catch(` after the guard.
Restore the newlines.

### N5. The AC11 notice assertion does not name the token

`overlays.mjs:277` checks `corner.includes("could not be read")`. The plan's
row says the notice names the reason. The header assertion carries the token,
the corner assertion does not. Use `spec.notice` whole.

### N6. AC19's deferral is written nowhere in the tree

`docs/lld/feature-availability.md:33`. The CpuRaster row carries the house
pattern, "remains unmeasured". The F-247 row should say that the six viewer
subjects of `tools/bench/subjects.json` are not yet re-measured after the
decode and render paths changed, so a reader of the LLD learns it without the
handoff.

### N7. Stringly typed shutter state across three files

`examples/folder-viewer/src/preview.rs:194` and `:197`, `serve.rs:3262`,
`page.html:7521`. The state is `&'static str`, the `refused-` prefix is
assembled in `serve.rs` and parsed back with `startsWith` in the page. A
small enum with one `token()` keeps the vocabulary in one place. GLM's open
question 1 on this carriage is unanswered in the tree, and the extra
`shutter_absent_value` bool on `HeldFrame` is a reasonable departure from
the plan's single `mask` field, since the absent value cannot be read back
from a mask that carries no shutter bits.

### N8. AC23 on the raster does not drive the viewport's toggle

`crates/ocelli-render/tests/mask.rs:541` builds the toggled chain with
`PresentationLutEvidence::Shape(Identity)` directly. In the viewport's
vocabulary that is `Presentation::set_invert(false)`, and `set_invert(true)`
is `Inverse`, which on MONOCHROME1 draws the natural bytes. The two drawn
states the fixture compares are the two the toggle can show, so the
assertion is sound, but the comment's "invert on" names the Identity state
and the viewport's own path is not exercised. Drive the second draw through
`set_invert(false)` on a `Presentation`, or say in the comment which
`set_invert` argument the state corresponds to.

## 3. The local route and the page, checked

`build_mask` at `preview.rs:1258` probes first, reads, builds with
`colour_frame` from the photometric interpretation, and stores
`Err(reason)` for a reader refusal, so the image draws. `charged_bytes` adds
`heap_bytes()`. Both `finish_preview` callers at `:1574` (the colour early
return) and `:1623` reach `apply_mask_post_pass`, which validates
`grey.len() == pixels * channels` before the first write and runs after the
chain, the inversion and the palette. No second extent route exists on this
tree, `examples/folder-viewer/src/display.rs` is absent. The request flag
parses `0` hidden, `1` shown, anything else `header_unusable`, once. The
headers are pushed inside the grey branch of `write_reply_by` at
`serve.rs:3257`. The page's `cacheKey` at `:6139` carries the flag, the
key and the header are read in the same synchronous turn, and `:5978`
re-checks the key after the await so a mid-flight toggle discards the reply.
`adoptGrey` sets `vp.overlayBits` and `vp.shutterState` on both the main and
the tile commit path, and `presentationNotice` appears only for
`absent-value` or `refused-`.

## 4. The mask type, the reader and the raster

`mask.rs` is `no_std` with `alloc`, uses no `unsafe`, no `as`, no indexing
that can panic, and `bit_at` reads out of range as clear. The wire is the
plan's 44-byte header plus `ceil(pixels / 8)` per present plane, and an
absent display sends no shutter bits. `presentation_color` reads US VM 3 and
refuses `Shutter` otherwise. The D5 repair at `overlay.rs:659` answers plane
index 0 when both `(60xx,0015)` and `(60xx,0051)` are absent and leaves
`plane_index` untouched. The probe at `:396` mirrors `frame_has_overlay_group`
and `read_group`'s rows-keyed discovery. `overlay_bits` and `shutter_bits`
reuse `OverlayPlane::bit` and `Shutter::hides`, so the shape arithmetic
exists once. The raster substitutes after `rgba_of_preset` in both nearest
closures, after the palette in `fill_rgb_planes`, and into the chain's output
space in `fill_display`, with the Grey ramp proven an identity on every byte.
`set_mask` clones at accept time and invalidates. `Colormap` has only `Grey`
and `Stops`, so no third preset reaches the linear path untreated. The diff
adds no `as` cast and no `unsafe`.

## 5. The write set

Every touched path is in the plan's exact write set as amended, with two
provider paths the amendment rule allows: `examples/folder-viewer/src/held.rs`
(two test-module `HeldFrame` literals gained the two new fields) and
`crates/ocelli-render/src/colour.rs` (the plan's "Consumer display
resolution" names it as owned). `readout.mjs`, `tests/preview.rs` and
`bin/ocelli.sh` are the round-3 repair paths. The six LLD files are those
named under LLD impact. Nothing of the remote half was touched: no
`session.rs`, `remote.rs`, worker script, `pin_and_size_check.py` or
`remote_route.rs` appears in the diff, and `page.html` gained no remote
wiring.

## 6. The browser suites and the gate

`overlays.mjs` is registered once in `bin/ocelli.sh` run order after
`colour.mjs` and named in the gate table. Its waits are
`page.waitForFunction` over page state, the drawn marker `vp.drawnKey ===
noteKey(image)`, the instrument's answered request and a paint after the
action's floor, with a fault escape that then fails on the missing reply.
No `waitForTimeout`. Every case's bytes are the plan's hand values and match
my recomputation. The `readout.mjs` AC16 case waits on the painted image
and asserts the readout carries 40 and neither 255 nor 128.

## 7. Documentation

`README.md`, `use.html`, `more.html`'s F-247 row and section, and the six
LLD files claim the local route, the toggle, the absent-value notice, the
refusal notice, the D5 rule, the readout rule and the named divergence from
cornerstone3D 5.8.2, all of which the tree has. Each states the remote
worker route waits for F-202. `build-targets.md` records the suite and makes
no export claim. The R-plane sentence landed in More, which the plan's
documentation impact section names, rather than the Use book its OQ2 line
names. The one omission is AC19's deferral, N6, and the one overstatement is
the facts-object notice, N2.

0D/3S/8N
