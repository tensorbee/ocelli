# F-247, overlays and shutters in the showcase, local half, independent review pass 2

**Reviewer**: Claude (independent, read-only, no build, no browser)
**Date**: 2026-11-20
**Scope**: the repairs for pass 1's S1 to S3 and N1 to N8, bounded
**Pass 1 tree**: `c4482789f66d25b15d7de45757b1dda35e89b81c`
**GLM slice 8 tree**: `9480c05d4da593acfa40f96ba60732cd089f8619`
**Final tree**: `2f4b0083f35b7c938baa126a319aa8c3310ba4d9`
**Coordinator receipts**: `/private/tmp/S48-claude-f247-checks/results9.txt`, every Rust check, clippy, nostd, the release viewer, `overlays.mjs` and the seven page suites green on `2f4b0083`

Line numbers are in the final tree. No defect and no smell. Three nits, none
blocking. The local half is ready to compose.

## What moved between c4482789 and 2f4b0083

Fourteen files, all inside the pass 1 findings. `git diff 9480c05d
2f4b0083` is one line in `examples/folder-viewer/src/preview.rs:1193`, the
coordinator's disclosed change, and nothing else. `.flatten()` on
`Option<&Option<PresentationMask>>` does not exist, since `Option::flatten`
takes `Option<Option<T>>`, and `.and_then(|mask| mask.as_ref())` yields the
`Option<&PresentationMask>` the removed call meant, so `mask_count` is the
set bit count when the mask is `Ok(Some)` and 0 otherwise. Semantically
identical to the intent, and `tests/preview.rs` AC1 pins `overlay_bits == 1`
through it. Two files outside the plan's numbered write set were touched for
the repairs: `examples/folder-viewer/src/held.rs` (the two test literals
gained `overlay_bits: 0`) and `examples/folder-viewer/src/lib.rs` (the
`ShutterState` re-export the route tests need). Both are provider paths the
repairs required, not scope growth, and nothing of the remote half moved.

## The repairs, checked against the plan

| Item | Verified | Plan sentence it lands on |
|------|----------|---------------------------|
| S1 | `MaskRefusal { Reader(OverlayReason), Extent }` at `preview.rs:740`, `build_mask` stores `Err(MaskRefusal::Extent)` at `:1353`, the post-pass returns `ShutterState::Refused("mask-extent")`, `serve.rs:3259` writes `refused-mask-extent`, and the page's unchanged `presentationNotice` names any `refused-` token | "A reader refusal draws unmasked and names the reason", widened to the builder's one reachable refusal |
| S2 | `page.html:3985` to `:3993`. A waveform viewport is skipped, a remote-owned cell writes `remoteState("Overlays and shutter on the remote route wait for F-202.")`, local cells call `showIndex`. The sentence is new rather than the sibling's "Show local before using the local image controls.", and that is right, because the plan's remote half is the flag-only accept after F-202, not a local control the user should switch to. It is written through the same `remoteState` the page's remote sentences use | "On the remote route it sends the flag-only form of accept_presentation_mask", after F-202 |
| S3 | `MaskHit` and `PresentationMask::hit` at `mask.rs:190`. `substitute_mask_display` at `cpu.rs:1043`, `fill_rgb_planes` at `:1079` and `apply_mask_post_pass` at `preview.rs:1817` resolve `shutter` and `overlay` once through `mask_display_bytes` and match on the tag. `git grep` finds no `== mask.shutter_display()` left. The masked Stops draw skips masked texels in its loop at `cpu.rs:937` and `fill_rgb_planes` is the one substitution. `overlay_bits` is counted once at decode onto `HeldFrame` | "One decision function, one wire codec, three callers" and "resolved once per accepted mask, before the pixel loop" |
| N1 | `tests/mask.rs:142` now says the shift gives 128 at `0x8000` and separates only at `0x01FF` | AC6's named wrong implementation |
| N2 | `mask.rs:237` and `overlays.md:32` read "on the remote route, after F-202, the notice rides the facts object" | the remote half waits |
| N3 | Doc softened at `mask.rs:231`, decoder unchanged. Accepted. The plan's decode list is enumerated, `Length`, `Flags`, `Display`, `Extent`, with the reserved byte and the flags bits as the `Flags` triggers, and "a shutter slot absent by flags is all zero" describes the encoder's output. Adding a refusal would widen the wire's contract, which is a plan decision, not a repair | "The mask type" wire paragraph |
| N4 | `overlays.mjs:82` and `readout.mjs:660` newlines restored | none |
| N5 | `overlays.mjs:281` asserts `corner.includes(spec.notice)` for the refusal case, carrying `frame-overlay-unsupported` | AC11, "names the reason in the notice" |
| N6 | `feature-availability.md:33` records the six viewer subjects as not yet re-measured after the decode and render change, the CpuRaster row's pattern | AC19, external, idle host required |
| N7 | `ShutterState { Applied, AbsentValue, None, Refused(&'static str) }` with one `token()` at `preview.rs:232`, `serve.rs:3258` keeps the one `refused-` assembly, header bytes unchanged, route tests compare the enum | the `X-Ocelli-Shutter` vocabulary |
| N8 | `tests/mask.rs:551` drives the second draw through `Presentation::set_invert(false)`, and the comment names the mapping, `IDENTITY` for `false`, `INVERSE` for `true` drawing the natural bytes on MONOCHROME1 | AC23 |

## The bytes the S3 refactor touches, recomputed

The refactor changes which precomputed triple a consumer picks, never how a
triple is computed. `mask_display_bytes` is the one quantizer as in pass 1,
so pass 1's recomputations stand, and I re-walked each touched path.

- `substitute_mask_display`, the Grey linear path: a Shutter hit writes
  `shutter[0]`, an Overlay hit `overlay[0]`, as `f32`, into the chain's
  output space before the blend. AC21: shutter `0xFFFF` resolves 255.0,
  blend `0.5 * 255 + 0.5 * 128 = 191.5`, Grey ramp 192. The `unwrap_or
  (overlay)` on the shutter triple cannot fire, because `hit` answers
  `Shutter` only when `hides` is true, which requires a resolved display.
  The single channel takes the red byte, and no builder emits `LinearRgb`
  for a monochrome frame, as the doc at `cpu.rs:1052` now states.
- `fill_rgb_planes`, the colour linear path and the masked Stops path: a
  Shutter hit writes the shutter triple, an Overlay hit the overlay triple,
  into the three planes after the palette or the Stops table. AC22 nearest
  is unchanged code. AC22's linear Stops case: mask `0x8000` resolves 128,
  128, 128 into the planes, the Stops table never sees it, and the visible
  texel's 128 maps to red through `preset_rgb`. The `[0, 0, 0]` fallbacks
  are unreachable for the same reason as above.
- `write_mono_linear_colour_domain`: `fill_display` no longer substitutes
  there, the loop skips masked texels and leaves a stale `rgb_scratch` byte
  that `fill_rgb_planes` overwrites before any read. One substitution pass,
  as the doc at `cpu.rs:900` says.
- The two nearest closures at `cpu.rs:782` and `:811` are unchanged: they
  resolve `display_value` through `mask_display_bytes` per masked texel and
  return before `rgba_of_preset` or the palette scratch, so the mask is
  after the colormap there too.
- `apply_mask_post_pass`: the same two triples, `bytes.get(..stride)` for
  one or three channels, after the chain, the inversion and the palette.
  AC3, AC6, AC23 local and the palette AC22 fixtures pin 255, 128, 128 and
  128, 128, 128 and are green in the receipts.

Arithmetic exists once: `mask_display_bytes` quantizes, `cie_lab_to_linear_
srgb` decodes, `display_value` and `hit` decide inside `mask.rs`, and the
consumers hold no copy of any of them. The mask is applied after the
colormap on every path, and the invert toggle never reaches it: AC23 is
pinned on the raster through `set_invert(false)` and on the local route
through the request flag, and the Grey ramp is an identity on every byte in
both inversion states, proven in pass 1.

## Nits

### N1. `display_value` and `hit` are two parallel if-chains

`mask.rs:174` and `:190`. The precedence is written twice inside the one
module, eight lines apart, and the doc calls them "the same one decision".
Write `display_value` as `self.hit(pixel).map(|hit| match hit {
MaskHit::Shutter => self.shutter_display, MaskHit::Overlay =>
Some(self.overlay_display) }).flatten()` or the equivalent, so the rule has
one body.

### N2. `public-api.md` omits `MaskHit`

`docs/lld/public-api.md:116` lists `PresentationMask`, `MaskDisplay` and
`MaskError` from `ocelli-pixel`. `MaskHit` is exported from
`crates/ocelli-pixel/src/lib.rs:50` and is not named. Add it to the
sentence.

### N3. A waveform-only toggle press says nothing

`page.html:3986` skips a waveform viewport silently. When the active
viewport is a waveform the sibling controls write "Not available on a
waveform." to `status`. Skipping every shown waveform is right for a
page-wide flag, but the active one could carry the sibling sentence so a
press on a waveform-only layout is answered.

## Verdict

Every pass 1 finding is repaired as named, the one coordinator line is what
the removed call meant, nothing else moved, the golds stand, and the three
nits above are cosmetic. The local half is ready to compose onto the sprint
composition with the remote rows (AC12's remote agreement, AC14, AC15, AC22
remote, AC23 remote, AC24) waiting for F-202's completion and AC19 open as a
deferred idle-host measurement, both stated in the tree's own documents.

0D/0S/3N
