# F-247, DICOM overlay planes and display shutters drawn in the showcase

**Status**: approved
**Epic ref**: E38.42
**Sprint**: S48
**Estimate**: 4w

This plan is design round 2 for S48 on `sprint/s48` at `0f6e4558`, the head of
this design worktree (`git rev-parse HEAD`, run this session). It replaces the
round-1 text in place. The independent review of round 1 found 10 defects,
8 smells and 8 nitpicks, confirmed the cornerstone floor, the reader facts,
the mask placement after the chain, the MONOCHROME1 inversion, the readout,
the cache key term, AC8 and the tier rows, and returned the rulings recorded
under "Lead amendment after design round 1" below. Every factual sentence
about the tree was re-executed this session with the command named beside it,
and every fixture value was recomputed by hand with the arithmetic shown.
Where a fact could not be verified from the tree or a standard readable here,
the plan says so plainly.

The story depends on F-202 (approved, not yet built), F-245 (integrated) and
F-193 (done, the reader). The local route builds on the tree as it is. The
remote route builds on F-202's approved design and names each part that waits
for that landing. F-202's plan is authoritative for the worker protocol, the
facts record and the page's remote section, and this plan changes none of it
except where a delta is named.

## Lead amendment after the design re-review, 2026-11-20

The independent re-review of both staged plans returned verdict F-247 D0 S3
N1 in its first pass and F-247 D0 S4 N1 in its second. This amendment
applies the findings of both passes. It changes no approved
decision, no acceptance value and no tolerance. Completion, implementation
and merging stay blocked. Where an earlier sentence is superseded, this
amendment names it and the earlier text stays.

### S, line citations re-pinned against composition 82d5cfa7

The plan's prose below still describes what the tree does, and the following
citations moved under F-202, F-241, F-281 and the composed pages. Each new
number was re-verified this session by the symbol's text on this tree,
including the one the re-review believed still held and did not. The earlier
sentences stay as written:

| Cited | Symbol | Verified location on this tree |
|-------|--------|--------------------------------|
| `preview.rs:724` | `charged_bytes` | `preview.rs:836` |
| `preview.rs:804` | `decode_held` | `preview.rs:923` |
| `preview.rs:992` | `finish_decode` | `preview.rs:1113` |
| `preview.rs:1340` | `render_held` | `preview.rs:1458` |
| `preview.rs:1486` | `grey_from_table` | `preview.rs:1605` |
| `preview.rs:1533` | `grey_from_samples` | `preview.rs:1653` |
| `preview.rs:145` to `:172` | `Preview` | `preview.rs:143` to `:187` |
| `serve.rs:2460` | `from_preview` | `serve.rs:2898` |
| `serve.rs:2699` onward | the reply header block | `write_reply_by` at `serve.rs:3099`, the `X-Ocelli-*` pushes from `:3130` |
| `page.html:766` | `#remote-state` | `page.html:805` |
| `page.html:799`, handler `:1756` to `:1758` | `toggle-corners` | `page.html:849`, handler `:3966` to `:3970` |
| `page.html:3188` | `applyGrey` | `page.html:6021` |
| `page.html:3220` | `cacheKey` | `page.html:6117` |
| `page.html:3865` | `drawGrey` | `page.html:6866` |
| `page.html:4423` | the palette fallback append to `windowLine` | `page.html:7475` |
| `session.rs:851` | `Session::draw_cpu_mono` | `session.rs:1007` |
| `session.rs:907` | `Session::draw_cpu_rgb` | `session.rs:1063` |
| `cpu.rs:653` | `write_mono_linear` | `cpu.rs:786` |
| `cpu.rs:695` | `write_color_linear` | `cpu.rs:828` |
| `cpu.rs:758` | `fill_display` | `cpu.rs:891` |
| `cpu.rs:776` | `fill_rgb_planes` | `cpu.rs:909` |
| `cpu.rs:827` | `shade` | `cpu.rs:960` |
| `cpu.rs:994` | `index_map` | `cpu.rs:1196` |
| `frame_open.rs:1194` to `:1224` | `project_metadata` and its copy walk | `frame_open.rs:1803` to `:1839` |
| `bin/ocelli.sh:236` onward | the `viewer-browser` registration | the suite list in the gate table at `bin/ocelli.sh:70` and the gate arm at `:309`, because `bin/ocelli.sh:236` is now F-281's `wasm_remap_config` call |

The re-review listed `frame_open.rs:1194` as still pointing at the named
symbol. On this tree that line is `burned_in_of`, and `project_metadata`
stands at `frame_open.rs:1803` with its copy-except-pixel-data walk through
`:1839`, so this session's grep wins and the row above records the
correction.

### S, the F-202 dependency state

Superseded: the preamble sentence "The story depends on F-202 (approved, not
yet built)" and the dependency sentence "F-202 is approved and not built,
and the remote half of this plan waits for it." F-202 is composed on the
sprint composition tree 82d5cfa7 and not yet complete. The remote half of
this plan designs against the composed F-202, and its acceptance rows wait
for F-202's completion.

### S, the correction section's evidence path

Superseded: the sentence in "Coordinator fixture arithmetic correction,
2026-11-18" that cites `/private/tmp/F246-F247-independent-mask-fixture`,
and this amendment's earlier citations of
`.claude/reviews/F-247-design-codex-pass-4.md` and
`.claude/reviews/F-246-design-codex-pass-3.md` for the same evidence, which
re-review pass 2 found misattributed: pass-4 confirmed the moved
local-route wording and pass-3 recomputed the superseded F-246 fixture, and
neither holds the 2026-11-18 LINEAR_EXACT correction's arithmetic. The
correction's evidence is the staged reviews
`.claude/reviews/F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md` and
`.claude/reviews/F-246-F-247-mask-fixture-arithmetic-codex-pass-2.md`,
staged in the canonical sprint index, pass-1 listed in its tree 5d0480c2
and pass-2 present as blob de718ee3 in the repository's objects, and
carried into the composition by the coordinator. The correction's own
numbers recompute exactly here: LINEAR_EXACT centre 127.5 width 255 maps
stored 0 to 0 and stored 128 to 128, the half blend is 191.5,
`reference_ramp_index` takes 191.5 / 255 * 1024 = 769.004 to bin 769,
769 / 1023 * 255 = 191.686 and rounds half to even to 192, and the rejected
191.25 lands on bin 768 exactly for byte 191.

### N, the viewer subjects

Superseded: AC19's "All six viewer subjects" and the S5 bullet's "all six
viewer subjects". Superseded also: this amendment's first-pass widening of
AC19 to all seven subjects, which re-review pass 2 rejects, because
`viewer.video_playback` rides the video route that is F-241's, the mask
applies to image frames, and an acceptance row's observation set is not the
implementer's to widen. `tools/bench/subjects.json` on this tree carries
seven `viewer.*` subjects, the six rows AC19 names plus
`viewer.video_playback`. AC19's observation cell reads "over the six named
of the seven viewer subjects", recording that a seventh subject exists
without adding it to the row. Widening stays the lead's call.

### S, the leftover worker.mjs names

Superseded: the `examples/folder-viewer/tests/browser/worker.mjs` names in
AC14's observation cell, in the write set's round-3 repair paths and in the
Tests table's differential row, which re-review pass 2 flags for this plan
as pass 1 flagged for F-246. F-202's composed landing built no `worker.mjs`
suite. The browser rows belong in `tests/browser/remote-display.mjs`, which
already drives the real decode worker, render worker and canvas in the
pinned browser, by the same reasoning the F-246 amendment of 2026-11-20
uses.

### AC12's comparison domain

The re-review's note on AC12 holds: the byte-for-byte route comparison
between the local preview's `display_index` and the remote raster's
`reference_ramp_index` holds only at values where the two quantizers agree.
When the AC12 fixture is written, its values are pinned with both quantizers
shown, in the two-quantizer table form the F-246 amendment of 2026-11-20
uses, so a value where the quantizers diverge cannot masquerade as a route
divergence. AC21's 191.5 is one of the agreeing values, and that is part of
why it pins the identity case.

## Lead amendment after design round 1

The round-1 review's rulings, each with the place it lands in this revision.
The line numbers the review quoted for two reader facts were re-executed and
corrected, noted inline.

- **D1, AC3.** The drawn bytes are 255, 64, 128, 255 and the exclusive-left
  wrong implementation draws 255, 255, 128, 255. Recomputed under AC3.
- **D2, AC6.** The MONOCHROME1 browser row is 255, 191, 127, 0. The wrong
  implementation that inverts the shutter value draws 0 in column 1.
  Recomputed under AC6.
- **D3, AC4.** The shutter gains presentation value `0xFFFF` and the circle
  centre moves to row 2, column 3, so a row and column swap of `(0018,1610)`
  fails at (2,4). Every row recomputed under AC4.
- **D4, AC9.** The overlay data bytes are `0x09, 0x01`, so frame 0 sets (1,1)
  at bit 0 and frame 1 sets (1,2) at bit 3, and a byte-padded wrong
  implementation lights frame 1 at (1,1) from byte 1's bit 0. The review's
  pointer to `overlay.rs` 540 to 542 resolves this session to
  `optional_overlay_frames`' absent branch, which is D5's site. The
  contiguous plane offset lives in `plane_bits` at `overlay.rs` 588 to 593,
  and `overlay_second_frame_uses_its_own_bits` at
  `crates/ocelli-dicom/tests/overlay.rs:203` proves contiguity with
  `0x04`. Recomputed under AC9.
- **D5.** The reader repair is in this story. When `(60xx,0015)` and
  `(60xx,0051)` are both absent, a top-level overlay applies to every frame
  (C.9.2.1.4), plane index 0 on every frame. Today
  `optional_overlay_frames` (`overlay.rs` 537 to 553, absent branch 542 to
  544) and `optional_frame_origin` (`overlay.rs` 555 to 568, absent branch
  560 to 562) give count 1 and origin 1, and `plane_index`
  (`overlay.rs` 490 to 497) drops the plane on frame 1 and later through
  `read_group`'s `Ok(None)` at 448 to 450. The write set, the normative
  section, a reader fixture at frame 1 of 2 and `docs/lld/overlays.md` are
  amended. It lands before AC10.
- **D6 and OQ1.** `OverlaySet::presentation_color()` is added, reading
  `(0018,1624)` VR US VM 3 with a refusal reason. On a colour frame the
  builder uses 1624 when present, otherwise 1622 replicated, otherwise
  absent with a notice. On a monochrome frame it uses 1622. The C.10.7.1.1
  decode is transcribed and the fixtures are computed: `(0x0000, 0x8080,
  0x8080)` to 0, 0, 0 and `(0x8000, 0x8080, 0x8080)` to 119, 119, 119,
  with white confirmed to map to 1. OQ1 is closed.
- **D7.** The decode worker's wasm exports are named: `mask_ptr` and
  `mask_len`, with the mask buffer pre-sized at stage time in
  `remote.rs` and written by `decode_staged`, no per-frame allocation. The
  copy-out is the landed `exportDecodedFrame`. The amended F-202 export
  list and the `pin_and_size_check.py` allowlist effect are named, and
  `crates/ocelli-wasm/src/remote.rs` joins the write set.
- **D8.** A frame commit clears the session mask. A refused accept leaves
  the new frame unmasked and names the refusal. "Previous mask kept"
  applies only when the committed frame is unchanged, which is the toggle
  path. An omitted mask buffer on a new frame message clears the old mask.
  AC15 is rewritten to assert frame N+1 draws unmasked after a refused
  accept that follows a masked frame N.
- **D9.** The P-value scale is `v * 255 / 65535` followed by
  `display_index` rounding, the chain's own P-value space
  (`lut.rs:456`, "The VOI stage's output is already P-Values"). Stated as
  a decision with the shift alternative rejected. AC6 recomputed:
  `0x01FF` to 2, `0x8000` to 128, `0xFFFF` to 255. `DisplayScale` is not
  cited for this, because `color.rs` 294 to 298 is the colour sample rule.
- **D10.** The request field is `hide_presentation_mask: bool`, false means
  masks on, because `FrameRequest` derives `Default` (`preview.rs:301`,
  verified) and 117 `FrameRequest::default()` sites exist
  (`grep -rc "FrameRequest::default()" examples/ crates/`, summed this
  session). A true default would mask nothing anywhere.
- **S1.** Each shared file lists its S48 writers and the second lander
  re-reads and re-runs the viewer-browser gate. Under Dependencies.
- **S2 and OQ3.** The masked texels' display values are substituted in
  the active final-display per-corner provider after F-246, then blended. It leaks nothing,
  does not dilate, needs no second footprint rule and matches the local
  route. A new AC21 carries a hand-computed linear edge. OQ3 is closed.
- **S3.** The shutter and overlay are applied after the colormap and are
  not inverted by the user's invert toggle, on both routes, with an AC row
  for each. AC12 is pinned to the Grey colormap. The PS3.4 citation is
  verified as far as the text allows and the residual is stated.
- **S4.** A cheap presence probe on `parsed.object()` runs before
  `read_overlays`, because `read_overlays` calls `project_metadata`, which
  copies the whole data set (`frame_open.rs` 1194 to 1224, read this
  session). The probe covers the even overlay groups, `(0018,1600)` and
  the per-frame functional groups item so AC11 still fires.
- **S5.** AC19 records all six viewer subjects including
  `viewer.colour_frame`, before and after, against the existing bands, and
  names the render and decode wasm size budgets.
- **S6.** The field allowlists of both F-202 workers are amended by name.
  The mask stays out of the relayed facts object as a separate field the
  render worker consumes and strips. AC24 asserts the page never receives
  it.
- **S7 and OQ4.** `CpuRaster::set_mask(Option<&PresentationMask>)` calls
  `invalidate()`. The session keeps the accepted mask and an enable flag
  behind one export that also carries the flag, and changing the flag
  calls `invalidate()` with no bytes re-sent. A frame commit clears the
  mask. OQ4 is closed.
- **S8.** AC1 and AC5 use stored 40 with window 40 and 400 everywhere, so
  the image draws 128, distinct from 255 and 0.
- **OQ2.** One toggle, `G` and `R` drawn alike, and the Use book notes that
  `R` planes are region bitmaps drawn filled. Closed.
- **N1.** AC1's wrong implementation is the 0-based reading of `1\1`,
  which lights (2,2). Reworded.
- **N2.** AC7's wrong implementation is an invented 0 or `0xFFFF`.
  Reworded.
- **N3.** `from_preview` is `serve.rs:2460` and the reply headers are
  written at `serve.rs:2699` (verified this session, `grep -n`). Corrected.
- **N4.** `display_for`'s unused `drawn` parameter is dropped. The decision
  function is `display_value(pixel)` with no second argument.
- **N5.** `MaskError` gains `Flags` for a wire flags byte above bit 1.
- **N6.** Neutral CIELab is `0x8080` for a* and b*, per C.10.7.1.1.
- **N7.** The inclusive edge rule is the F-193 reader's landed policy,
  cited as such, not a new decision.
- **N8.** The browser suite does not reuse `POST /overlay`'s synthetic
  object, because it carries no Pixel Data (`synthetic_overlay_object`,
  `examples/example-server/src/bytes.rs:218` to 244, read this session,
  has no `(7FE0,0010)` element), so neither draw route can decode it, and
  it lives in the boundary demo's process, not the viewer's. The suite
  builds its own masked objects the way `colour.mjs` builds its fixtures
  (`openFixture` at `colour.mjs:209` feeds files through `#folder`), and
  no new HTTP route is added.

## Lead amendment after design round 2

The coordinator applies raw mask values with consumer-owned quantization,
post-colormap channel blending, charged resident-mask restore, corrected
wire reservation and explicit shared files. The local post-pass belongs in
finish_preview for both channel counts, including render_held's early
colour return. F-246's display variant substitutes before interpolation,
using the same decision. AC21 now uses exact unrounded display identity
values instead of treating a rounded 128 as the LINEAR 40/400 float.

## Coordinator fixture arithmetic correction, 2026-11-18

The shared mask fixture uses LINEAR_EXACT centre 127.5 width 255 over output
0 to 255. PS3.3 C.11.2.1.3.2 then maps stored 0 to 0 and stored 128 to 128 before
quantization. The previous centre 128 width 256 mapped 128 to 127.5, so the
masked half blend was 191.25 and the Grey result 191, not 192. Rounding that
visible texel early would instead produce 192, rewarding the wrong order.
The corrected identity gives 191.5 and Grey 192, preserving the intended
fixture. The separate LINEAR 40/400 and user-invert controls stay unchanged.
Exact rational and independently stepped IEEE32 checks are at
`/private/tmp/F246-F247-independent-mask-fixture`. This factual correction
changes no tolerance or feature policy. Independent arithmetic review is
required before implementing either affected fixture. No native sampling,
browser acceptance or deferred performance observation is claimed here.

## Normative source, transcribed

### DICOM PS3.3 C.9.2, Overlay Plane Module (2026d)

Fetched this session from
`dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.9.2.html`.
The attributes the reader already walks are Overlay Rows `(60xx,0010)`,
Overlay Columns `(60xx,0011)`, Overlay Type `(60xx,0040)` of `G` or `R`,
Overlay Origin `(60xx,0050)`, Overlay Bits Allocated `(60xx,0100)` which
"shall be 1", Overlay Bit Position `(60xx,0102)` which "shall be 0", and
Overlay Data `(60xx,3000)`.

On the origin, quoted:

> Location of first overlay point with respect to pixels in the image, given
> as row\column. The upper left pixel of the image has the coordinate 1\1.
> Column values greater than 1 indicate the overlay plane origin is to the
> right of the image origin. Row values greater than 1 indicate the overlay
> plane origin is below the image origin. Values less than 1 indicate the
> overlay plane origin is above or to the left of the image origin. Values
> of 0\0 indicate that the overlay pixels start 1 row above and one column
> to the left of the image pixels.

On display, quoted, and this is the sentence that decides this story's
overlay colour policy:

> Attributes describing display of grayscale and color overlays were defined
> in a previous release of the DICOM Standard. These have been retired. How
> an Overlay Plane is rendered is undefined, specifically there is no
> mechanism to specify with what color or intensity an Overlay Plane is to be
> displayed, except when rendered under the control of a Softcopy
> Presentation State SOP Instance.

On multi-frame, C.9.2.1.4, quoted:

> When an overlay is part of a Multi-frame Image and is not a Multi-frame
> Overlay (Number of Frames in Overlay (60xx,0015) and Image Frame Origin
> (60xx,0051) are absent), the overlay shall be applied to all Frames in the
> image.

On the data order, quoted: "The order of pixels encoded for each overlay is
left to right, top to bottom, i.e., the upper left pixel is encoded first
followed by the remainder of the first row, followed by the first pixel of
the 2nd row, then the remainder of the 2nd row and so on."

### DICOM PS3.3 C.7.6.11, Display Shutter Module (2026d)

Fetched this session. Quoted, in order:

> The Display shutter is a geometric mask consisting of one or more combined
> shapes that may be applied on the image for presentation purposes in order
> to neutralize the display of any of the pixels located outside of the
> shutter shape. Geometry of the shutter is specified with respect to a row
> and column coordinate system where the origin is the upper left hand
> pixel. This origin is specified by the Values 1,1 for row/column.

> Up to three different shutter shapes may be used and superimposed.

> The manner in which the display area is neutralized (black-out, gray, or
> other means) is defined by the Attribute Shutter Presentation Value
> (0018,1622), or undefined if this Attribute is absent or empty.

On Shutter Shape `(0018,1600)`, quoted: "This multi-valued Attribute shall
contain at most one of each Enumerated Value. When multiple Values are
present, and the shutter is applied to a displayed image, then all of the
shapes shall be combined and applied simultaneously, that is, the least
amount of image remaining shall be visible (unoccluded)."

On Center of Circular Shutter `(0018,1610)`, quoted: "Required if Shutter
Shape (0018,1600) is CIRCULAR. Location of the center of the circular
shutter with respect to pixels in the image given as row and column." The
pair is row then column, which is what AC4's swapped-centre control kills.

On Shutter Presentation Value `(0018,1622)`, quoted: "A single gray unsigned
value used to replace those parts of the image occluded by the shutter, when
rendered on a monochrome display. The units are specified in P-Values, from
a minimum of 0000H (black) up to a maximum of FFFFH (white)."

On Shutter Presentation Color CIELab Value `(0018,1624)`, quoted: "A color
triplet value used to replace those parts of the image occluded by the
shutter, when rendered on a color display. The units are specified in
PCS-Values, and the value is encoded as CIELab. See Section C.10.7.1.1."

### DICOM PS3.3 C.7.6.15, Bitmap Display Shutter Module (2026d)

Fetched this session. Quoted:

> The Bitmap Display Shutter is a bitmap that defines an arbitrary shape that
> may be applied on the image for presentation purposes in order to
> neutralize the display of any of the pixels defined in the bitmap.

The referenced Overlay is specialized such that Overlay Type `(60xx,0040)`
shall be `G`, Overlay Bits Allocated `(60xx,0100)` shall be 1, Overlay Bit
Position `(60xx,0102)` shall be 0 and Overlay Origin `(60xx,0050)` shall be
`1\1`. Overlay Rows and Overlay Columns shall be the same as Rows and
Columns in the image. Quoted:

> A Value of 1 in Overlay Data (60xx,3000) shall indicate a pixel to which
> the shutter is applied, i.e., replaced with Shutter Presentation Value
> (0018,1622).

> The Overlay specified in this Attribute shall not be activated (used as a
> conventional overlay) by the Overlay Activation Module Section C.11.7.

### DICOM PS3.3 C.10.7.1.1, Encoding of CIELab Values (2026d)

New this round, fetched from
`dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.7.html`.
This is the section `(0018,1624)` itself cites. Quoted:

> Attributes such as Graphic Layer Recommended Display CIELab Value
> (0070,0401) consist of three unsigned short values:
>
> An L value linearly scaled to 16 bits, such that 0x0000 corresponds to an L
> of 0.0, and 0xFFFF corresponds to an L of 100.0.
>
> An a* then a b* value, each linearly scaled to 16 bits and offset to an
> unsigned range, such that 0x0000 corresponds to an a* or b* of -128.0,
> 0x8080 corresponds to an a* or b* of 0.0 and 0xFFFF corresponds to an a*
> or b* of 127.0
>
> This is the same form of encoding as used for the PCS in ICC Profiles.

The decode this plan uses is therefore `L* = v * 100 / 65535` and
`a* = v * 255 / 65535 - 128`, same for b*, and the neutral value is
`0x8080`, which decodes to exactly 0 because `0x8080` is `128 * 257` and
`65535 = 255 * 257`. Verified in f32 this session: `f32(0x8080) * 255 /
65535 - 128 = 0.0` exactly.

### DICOM PS3.4 N.2, on where the shutter sits in the pipeline

Fetched this session from
`dicom.nema.org/medical/dicom/current/output/chtml/part04/sect_N.2.html`.
Quoted from the Note on the order of transformations:

> For the shutter, annotation and spatial transformations, the order in which
> they are applied relative to the other transformations should not result in
> a different appearance. The one exception is when a spatial transformation
> is applied that involves magnification implemented with interpolation. In
> this case, whether the interpolation is performed before or after the
> contrast transformations (such as VOI LUT) may result in a slightly
> different appearance. It is not considered necessary to constrain this
> sequence more precisely.

The lead's ruling is that the shutter and overlay are applied after the
colormap. What the text establishes here is the order-independence claim
above. The pipeline figure itself (Figure N.2-1, Grayscale and Color Image
Transformation Models) could not be read as text this session, so the plan
states the residual plainly: the after-the-palette position is taken from
the attribute definitions rather than read off the figure. Both shutter
values are display-space values by definition, `(0018,1622)` in P-Values
and `(0018,1624)` in PCS-Values, and a palette input is an indexed value.
Feeding a display-space neutral through a palette would tint it, which is
the appearance change the quoted note says the shutter's position must not
produce. The decision and its AC row stand on that basis.

### HLD section 18, the LUT chain, and where the mask applies

`docs/hld/15-lut-chain.md`, section 18, quoted:

> This is the highest-risk arithmetic in the project. It is specified in
> DICOM PS3.3 C.11 and the stages apply strictly in order. Implement it once,
> in ocelli-pixel, and let the shader read the parameters, do not let a
> second copy of this logic appear anywhere.

The four stages are Modality LUT, VOI LUT, Presentation LUT and Palette or
ICC, in that order. Section 18.2's LINEAR, quoted from the HLD:

> PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
> c' = c - 0.5, w' = w - 1
> x <= c' - w'/2 -> ymin
> x > c' + w'/2 -> ymax
> else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin

The HLD prints a semicolon between the two definitions, replaced with a
comma here for the plan's voice rule, with no change to the arithmetic.

Section 18.3's LINEAR rows for centre 40, width 400, output 0 to 255,
quoted: -160 gives 0.000, -60 gives 63.910, 40 gives 127.819 and 240 gives
255.000, with the -160 and 240 rows clamped at the boundaries.

The mask is not a chain stage. It is applied to the drawn display bytes
after the whole chain, stages 1 to 4 included. The shutter presentation
value is itself a P-Value, the chain's output space, so it is written into
the drawn bytes directly and is never fed through the chain. This keeps
F-193's recorded invariant that overlay bits are not passed through
`LutChain`, and it keeps the reader's shape and bit arithmetic the only copy.
A MONOCHROME1 frame's drawn bytes are already inverted when the mask is
applied, so the shutter value is written as specified and not inverted
again. HLD 18.3's rows are the fixture inputs the mask fixtures build on,
and the drawn bytes for LINEAR are 0, 64, 128, 255 as F-202's AC1 records.

### HLD section 26, performance rules

`docs/hld/23-performance-rules.md`, section 26, quoted:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two
> bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never
> cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The
> intuitions that work in JavaScript do not transfer.

The mask is built once per frame at decode or stage time, never per draw. A
window change on a masked frame is a redraw from the committed samples with
the mask applied at draw time, not a re-decode and not a mask rebuild.

### HLD section 7, tiers, and deviation D-07

`docs/hld/05-rendering.md`, section 7, quoted:

> Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048.
> Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only,
> no compute, no storage buffers, a conservative 3D-texture floor of 256.
> Every feature declares the tier it needs, the tier resolves once at
> startup.

Deviation D-07 adds tier C. The showcase draws frames through the CPU
raster on every tier today, and the mask applies in that raster and in the
native preview route, so the answer is the same on all three tiers. No GPU
mask pass is built in this story. `voi.wgsl` is not touched.

### HLD section 24, the worker protocol, as amended by D-34 and D-35

`docs/hld/21-worker-protocol.md`, section 24, quoted:

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
```

F-202's approved deviations D-34 and D-35 are rows 51 and 52 of
`docs/hld/DEVIATIONS.md` (read this session, and `python3
scripts/deviation_check.py` prints 35 declared rows with every citation
resolving). They shape the landed remote route this story extends. The mask
rides the existing decode-to-render frame transfer and the kept per-frame
facts mechanism. It never crosses to the main thread.

### The F-193 reader this story draws from

`crates/ocelli-dicom/src/overlay.rs`, read in full this session.
`read_overlays(parsed, frame) -> Result<OverlaySet, OverlayError>` walks even
groups `6000` through `601E`, refuses a per-frame functional-group overlay
with `FrameOverlayUnsupported` (`overlay.rs:336` to `:341`), applies the
origin (`overlay_index`, `overlay.rs:185` to `:205`), unpacks 1-bit and
16-bit planes (`plane_bits`, `overlay.rs:580` to `:632`, with the contiguous
per-plane bit offset at 588 to 593), and builds the shutter from
`RECTANGULAR`, `CIRCULAR`, `POLYGONAL` and `BITMAP` names (`read_shutter`,
`overlay.rs:715` to `:746`). `Shutter::hides(row, column)` is true outside
any opening and where a bitmap bit is 1, shapes combining by intersection of
openings (`overlay.rs:264` to `:275`, `shape_hides` at 836 to 864).
`OverlayPlane::bit` takes 1-based image coordinates (`overlay.rs:165` to
`:177`). `OverlaySet::presentation_value()` is `Option<u16>` and absent
stays absent (`overlay.rs:302` to `:304`). The inclusive edge rule is the
reader's landed policy: `ShutterShape::Rectangular` is documented
"Inclusive opening edges" (`overlay.rs:213`) and `shape_hides` hides only
outside the closed interval (`overlay.rs:843`), recorded in
the inclusive-edge paragraph in docs/lld/overlays.md at 16. This story introduces no new edge rule.

The reader's tests are `crates/ocelli-dicom/tests/overlay.rs` with an
`OverlayCase` builder that already carries `overlay_frames`, `frame_origin`
and `number_of_frames` fields (`overlay.rs:383` to `:385` in the test file,
set at `:211` to `:212` and `:238` to `:239`), and
`overlay_second_frame_uses_its_own_bits` at `:203` proves the planes'
bits are contiguous across frames.

The two facts D5 repairs, verified this session: `optional_overlay_frames`
returns `Ok(1)` when `(60xx,0015)` is absent (`overlay.rs:542` to `:544`)
and `optional_frame_origin` returns `Ok(1)` when `(60xx,0051)` is absent
(`overlay.rs:560` to `:562`), so `plane_index` (`overlay.rs:490` to `:497`)
computes `first = 0`, `end = 1` and returns `None` for frame 1 and later,
which `read_group` turns into `Ok(None)` at `overlay.rs:448` to `:450`.
A top-level overlay on a multi-frame image is therefore drawn on frame 0
only, against C.9.2.1.4.

`read_overlays` begins with `project_metadata(parsed)`, which copies every
element except the pixel data into a fresh `MetadataSet`
(`crates/ocelli-dicom/src/frame_open.rs:1194` to `:1224`, read this
session). That copy is the cost S4's probe avoids on frames that carry
nothing to draw.

### The chain's P-value space and the display boundary

`crates/ocelli-pixel/src/lut.rs:456`, quoted: "The VOI stage's output is
already P-Values." `LutChain::apply` maps Stored through stages 1, 2 and 3
in order (`lut.rs:636` to `:638`), so the chain's `Display` output is the
post-inversion P-value space. The render boundary's byte rule is
`display_index` (`crates/ocelli-render/src/colour.rs:518`), which rounds
half up through an exact-comparison search and is the rule the pinned
reference quantises with. The Grey preset table is the identity ramp
(`preset_bytes`, `colour.rs:316` to `:322`: "Display value `d` in `0..255`
maps to RGB `(d, d, d)`"), and the LINEAR ramp path
(`reference_ramp_index`, `colour.rs:448`) complements its own coordinate
when the chain inverts, which composes with the already-inverted chain
output rather than doubling it. `DisplayScale`
(`crates/ocelli-pixel/src/color.rs:294` to `:298`) is the colour sample and
palette rule and is deliberately not cited for the P-value.

### cornerstone3D 5.8.2, the reference floor

The pinned dist is not installed in this worktree this session
(`tools/oracle/node_modules` absent, `ls`), so the three facts were
re-read from the main checkout's install at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs/`,
read-only, this session. `core/package.json` names `"version": "5.8.2"`.

1. The loader parses the overlay plane module as metadata and does not draw
   it. `dicom-image-loader/dist/esm/imageLoader/wadouri/metaData/getOverlayPlaneModule.js`
   walks the overlay groups, expands Overlay Data into one array entry per
   bit from the low bit of each byte (`pixelData[i * 8 + k] = (byte >> k) &
   0b1`), and returns rows, columns, type, a zero-based origin
   (`int16(..., 1) - 1` for the column and `int16(..., 0) - 1` for the
   row), the expanded `pixelData`, description, label and the three ROI
   strings. The same file exists under `imageLoader/wadors/metaData/`.
   `grep -rn "OVERLAY_PLANE" core/dist/esm` returns nothing, so no renderer
   consumes the module.
2. No display shutter exists anywhere in the pinned packages.
   `grep -rli "shutter"` over the whole `@cornerstonejs` tree returns zero
   files.
3. `core/dist/esm/types/IViewport.d.ts:22` has `asOverlay?: boolean` inside
   `ReferenceCompatibleOptions`, which is a view-reference option for
   rendering a referenced image, not a 60xx overlay plane.

So the floor for this feature is metadata parsing only. Drawing overlays and
shutters in the viewer is a departure from the reference, taken because the
standard specifies the presentation behaviour and F-193 reads it, and the
divergence is named in the More row rather than claimed as parity. D-11
keeps the 5.8.2 pin, and D-14's measured-divergence rule is satisfied by
naming the divergence instead of claiming bit-exact reproducibility.

### The showcase's two draw routes

The local route renders in the native process. `preview_frame`
(`examples/folder-viewer/src/preview.rs:418`) decodes into a `HeldFrame`
(`decode_held`, `preview.rs:804`, with the `ParsedDicom` at hand inside
`finish_decode`, `preview.rs:992`) and maps display bytes through
`grey_from_table` (`preview.rs:1486`) or `grey_from_samples`
(`preview.rs:1533`), one or three bytes per pixel at source extent
(`Preview`, `preview.rs:145` to `:172`). `render_held` is at
`preview.rs:1340`. The page blits those bytes with `putImageData` and scales
them per view on the canvas, so a mask baked into the source-extent buffer
follows every zoom, pan, rotate, flip and device pixel ratio the page
applies. `drawGrey` is at `page.html:3865`, `applyGrey` at `:3188`,
`paintTiles` at `:3919`, `requestGrey` at `:3631` and the reply header read
at `:3694`. The reply headers are written by `from_preview`
(`examples/folder-viewer/src/serve.rs:2460`), with the header block at
`:2699` onward in the `X-Ocelli-*` vocabulary.

The remote route, after F-202 lands, draws in the render worker's CPU
raster. `Session::draw_cpu_mono` (`crates/ocelli-wasm/src/session.rs:851`)
and `draw_cpu_rgb` (`session.rs:907`) call `CpuRaster::raster_into`
(`crates/ocelli-render/src/cpu.rs:337`), `raster_color_into` (`cpu.rs:367`)
and `raster_rgb_into` (`cpu.rs:414`) with the viewport's `View`. Each target
pixel is mapped to a source texel through `index_map` (`cpu.rs:994`),
nearest mode samples one texel through `shade` (`cpu.rs:827`) and linear
mode blends through `blend_points`
(`crates/ocelli-render/src/interpolation.rs:214`) over the display scratch
that `fill_display` (`cpu.rs:758`) or `fill_rgb_planes` (`cpu.rs:776`)
filled, then maps through the preset table (`write_mono_linear`,
`cpu.rs:653`, `write_color_linear`, `cpu.rs:695`). The raster's
interpolation is already switchable (`set_interpolation`, `cpu.rs:250`, `0`
nearest and `1` linear), and `invalidate()` is at `cpu.rs:232`.

## What the specification does not cover

Every decision in this list is made by this plan. The list is not empty.

1. **The mask's home and shape.** No HLD section names a presentation mask.
   The type goes in `ocelli-pixel` because both `ocelli-dicom` and
   `ocelli-render` depend on it (`crates/ocelli-dicom/Cargo.toml:29` and
   `crates/ocelli-render/Cargo.toml:90`, read this session), the builder
   goes beside the reader in `ocelli-dicom`, and the application goes in
   `ocelli-render` and the preview route. One decision function, one wire
   codec, three callers.
2. **The overlay display colour and the toggle.** C.9.2's retired note,
   quoted above, says the rendering is undefined outside a presentation
   state. The viewer default is the display's maximum, `255` for a
   monochrome frame and `255, 255, 255` for a colour frame, applied to the
   drawn byte. It does not flip with the user's invert toggle, because it
   is a chosen display value and not a file value. One toggle covers all
   planes, and `G` and `R` planes draw alike, with the Use book noting that
   an `R` plane is a region bitmap drawn filled. A per-plane colour and
   per-plane toggles wait for a presentation state story and are named as a
   non-goal.
3. **The P-value scale.** `(0018,1622)` spans `0000H` to `FFFFH` and the
   drawn byte is 8-bit. The scale is the chain's own P-value space:
   `byte = display_index(v * 255 / 65535, 255)`, with `display_index` the
   render boundary's rounding rule (`colour.rs:518`). The shift
   alternative `v >> 8` is rejected because it truncates where the chain
   rounds: `0x01FF` is 2 under the decision and 1 under the shift. This is
   a decision, not a transcribed rule, because C.7.6.11 names the units and
   the range but no 8-bit mapping. `DisplayScale` is not cited here, since
   `color.rs` 294 to 298 is the colour sample rule.
4. **The absent neutral value.** C.7.6.11 says the neutralization is
   "undefined if this Attribute is absent or empty". The viewer does not
   invent black. When the shutter is present and no display value resolves
   for the frame, the shutter is not applied and the page names the
   condition in the bottom-right corner line on the local route and on
   `#remote-state` on the remote route. This carries F-193's AC4 rule from
   the panel to the drawing.
5. **Precedence.** A pixel both hidden by the shutter and set by an overlay
   shows the shutter value. The shutter's purpose is to neutralize display
   of a region and the standard's own combination rule is to show the least
   image. The overlay-over-shutter order is the named alternative and is
   rejected.
6. **The mask under linear interpolation.** The masked texels' display
   values are resolved by the rendering consumer once and substituted into
   the active per-corner final-display provider. For Stops, colormap the
   visible image texels to RGB first, substitute the mask's own RGB, then
   blend channels. Grey and colour use the same final-display rule. A hidden texel contributes its
   mask value to the blend and its image value never enters the blend, so
   nothing leaks. The mask does not dilate, because no footprint rule is
   consulted. This matches F-246's native display route, which substitutes mask values
   before its actual kernel. Legacy source-size preview uses a post-pass
   with image bytes at edges. The centre-sample-only alternative is
   recorded and rejected because it leaks hidden pixels through the blend.
   AC21 pins the arithmetic with a hand-computed edge.
7. **After the colormap, and not inverted.** The mask value is written
   after the palette and the preset table, never through them, and the
   user's invert toggle never inverts it. On the remote monochrome route
   the substituted value lives in the chain's own output space, the
   post-inversion P-values of `LutChain::apply` (`lut.rs:636`), so the
   Grey ramp's inverted coordinate (`reference_ramp_index`,
   `colour.rs:448`)
   passes it through unchanged. AC22 and AC23 carry one row each, observed
   on both routes. AC12 is pinned to the Grey colormap so the two routes
   compare byte for byte.
8. **The mask's journey on the remote route.** The 76-byte facts record of
   F-202 is not extended. The mask travels as its own buffer in the
   decode-to-render frame message, pre-sized at stage time, and the render
   session holds it as frame state behind one export that also carries the
   enable flag. The mask stays out of the relayed facts object, which
   carries only a plain `presentation` notice field. No ArrayBuffer
   reaches the page.
9. **The readout.** The mask is display-only. The value at the pointer keeps
   reading the underlying image through the LUT chain. A hidden pixel's
   readout reports the image value, because masking hides presentation and
   is not redaction or de-identification.
10. **A reader refusal on the shown frame.** `read_overlays` errors for that
    frame, including `FrameOverlayUnsupported`, leave the frame drawn
    unmasked and name the reason in the same notice line. A broken overlay
    never blocks the image. A malformed `(0018,1624)` refuses the same way.
11. **The toggle's cache key.** The page's grey cache key gains the overlays
    flag, so a toggled redraw cannot serve the other state's reply
    (`cacheKey`, `page.html:3220`, read this session).
12. **The mask's charged bytes.** A `HeldFrame` carries the mask only when
    its frame has one, and `charged_bytes` (`preview.rs:724`) counts its
    heap bytes the way the value facts and the colour recipe are counted.
    The benchmark workload has no overlays, so no measured band moves from
    mask bytes.
13. **The builder's cost.** Building the mask is one pass over the image's
    pixels reusing `Shutter::hides` and `OverlayPlane::bit`, so a polygonal
    shutter costs `pixels * vertices`. It is paid once per held frame. The
    scanline-fill alternative is recorded with its property test and is not
    built.
14. **No GPU mask pass.** The GPU stack and `voi.wgsl` are untouched. If a
    GPU frame route lands later, the mask travels to it as its own decision.
15. **The reader repair's shape.** When `(60xx,0015)` and `(60xx,0051)` are
    both absent, the reader treats the plane's bit total as one plane and
    answers plane index 0 for every frame, which is C.9.2.1.4's rule. When
    either attribute is present, today's defaults and arithmetic stand.

## Problem and reproducer

Source tree `0f6e4558`. `bin/ocelli.sh test ocelli-dicom overlay` is green
today, so the reader works. Open the showcase on an object that carries an
overlay group `6000` with one bit set and a rectangular shutter with Shutter
Presentation Value `0xFFFF`, and look at the drawn canvas. Current
behaviour: the image draws alone. The overlay bits and the shuttered pixels
are invisible, and nothing in the viewer says the file carries them.
`more.html:159` states the gap: the reader is built, the viewer shows
"Not yet", and the More section at `more.html:244` to `:275` says the tiers
do not draw the module. A second, sharper reproducer is D5's: a two-frame
object with a top-level overlay draws nothing on frame 1 today, because
`plane_index` drops the plane, which the standard's C.9.2.1.4 forbids.

Expected observation after this story: the drawn canvas shows the overlay
bit's pixel at the overlay display value, the shuttered column at the
presentation value byte, the image elsewhere, under every zoom, pan,
rotation, flip and device pixel ratio, on the local route and on the remote
worker route, with a viewer toggle and an honest notice when the file's
shutter names no neutral value, and frame 1 of the D5 reproducer draws its
overlay.

## Scope, API and compatibility

### In scope

- `crates/ocelli-pixel/src/mask.rs` (new), the `PresentationMask` type, the
  one decision function and the wire codec.
- `crates/ocelli-pixel/src/icc.rs`, the CIELab to sRGB decode beside the
  landed D50 matrix, used by the builder for `(0018,1624)`.
- `crates/ocelli-dicom/src/overlay.rs`, the builder
  `presentation_mask(set, overlay_display, colour_frame)`, the new
  `presentation_color()` accessor and parsing, and the D5 repair to
  `plane_index`'s callers.
- `crates/ocelli-render/src/cpu.rs`, `set_mask` and the substitution in the
  nearest shade closures and the two fill functions.
- The local route: the probe, the mask built in `finish_decode`, carried on
  `HeldFrame`, applied in `finish_preview` for both grey and RGB output,
  including the early colour return from `render_held`, the
  `hide_presentation_mask` request flag and reply
  headers in `serve.rs` and `preview.rs`.
- The remote route, after F-202 lands: the mask built per decode in
  `remote.rs`, carried in the frame message, held by the render session
  behind `accept_presentation_mask`, passed to the raster through
  `set_mask`.
- The showcase: one toggle button in the toolbar beside the corners toggle,
  the notice line in the bottom-right corner and on `#remote-state`, the
  cache key term.
- Fixtures first for every arithmetic row, then the code they judge.

### Consumer display resolution

The rendering consumers resolve a MaskDisplay once per accepted mask,
before the pixel loop. PValue(raw) uses existing display_index(raw*255/65535,
255), then replicates that display byte. LinearRgb clamps linear channels,
uses the existing IEC encode_srgb implementation, scales by 255 and uses
display_index, with no new encode formula. Expose that existing function
from ocelli-pixel's icc module and re-export it for these two real consumers.
The resolved mask texel is a final display byte represented as f32 for a
blend. It is never colormapped or user-inverted. Image texels remain their
unrounded floats until the final interpolation quantization.
The helper belongs in existing ocelli-render colour.rs, reused by native
preview/display and CpuRaster. Both files and pixel icc/lib are owned by
this story. No dicom-to-render edge is introduced.

### The mask type

```rust
// crates/ocelli-pixel/src/mask.rs
/// One frame's display mask. PS3.3 C.9.2, C.7.6.11 and C.7.6.15.
/// Bits are packed low bit first, row major, indexed by source pixel.
pub struct PresentationMask {
    columns: u32,
    rows: u32,
    overlay: Option<Box<[u8]>>,
    shutter: Option<Box<[u8]>>,
    overlay_display: MaskDisplay,
    shutter_display: Option<MaskDisplay>,
}

impl PresentationMask {
    pub fn new(
        columns: u32,
        rows: u32,
        overlay: Option<Box<[u8]>>,
        shutter: Option<Box<[u8]>>,
        overlay_display: MaskDisplay,
        shutter_display: Option<MaskDisplay>,
    ) -> Result<Self, MaskError>;

    /// True when any overlay plane sets this source pixel.
    pub fn is_overlay_set(&self, pixel: u32) -> bool;
    /// True when the shutter neutralizes this source pixel. False when no
    /// display value resolved, the undefined case of C.7.6.11.
    pub fn hides(&self, pixel: u32) -> bool;
    pub const fn overlay_display(&self) -> MaskDisplay;
    pub const fn shutter_display(&self) -> Option<MaskDisplay>;
    /// The displayed value for one source pixel, or None to draw as
    /// computed. The shutter value wins over the overlay value.
    pub fn display_value(&self, pixel: u32) -> Option<MaskDisplay>;
    pub const fn is_empty(&self) -> bool;
    pub fn heap_bytes(&self) -> usize;
    /// The decode-to-render wire form. Little endian.
    pub fn encode(&self, out: &mut Vec<u8>);
    pub fn decode(bytes: &[u8]) -> Result<Self, MaskError>;
}

pub enum MaskDisplay { PValue(u16), LinearRgb([f32; 3]) }
pub enum MaskError { Extent, Length, Flags, Display }
```

The crate is `no_std` with `alloc` (`crates/ocelli-pixel/src/lib.rs:10` to
`:12`, read this session), so the mask's buffers are `alloc::boxed::Box`
and `alloc::vec::Vec` and no std path is added.

`display_value` is the single decision and takes no drawn bytes, per N4:
when `hides(pixel)` it returns the shutter display, else when
`is_overlay_set(pixel)` the overlay display, else `None`. The shutter
display is the raw PValue or CIELab-derived f32 linear RGB triple,
or None when no value resolves. Neither ocelli-pixel nor ocelli-dicom
imports ocelli-render to quantize it. Consumers own final display encoding.
The little-endian wire has u32 columns, rows, flags, then two fixed 16-byte
display slots. Each slot has u8 kind (0=PValue,1=LinearRgb), reserved u8=0,
u16 raw P-value and three f32 linear channels. Unused fields are zero.
A shutter slot absent by flags is all zero. Header is 44 bytes, followed by
packed overlay bits and packed shutter bits, each ceil(pixels/8) when
present. Reject nonfinite RGB or unknown kinds as Display, invalid reserved
bits/flags as Flags, and checked size overflow as Extent. An absent display value sends no shutter
bits at all, and the notice rides the facts object. `decode` refuses a
length that disagrees with the header (`Length`), flags bits above 1
(`Flags`, N5), or a pixel count over `u32::MAX / 8` (`Extent`).

### The builder and the reader changes

```rust
// crates/ocelli-dicom/src/overlay.rs
/// The display mask for one frame from a read set. The overlay display is
/// the viewer's chosen colour, a policy the standard leaves undefined
/// outside a presentation state, C.9.2. `colour_frame` selects which
/// shutter attribute resolves, C.7.6.11's monochrome and colour displays.
pub fn presentation_mask(
    set: &OverlaySet,
    overlay_display: MaskDisplay,
    colour_frame: bool,
) -> Result<PresentationMask, MaskError>;
```

It iterates the image's pixels once. The overlay bit for a pixel is the
union of the planes' `bit(row, column)`. The shutter bit is
`shutter.hides(row, column)` when the set carries a shutter. The shutter
display resolves once: on a monochrome frame, MaskDisplay::PValue(presentation_value())
without scaling when present and `None` when absent. On a colour
frame, `presentation_color()` converted through the CIELab decode when
present, otherwise MaskDisplay::PValue(presentation_value()) with the raw u16, otherwise `None`. The builder reuses the reader's shape and bit
arithmetic and introduces no second copy of it.

Two reader additions, both in this story's write set.

- `OverlaySet::presentation_color() -> Option<[u16; 3]>` returns the raw
  `(0018,1624)` triplet. `read_overlays` parses it as VR US VM 3 and
  refuses with `OverlayReason::Shutter` when the attribute is present and
  not exactly that, so a malformed colour value names a refusal instead of
  drawing one.
- The D5 repair. In `read_group`, when `(60xx,0015)` and `(60xx,0051)` are
  both absent, the plane answers on every frame with plane index 0 and a
  one-plane bit total. `optional_overlay_frames` and
  `optional_frame_origin` keep their present-value behaviour unchanged,
  and `plane_index` itself is untouched.

### The presence probe

Before any `read_overlays` call on a frame, the caller probes
`parsed.object()` directly, with no metadata copy: any even group `6000`
through `601E` carrying `(60xx,0010)`, the presence of `(0018,1600)`, or a
an overlay-group element within the requested frame's item of
(5200,9230), detected with the recursive set_has_overlay_group predicate.
Absent all three, the
frame has nothing to draw and nothing to refuse, and no
`project_metadata` copy runs. The third condition keeps AC11's refusal
reachable without triggering for unrelated enhanced attributes. Enhanced
objects pay the requested-frame recursive probe walk, so the probe is not
claimed walk-free for every unmasked frame. The probe is a
pure exported function in `ocelli-dicom` beside `read_overlays`, so the
preview crate and, after F-202, `remote.rs` call the same one, and it is
unit tested against a bare object and against each of the three shapes.

### The local route

`finish_decode` probes, then builds the mask from the `ParsedDicom` it
already holds with `read_overlays(parsed, frame)` and `presentation_mask`,
stores it on `HeldFrame` as
`mask: Result<Option<PresentationMask>, OverlayReason>` and counts its
heap bytes in `charged_bytes` (`preview.rs:724`). A reader refusal stores
the reason and no mask, so the image still draws. `finish_preview` applies
the post-pass to both grey and RGB output, including `render_held`'s early
colour return, when the request does not hide the mask and the mask is
present: for each source pixel, `display_value`
returns raw MaskDisplay. The local render consumer resolves it to display
bytes with the same consumer helper as the CPU raster, then replaces the
output after chain and inversion. F-246's resampled display route resolves
that value before its blend, rather than resampling a rounded image preview. The request carries
`hide_presentation_mask: bool` on `FrameRequest`, default false, parsed
from an `X-Ocelli-Overlays` request header whose value `0` means hidden
and whose absence or `1` means shown. The reply names the outcome in two
new headers, `X-Ocelli-Overlay-Bits` with the set overlay bit count and
`X-Ocelli-Shutter` with `applied`, `absent-value`, `none` or
`refused-<code>`, read by the page beside the palette fallback header at
`page.html:3694`.

### The remote route, waiting on F-202

Each part below waits for F-202's landing and is written against its
approved design.

- `remote.rs` reserves the wire maximum 44+2*ceil(pixels/8) with checked
  arithmetic when staging a masked instance. At 8192*8192 that is 16,777,260
  bytes. No render-loop allocation occurs. Masked-frame decode may allocate
  outside the render loop. Unmasked frames retain no mask buffer. Do not
  claim no allocation at every frame step merely because a wire buffer was
  reserved. Two exports join the
  decode-worker surface, conditional on the feature exactly like the
  others: `mask_ptr() -> u32` and `mask_len() -> u32`. `decode_staged`
  builds the frame's mask from the kept parse with the same
  `read_overlays` and `presentation_mask`, writes the wire form into the
  buffer, and leaves the length 0 when the frame has no mask, so an
  unmasked frame costs one probe and no buffer. The worker copies the
  bytes out with the landed `exportDecodedFrame(wasm, mask_ptr(),
  mask_len())`, the same copy-out the samples and the record use, and
  posts the buffer as its own field on the frame message, omitted when
  the length is 0.
- The two worker field allowlists are amended by name. The decode worker's
  `frame` message gains the mask field. The render worker accepts it,
  hands it to the session, and never relays it: the relayed facts object
  keeps F-202's field list plus the plain `presentation` notice field and
  gains no mask field. AC24 asserts the page never receives the mask.
- The render session gains accept_presentation_mask(ticket,len,enable,
  index,epoch,content), with the same frame identity as commit_cached_frame.
  Validate index/stack epoch/content/current extent against the current
  displayed commit before consuming a nonzero mask ticket. A source change
  before accept returns Stale and preserves the new source's mask state. A nonzero ticket accepts a wire-form mask over the ticketed
  bulk slot after the frame commit and stores it. Ticket 0 changes only
  the enable flag, which is the toggle path and sends no mask bytes.
  Either way the call validates against the committed frame's pixel
  count, copies into owned storage, sets the flag, and calls
  `raster.set_mask(...)` on the CPU raster, which marks the frame dirty
  through `invalidate()` (`cpu.rs:232`). A wrong-length mask refuses
  without storing, which leaves the just-committed frame unmasked, per
  D8. A repeated identical accept of the same frame is a no-op.
- One session helper clears current mask state from commit_current_frame,
  clear_selected_source and the Hit arm of show_resident before restoring
  state. Cache the accepted mask beside the CommittedFrame, charged by
  actual owned bit-plane capacity plus its owned display descriptor bytes.
  The acceptance owner is Session::accept_presentation_mask: after
  validation, remove the matching cached CommittedFrame with frames.remove,
  move its sample Vec into a replacement carrying the accepted mask and
  reinsert it under the same FrameKey/ContentId through frames.insert.
  Add CommittedFrame::set_mask on the owned value returned by frames.remove,
  preserving its private sample Vec. This concrete mutator updates its mask
  and the existing Budgeted::bytes computation, so no sample clone or new
  forwarding wrapper is required for that replacement. Budgeted::bytes sums
  sample bytes, mask plane capacities and the mask descriptor's actual
  size. Emit ordinary admission/eviction/refusal events and update counters.
  If mask growth refuses cache admission, leave the displayed masked frame
  usable but uncached, so a later lookup misses instead of restoring the
  old unmasked entry. If the entry was already evicted, do not create an
  unrelated entry or claim resident success. Identical repeated acceptance
  does not replace/recharge an equal mask twice. Ticket0 toggles only the
  view flag and neither consumes a foreign slot nor changes cached bytes.
  Bad mask bytes leave the newly committed frame unmasked. An omitted
  mask keeps the existing sample-only cache entry valid for that unmasked
  frame. A resident hit restores that frame's cached mask without decode. An omitted
  mask on a newly committed frame remains unmasked. The frame budget includes
  samples and mask together. Source clearing never leaves a mask behind.
- The draw calls are unchanged. `draw_cpu_mono` and `draw_cpu_rgb` keep
  their signatures, because the raster holds the mask set at accept time
  and applies it in the active per-corner display providers after F-246.
  For monochrome Stops, map visible texels to RGB, substitute each mask's
  own final display RGB, then blend channels. Grey and RGB use the same
  substitution order. Nearest also substitutes after colormapping. Do not
  add hooks to inactive fill_display/fill_rgb_planes after F-246 removes
  their use.
- The overlay and shutter notice rides the facts object as a plain
  `presentation` field with the overlay bit count and the shutter state,
  written to `#remote-state` (`page.html:766` on this base).
- scripts/pin_and_size_check.py DECODE_EXPORTS and
  scripts/tests/test_pin_and_size_check.py are in the direct write set.
  The effect to record: F-202's recorded decode export
  allowlist grows by exactly the two names, and the decode module's size
  is re-measured once through F-202's AC11 accept path with the recorded
  cause, because two exports and the builder add module bytes. The render
  budget is untouched, proved by the same gate.

### The showcase control and notices

One checkbox button `toggle-overlays`, modelled on `toggle-corners`
(`page.html:799`, handler `:1756` to `:1758`), in the toolbar beside it,
aria-label "Overlays and shutter", no keyboard shortcut in this story.
The flag is page state, default on. On the local route it joins the cache
key and re-requests the drawn frames. On the remote route it sends the
flag-only form of `accept_presentation_mask` and the raster invalidates,
with no bytes re-sent. The notice line appends to the bottom-right
corner's `windowLine` after the palette fallback line (`page.html:4423`),
reading "The shutter presentation value is absent." or naming a reader
refusal, and never appears when nothing is wrong.

### Explicit non-goals

- No softcopy presentation state (GS PS, C.10.5) read, applied or written.
  No overlay activation module, no per-plane colours, no per-plane toggles.
- No GPU mask pass, no `voi.wgsl` change, no new command kind, no new
  `@ocelli/core` export.
- No change to the reader's other refusals or the boundary demo's overlay
  panel, which `README.md:200` describes and which stays as it is. The
  demo's synthetic object is not reused, per N8.
- No redaction claim. The mask hides presentation and changes no stored or
  modality value, and no notice says otherwise.
- No corpus rows and no oracle comparison rows, because the corpus carries
  no overlay objects (`grep -ic overlay corpus/manifest.tsv` prints 0,
  this session) and the reference draws neither feature.

### Compatibility

Existing local routes are unchanged when a file carries no overlay and no
shutter, and the ordinary top-level probe avoids a metadata copy, while enhanced per-frame probes still walk the requested item. `bin/ocelli.sh test
ocelli-dicom overlay` stays green after the D5 repair, because its
fixtures all declare frames the overlay covers. The `FrameRequest` gains
one `bool` field with a false default, so the 117 `FrameRequest::default()`
sites compile unchanged and keep masks on. The `HeldFrame` grows by one
field and its charged bytes grow by the mask when present. Coordinator note
of 2026-11-21: three inline fields landed, the mask result, the shutter
absent value and the overlay bits, and `size_of::<HeldFrame>()` is charged
as before. The growth moved a 662 byte header margin in F-216's inflight
test past the frame overhead, so that test now pins the frame step's used
bytes to the held frame's own charged bytes rather than to the cached file. The grey cache
key gains a term, which invalidates nothing across a restart because the
cache is process-local. `Cargo.lock` gains no new external package.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Local preview draw, `render_held` in `examples/folder-viewer/src/preview.rs` | `read_overlays`, `presentation_mask` and `display_value` from `ocelli-dicom` and `ocelli-pixel` | The `X-Ocelli-Overlays` request flag, one post-pass at source extent after the chain and inversion | Grey bytes with the mask applied, the two reply headers |
| Local page, `page.html` | The reply headers and the toggle | One page flag, the cache key term, the BR corner notice | Masked pixels under every view transform, the notice line |
| Remote decode worker, `examples/folder-viewer/src/decode-worker.js` after F-202 | `read_overlays` and `presentation_mask` over the kept parse in `remote.rs` | One pre-sized mask buffer per staged instance, written per decode | The mask buffer on the frame message and the `facts` reply's notice field |
| Remote render session, `crates/ocelli-wasm/src/session.rs` after F-202 | `PresentationMask::decode` and `CpuRaster::set_mask` | Validated against the committed frame's pixel count, cleared at each commit, flag-only toggle | Masked raster output on every tier |
| Remote page, `page.html` after F-202 | The facts object's `presentation` field and `#remote-state` | The render worker holds the toggle and strips the mask | The notice and the toggle redraw, never a mask byte |
| `ocelli-seg`, the render graph's `SegOverlay` pass | `docs/hld/19-render-graph.md:24` | Unchanged, this is not a segmentation overlay | Unchanged |

Ownership recorded once here. Units, the mask is indexed by source pixel
and the drawn byte is 8-bit display space. Rounding, the P-value byte is
`display_index` of the scaled value, and the image bytes keep the
pipeline's own rounding. Selection, the mask is per frame and follows the
frame index the page and the session already hold. Conversion, the mask is
applied after stages 1 to 4 and after inversion, once, and the CIELab
value converts through the landed matrix once per builder call. State
transitions, the decode and stage owners build the mask, the draw owners
apply it, the page owns only the toggle.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Local draw, frame with overlay or shutter | Preview request, masks on | Mask built at decode, grey bytes masked, the two headers set | A reader refusal draws unmasked and names the reason, the image is unchanged |
| Local draw, masks hidden | Preview request with `X-Ocelli-Overlays: 0` | Plain chain bytes, the cache key differs | No mask build, no headers beyond the defaults |
| Local draw, shutter with no resolvable value | Preview request | Image bytes unchanged by the shutter, the notice line set | No invented neutral value, the overlay still draws |
| Frame step on a multiframe with per-frame overlays | ArrowRight or the scrubber | Each frame's own mask from its plane index | A frame with no covering overlay draws unmasked |
| Frame step on a multiframe with a top-level overlay, after the D5 repair | ArrowRight | The same overlay on every frame, plane index 0 | No frame drops the plane |
| Remote display after F-202 | Frame message with a mask buffer | The session accepts and stores it, the draw applies it | A wire form disagreeing with the committed frame refuses, the new frame draws unmasked and names the refusal |
| Remote frame commit after F-202 | `commit_current_frame` | The session's mask clears before the new frame's mask arrives | An omitted mask buffer leaves the new frame unmasked |
| Remote toggle after F-202 | The button | Flag-only accept, `invalidate()`, a redraw with the other mask state | No mask bytes re-sent, the committed frame unchanged |
| Remote resident hit after F-202 | `facts` reply | The kept mask restores without decoding | An absent kept mask draws unmasked and names it |
| Toggle on the local route | The button | A redraw with the other mask state, the cache key distinguishes them | A stale cached reply of the other state is never served |
| Any route, frame with no overlays and no shutter | Any draw | The probe finds nothing, no mask exists, no notice | No metadata copy, no allocation beyond the probe |

Invariants that span consumers. The mask arithmetic exists once, in
`ocelli-pixel`'s decision function and the reader's shape rules, and
neither route keeps a copy. The mask never changes stored, modality or
palette values, and no readout reads it. The main thread never sees a mask
buffer or a mask bit. A refused mask never replaces the last drawn frame
and never leaves a stale mask on a new frame. The absent presentation
value never becomes black silently.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `PresentationMask` on `HeldFrame` | `finish_decode` in the native process | The held frame's cache entry | The first masked draw | The mask leaves with the frame's eviction, a rebuild is deterministic |
| Mask buffer in `remote.rs` after F-202 | Pre-sized at `stage_body`, written per `decode_staged` | The staged instance's generation and the frame index | The frame message send | A rebuild on the next decode is identical, the kept table is per instance |
| Session mask state after F-202 | `accept_presentation_mask` over the bulk slot | The render session's current frame | The copy into owned storage after validation | A bad wire form refuses and the new frame draws unmasked, a flag change invalidates, a duplicate accept is a no-op |
| Drawn canvas pixels | The raster's substituted write, or the preview post-pass | The viewport's frame generation | The `putImageData` or publish that carries them | A failure before the commit leaves the last drawn frame, the retry redraws from the same inputs |
| The toggle flag and the notice line | The page | One page flag, per-draw header values | The next draw after the toggle | A stale grey reply of the other state is refused by the cache key |

Validation before an idle or cached return. The mask's wire form is checked
against the committed frame's pixel count before the session stores it. The
preview post-pass validates output shape and source pixel count for both
grey and RGB before the first write. The sequence valid draw, incompatible
request, valid retry is exercised before and after settlement in the
browser cases.

## Numbered acceptance inventory

The fixture arithmetic is shown with each row it belongs to. All image
fixtures are MONOCHROME2 with rescale 1 and 0, window centre 40, width 400,
LINEAR, so a stored 40 draws 128 by HLD 18.3's row, and the chain bytes for
stored -160, -60, 40, 240 are 0, 64, 128, 255.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | A 4 by 4 monochrome frame of stored 40 everywhere draws 128 in every pixel. Overlay group `6000`, rows 2, columns 2, origin `1\1`, Overlay Data OB bytes 0x01,0x00 (one meaningful byte plus even-length pad), so overlay pixel (1,1) is set, which maps to image (1,1) by `image = overlay + origin - 1`. The drawn canvas shows 255 at image pixel (1,1) and 128 elsewhere, with no request flag sent, the default state | `crates/ocelli-dicom/tests/overlay.rs` mask builder fixture first, then the browser case reading the real canvas bytes through a scratch canvas, citing PS3.3 C.9.2 | A text or stub panel counted as drawing, or a 0-based reading of `1\1` that applies the origin without the minus one and so lights (2,2) instead of (1,1) | Implementation, then integrated browser |
| AC2 | The same plane with origin `0\0`. The overlay's (1,1) maps to image (0,0), outside the 4 by 4 image, so no image pixel is masked, `outside_count` is 1, and the canvas shows 128 everywhere | The builder fixture and the browser case, citing the C.9.2 origin note | An origin clamped to `1\1`, which draws the bit at (1,1), or bits wrapped into the image | Implementation, then integrated browser |
| AC3 | A 4 by 1 frame, stored -160, -60, 40, 240. The chain bytes are 0, 64, 128, 255, from HLD 18.3's rows 0.000, 63.910, 127.819, 255.000 through `display_index`. A rectangular shutter left 2, right 4, upper 1, lower 4, presentation value `0xFFFF`, so byte 255. Column 1 is the only hidden column, because column 1 is below `left` 2 and columns 2 to 4 are inside the inclusive opening, the reader's landed policy. Drawn bytes are 255, 64, 128, 255 | Fixture citing PS3.3 C.7.6.11 and HLD 18.3, then the browser bytes | An exclusive left edge, which hides column 2 as well and draws 255, 255, 128, 255, or a shutter that never applies | Implementation, then integrated browser |
| AC4 | A 4 by 4 frame of stored 40 everywhere, so the image is 128 everywhere, with a rectangular shutter left 2, right 4, upper 1, lower 4 and a circular shutter centre row 2, column 3, radius 2, combined, presentation value `0xFFFF`, byte 255. The rect opening is columns 2 to 4, rows 1 to 4. The circle opening is `(row - 2)^2 + (column - 3)^2 <= 4`, which covers (1,2), (1,3), (1,4), (2,1) to (2,4), (3,2), (3,3), (3,4) and (4,3), the last on the radius because the comparison is at-most. Visible is the intersection: 128 at rows 1 to 3 columns 2 to 4 and at (4,3). Hidden: 255 at all of column 1, at (4,2) and at (4,4) | Fixture citing the C.7.6.11 combined-shape sentence, then the browser bytes | A union of openings, which would show (4,4) as 128, a circle whose radius comparison is exclusive, which shows (4,3) as 255, or a row and column swap of `(0018,1610)`, which reads the centre as row 3, column 2 and shows (2,4) as 255 instead of 128 | Implementation, then integrated browser |
| AC5 | A 4 by 4 frame of stored 40 everywhere, drawing 128. A bitmap shutter on group `6000` with the bit at image (1,1), plus a real graphic plane on group `6002` with the bit at (2,2), presentation value `0x0000`, byte 0. The mask's overlay count is 1, at (2,2), the shutter count is 1, at (1,1), the drawn bytes are 0 at (1,1) and 255 at (2,2) and 128 elsewhere | Fixture citing PS3.3 C.7.6.15, asserting the counts and the bytes | A builder leaving the bitmap group in the plane list is rejected only by overlay-count 2 versus 1. Shutter precedence still draws 0 at(1,1). A separate wrong shutter-value mutation is rejected by that pixel drawing 255 | Implementation, then integrated browser |
| AC6 | Presentation values `0xFFFF`, `0x8000` and `0x01FF` draw 255, 128 and 2 through `display_index(v * 255 / 65535, 255)`: `0xFFFF` gives 255.0, `0x8000` gives 127.50195 in f32 and rounds to 128, `0x01FF` gives 1.98833 and rounds to 2, where the shift `v >> 8` gives 1. A MONOCHROME1 frame of stored -160, -60, 40, 240, window 40 and 400, with the AC3 shutter geometry but presentation 0x8000, draws 128,191,127,0, column 1 at the un-inverted mask byte and columns 2 to 4 at the inverted chain bytes | Fixture with the scaling shown working in a comment, citing C.7.6.11's P-value range, `lut.rs:456` and `colour.rs:518`, plus the browser bytes for the invert case | The shift rule, which draws 1 at `0x01FF`, or the chain's invert applied to the shutter value, which would draw 127 in the hidden column, while a dropped mask draws 255 | Implementation, then integrated browser |
| AC7 | A shutter with no `(0018,1622)` and no `(0018,1624)`. The image draws with no neutralization, the notice line names the absent value, and any overlay still draws | Fixture plus the browser corner text, citing C.7.6.11's "undefined if absent" and F-193's AC4 | An invented 0 or an invented `0xFFFF` written into the hidden pixels | Implementation, then integrated browser |
| AC8 | A colour frame with a rectangular shutter. With presentation value `0x8000` the hidden pixels draw 128, 128, 128, the monochrome value replicated. With `(0018,1624)` of `0x0000, 0x8080, 0x8080` they draw 0, 0, 0, and with `0x8000, 0x8080, 0x8080` they draw 119, 119, 119, both through the C.10.7.1.1 decode and the landed D50 matrix, computed below. `0xFFFF, 0x8080, 0x8080` draws 255, 255, 255, confirming white maps to 1 at ICC PCS white 0.9642,1,0.8249 with round-to-nearest. This uses the F-271 kept matrix, or re-derive if that outcome changes | Fixture citing C.7.6.11's colour display sentence, C.10.7.1.1 and the matrix constant at `icc.rs`, then the browser bytes | One channel masked, a colour frame refused by name, or the CIELab value ignored so `0x8000, 0x8080, 0x8080` draws 128 | Implementation, then integrated browser |
| AC9 | A two frame object with `Number of Frames in Overlay` 2, no `(60xx,0051)`, each plane 1 by 2, data bytes `0x09, 0x01`. The planes' bits are contiguous: plane 0 at bit 0, plane 1 at bit 2, per `plane_bits`' `offset = pixels * plane_index`. Frame 0 draws the overlay at (1,1), bit 0, and frame 1 at (1,2), bit 3, so frame 0 shows 255, 128 and frame 1 shows 128, 255, and stepping frames updates the mask | Fixture citing C.9.2's data order and the reader's contiguous offset at `overlay.rs:588` to `:593` and `overlay_second_frame_uses_its_own_bits`, then the browser step case | A byte-padded offset that starts plane 1 at bit 8, which lights frame 1 at (1,1) from byte 1's bit 0 and shows 255, 128 there, or one mask for all frames | Implementation, then integrated browser |
| AC10 | A multi-frame object with a top-level overlay and no `(60xx,0015)` or `(60xx,0051)`. `read_overlays(&parsed, 1)` on a 2-frame object returns the plane with its bit set, per C.9.2.1.4, and the viewer draws the overlay on every frame. Today the plane is dropped from frame 1 on, which is the D5 defect the reader repair removes | Reader fixture at frame 1 of 2, written first and observed red on the current tree, then the browser step case, citing C.9.2.1.4 | The current tree's behaviour, a mask on frame 0 only | Implementation |
| AC11 | A frame whose overlay sits in its per-frame functional groups is refused `FrameOverlayUnsupported` by the reader. The probe sees an overlay-group element inside the requested frame's item, using the same predicate as set_has_overlay_group, and calls read_overlays. Presence of (5200,9230) alone does not trigger it, the showcase draws the frame unmasked and names the reason in the notice | Fixture reusing the reader's refusal plus the browser notice text | A probe that skips the functional groups check, so the frame draws silently unmasked, or a blank frame, or a preview refusal | Implementation, then integrated browser |
| AC12 | The local route and the remote route draw the same mask the same way, pinned to the Grey colormap. On one synthetic masked instance drawn through a session whose preset is Grey, the local preview's grey bytes and the remote raster's output at the same source positions agree, at device extent equal to source extent | `examples/folder-viewer/tests/remote_route.rs` extended after F-202, the AC28 pattern | A mask applied in one route only, or a drifted second copy of the decision whose bytes diverge at the same positions | Implementation |
| AC13 | The toggle draws and undraws. Toggling off re-renders the plain image, toggling on re-applies the mask, and the grey cache never serves the other state's reply across the toggle, in single and tile mode | Browser case over the real page, toggling and reading bytes both ways | A toggle that changes nothing, or a cached reply of the other state | Integrated browser |
| AC14 | After F-202, a three frame masked remote instance steps 0, 1, 0. The return answers from the cache with no second decode and draws frame 0's own mask, whose packed allocations and display descriptor are charged with its committed frame. Clear selected source then load an unmasked frame and assert no mask survives | `examples/folder-viewer/tests/browser/worker.mjs` extended, plus the Rust kept-table test Also assert cache charge before/after mask attachment, identical accept no duplicate charge, mask growth beyond budget evicts/refuses with current display still usable and subsequent resident miss, and source selection change before accept returnsStale without mutating the new frame. | A mask that survives the frame change, or a resident hit that loses the mask | Implementation, then integrated browser |
| AC15 | After F-202, on a remote instance where frame N is masked and drawn, the mask of frame N+1 has a pixel count that disagrees with the committed frame. `accept_presentation_mask` refuses it, frame N+1 draws unmasked and names the refusal, because the commit cleared the previous mask and the refused bytes were never stored. A valid retry then draws N+1's own mask, before and after a settled draw, and an omitted mask buffer on a new frame message leaves the new frame unmasked | Rust session test plus the browser refusal case | A silent wrong-length draw, a panic, the previous frame's mask left showing on the new frame, or a refusal that poisons the session | Implementation, then integrated browser |
| AC16 | The value at the pointer over a hidden pixel reports the image's modality value, not the shutter byte | `examples/folder-viewer/tests/browser/readout.mjs` extended with one case over a masked frame | A readout that reports the mask, or a mask that changed stored values | Integrated browser |
| AC17 | Every existing viewer browser suite passes with unchanged expectations, and the new suite is registered in `bin/ocelli.sh` under `viewer-browser` | `bin/ocelli.sh gate viewer-browser`, exit codes read from the command | A changed old expectation or a skipped suite counted as coverage | Integrated browser |
| AC18 | The More matrix row for F-247 at `more.html:159` names the delivered workflow and states the divergence from cornerstone3D 5.8.2, which parses the overlay plane module and draws neither overlays nor shutters. The More section, the Use book and README match the delivered behaviour | The More snapshot check and a read of the three documents | An overstated row, a parity claim, or the "Not yet" text left standing | Integration and docs |
| AC19 | All six viewer subjects are recorded before and after through the F-245 acquisition procedure on an idle host, because both the decode path and the render path change: `viewer.open`, `viewer.first_image`, `viewer.window_step`, `viewer.scroll_rate`, `viewer.resident_memory` and `viewer.colour_frame`, compared against the existing bands in `ci/bench-baseline.json`, with the raw records. The render budget `ci/wasm-size-budget.json` and the decode budget `ci/wasm-decode-size.json` are named and measured at implementation through `bin/ocelli.sh gate wasm`. A run on a host that is not idle is a recorded observation and leaves the row open | `bin/ocelli.sh bench` over the six subjects, `tools/bench/subjects.json`, and the two budget records | A debug timing, an unrun measurement claimed green, a changed tolerance, or a budget edit instead of a re-measure | External, idle host required |
| AC20 | No new deviation, no tolerance change, no `unsafe`, `wasm-bindgen` only in `ocelli-wasm`, no pixel byte crossing to the main thread on either route | `python3 scripts/deviation_check.py`, `bin/ocelli.sh gate unsafe`, `bin/ocelli.sh gate bindgen pins`, and the suite's transfer assertions | A deviation invented for a routine choice, or a mask buffer posted to the page | Implementation and gates |
| AC21 | A 2 by 1 source, stored 0 at texel 0 and 128 at texel 1, LINEAR_EXACT centre 127.5 width 255, so the unrounded display floats are exactly 0 and 128. A shutter hides texel 0 with presentation `0xFFFF`, mask value 255. At one to one, linear mode reads only the masked texel, because a zero fraction does not read the next texel, and draws 255. Linear mode over a single target pixel whose centre lands on source index 0.5, the 2 to 1 downscale, blends the substituted values: 0.5 * 255 + 0.5 * 128 = 191.5 exactly in f32, and the Grey ramp maps 191.5 to 192, from `reference_ramp_index`'s coordinate 191.5 / 255 = 0.75098, times 1024 floor 769, over 1023, times 255 = 191.686, rounded half to even | `crates/ocelli-render/tests/mask.rs`, hand computed and mutation killed | A blend that uses the hidden texel's image value, which draws 0.5 * 0 + 0.5 * 128 = 64, or a centre-only rule, which draws 64 at the two-to-one centre | Implementation |
| AC22 | The mask is applied after the colormap. On the remote route a pseudo-colour palette frame with a shutter draws the hidden pixels at the mask value, not the palette colour at the mask index, because substitution happens in the active final-display RGB provider after the palette stage. For remote monochrome Stops, test Nearest and Linear with a mask 128 and Stops mapping 128 to red 255,0,0: the mask stays grey 128. Linear maps visible texels to RGB first, substitutes mask in that final display domain, then blends channels, matching colour. Grey remains an identity control | Fixture per route citing PS3.4 N.2's order note and C.7.6.11's display-space values | The mask value fed through the palette or the preset table, which tints a 128 grey to the palette's colour at 128 | Implementation, then integrated for the remote row |
| AC23 | The mask is not inverted by the user's invert toggle. A MONOCHROME1 frame with a shuttered column of presentation 0x8000, mask 128, draws 128 there with invert off and with invert on, on both routes, while the unmasked columns flip between the two states | Fixture per route plus the browser bytes both ways | The mask value passed through the inversion, which draws 127 in the hidden column when invert is on | Implementation, then integrated browser |
| AC24 | After F-202, the page never receives the mask. The relayed facts object the page reads carries the plain `presentation` notice field and no mask field, and no transfer list of any page-inbound message contains the mask buffer | The browser suite's wrapped `MessagePort.prototype.postMessage` observation, the F-202 AC12 mechanism, plus a source check on both worker scripts' field allowlists | The render worker relaying the mask field it consumed, or the decode worker putting the mask inside the facts object | Implementation, then integrated browser |

Rows AC1 to AC11, AC21 and the fixture halves of AC22 and AC23 name their
fixtures as written first. The values are derived from the transcribed
sections by hand and shown working in the rows, then observed red before
the code exists and killed by one constant mutation after, per HLD 27.2 R2
and R3.

### The AC8 CIELab arithmetic, shown

The decode is `L* = v * 100 / 65535`, `a* = v * 255 / 65535 - 128`, computed
in f32. For `0x8000, 0x8080, 0x8080`: L* = 50.00076, a* = b* = 0. The
CIELab inverse with the ICC D50 white `0.96422, 1.0, 0.82521` gives
`fy = (50.00076 + 16) / 116 = 0.568972`, `yr = fy^3 = 0.184193`, and with
`fx = fy` and `fz = fy`, `X = 0.177602`, `Y = 0.184193`, `Z = 0.151998`.
Through the landed matrix `PCS_TO_SRGB` (`icc.rs`, printed values above the
constant), the linear channels are 0.184176, 0.184191, 0.184273, equal
within the matrix's own precision because the neutral axis maps to neutral.
`encode_srgb` gives 0.466315, 0.466332, 0.466429, times 255 and rounded,
119, 119, 119. For `0x0000, 0x8080, 0x8080`, L* is 0, so XYZ is 0 and the
bytes are 0, 0, 0. For `0xFFFF, 0x8080, 0x8080`, L* is 100, XYZ is the D50
white, the linear channels are 0.99991, 0.99999, 1.00044, the last clipped
to 1 by the landed clamp, and the bytes are 255, 255, 255. All computed
this session in f32 against the printed matrix values.

## Approach

The smallest implementation in the transcribed source, in build order.

1. **The reader repair, fixtures first.** The D5 fixture at frame 1 of 2
   goes into `crates/ocelli-dicom/tests/overlay.rs`, observed red against
   today's `plane_index` drop, then the `read_group` change lands, then one
   constant mutation confirms the kill.
2. **The mask type and the builder.** The `PresentationMask` fixtures and
   the builder fixtures in `crates/ocelli-dicom/tests/overlay.rs` and a new
   `crates/ocelli-pixel/tests/mask.rs`, watched failing, then
   `crates/ocelli-pixel/src/mask.rs`, the CIELab decode beside the matrix
   in `icc.rs`, and the builder with `presentation_color()` in
   `crates/ocelli-dicom/src/overlay.rs`. Mutate one constant, confirm red,
   revert.
3. **The raster.** `crates/ocelli-render/src/cpu.rs` gains `set_mask` and
   the substitution in the two shade closures and the two fill functions.
   Fixtures in `crates/ocelli-render/tests/mask.rs` drive a small raster
   with a mask at identity and scaled views, including AC21's linear edge.
4. **The local route.** The probe, `finish_decode`'s build and carriage,
   `finish_preview`'s post-pass, `serve.rs`'s request flag and reply headers,
   and the Rust route fixtures in `examples/folder-viewer/tests/` pin the
   bytes and the headers.
5. **The page.** The toggle, the cache key term, the notice line, and the
   browser suite `examples/folder-viewer/tests/browser/overlays.mjs`
   registered in `bin/ocelli.sh` after the existing suites, following the
   `readout.mjs` shape of starting the real viewer through
   `tools/bench/src/viewer_work.mjs` and building its own masked objects
   the way `colour.mjs` does.
6. **The remote route, after F-202.** The decode worker's pre-sized buffer,
   the two exports and the copy-out, the frame message and facts fields
   and the field allowlist amendments, the session's
   `accept_presentation_mask` and commit clear, the draw passthrough, the
   route agreement fixture of AC12, and the worker browser cases of AC14,
   AC15 and AC24. Each part names F-202's plan section it amends, and none
   is started before F-202's landing.

Rejected alternatives. Applying the mask in JavaScript on the page puts
per-pixel presentation arithmetic in the shell, which the architecture
assigns to the core, and a page-side mask would not follow the canvas
transforms of the local route. Baking the mask into the samples corrupts
modality values and the auto window, and the remote route's window would
then re-window the mask. A separate mask canvas layer per viewport adds a
second transform to keep in step and a second draw per frame. A new command
kind in `ocelli-viewport` would extend HLD 17.1's eleven ids for a toggle a
session export and the worker already cover. A scanline polygon fill now
would duplicate the landed shape rule without a measurement asking for it.
A footprint rule for the linear path, round 1's any-texel-hidden decides,
is rejected by the lead's S2 ruling, because it dilates the mask by the
filter radius and needs a second rule beside the nearest path's.

## Dependencies, write ownership and resources

Declared dependencies. F-193 is done and is the reader. F-245 is
integrated. F-202 is approved and not built, and the remote half of this
plan waits for it. F-246's design is approved. Its interpolation control
calls the raster's landed
`set_interpolation` from the page, so the two stories meet at `cpu.rs`
with serialized edits by both stories.

### Shared files and their S48 writers

Verified this session with
`grep -l "<file>" .claude/plans/F-2*.md | grep -v F-273` intersected with
the S48 backlog rows. `F-273-design.md` was never opened and is excluded
from every search in this run. F-202 is the declared first writer of the
remote files and lands before this story's remote half.

| File | S48 writers besides this story | This story's rule |
|------|-------------------------------|-------------------|
| `examples/folder-viewer/src/page.html` | F-245, F-248, F-249, F-250, F-263, F-265, F-274, F-275, F-279, F-280, and F-202 first | Whichever story lands second re-reads the file and re-runs `bin/ocelli.sh gate viewer-browser` |
| `crates/ocelli-wasm/src/session.rs` | F-265, F-279, and F-202 first | Same rule |
| `examples/folder-viewer/src/preview.rs` | F-248, F-249, F-250, F-265, F-274, F-275, F-277, and F-202 | Same rule |
| `examples/folder-viewer/src/serve.rs` | F-248, F-249, F-250, F-265, F-274, F-275, F-277, F-280, and F-202 | Same rule |
| `crates/ocelli-render/src/cpu.rs` | F-246 changes cpu.rs to avoid unused full display planes and adds native display.rs sampling, so both files are shared | Whichever of F-246 and F-247 lands second re-reads the file and re-runs the gate |
| `examples/folder-viewer/src/more.html` | Nearly every story | Same rule |

Ordering between stories is the coordinator's, not this plan's. The plan
requires only the re-read and the gate on the second lander, for every row
above.

### The exact write set

Additional explicit paths from the round-3 repair: browser/readout.mjs,
browser/worker.mjs, crates/ocelli-wasm/src/lib.rs for mask_ptr/mask_len,
scripts/pin_and_size_check.py DECODE_EXPORTS and its test, the Rust
kept-table tests, route fixtures, and native display.rs from F-246.
Caching masks adds crates/ocelli-cache/src/image.rs and its budget tests.
Shared writer rules also cover icc.rs(F-271), remote.rs and both worker
scripts(F-202/F-265/F-249), ocelli-dicom/src/lib.rs(F-249/F-265), and
ocelli-pixel/src/lib.rs(F-277). Whichever lands second re-reads and verifies.


1. `crates/ocelli-dicom/src/overlay.rs`, the D5 repair,
   `presentation_color()` and its parsing, the presence probe and the
   builder
2. `crates/ocelli-dicom/src/lib.rs`, the exports
3. `crates/ocelli-dicom/tests/overlay.rs`, the repair and builder fixtures
4. `crates/ocelli-pixel/src/mask.rs` (new), the type, the decision and the
   wire codec
5. `crates/ocelli-pixel/src/icc.rs`, the CIELab decode beside the matrix
6. `crates/ocelli-pixel/src/lib.rs`, the module and export
7. `crates/ocelli-pixel/tests/mask.rs` (new), the type and wire fixtures
8. `crates/ocelli-render/src/cpu.rs`, `set_mask` and the substitution
9. `crates/ocelli-render/src/lib.rs`, the export
10. `crates/ocelli-render/tests/mask.rs` (new), the raster fixtures
11. `examples/folder-viewer/src/preview.rs`, the probe call, the
    `HeldFrame` carriage, the `finish_preview` post-pass,
    `FrameRequest.hide_presentation_mask` and the `Preview` fields
12. `examples/folder-viewer/src/serve.rs`, the request flag, the reply
    headers
13. `examples/folder-viewer/src/page.html`, the toggle, the cache key term,
    the notice line and the remote wiring, after F-202
14. `examples/folder-viewer/src/decode-worker.js` and
    `examples/folder-viewer/src/render-worker.js`, the mask build, the
    message fields, the allowlist amendments and the accept call, after
    F-202
15. `crates/ocelli-wasm/src/remote.rs`, the pre-sized mask buffer, the two
    exports and the build call, after F-202
16. `crates/ocelli-wasm/src/session.rs`, the mask state, the commit clear
    and `accept_presentation_mask`, after F-202
17. `examples/folder-viewer/tests/remote_route.rs`, the route agreement
    rows, after F-202
18. `examples/folder-viewer/tests/browser/overlays.mjs` (new), the browser
    suite
19. `bin/ocelli.sh`, the suite registration
20. `README.md`, `examples/folder-viewer/src/use.html` and
    `examples/folder-viewer/src/more.html`
21. the LLD files, named under LLD impact

`crates/ocelli-pixel/src/mask.rs`, `crates/ocelli-dicom/src/overlay.rs`,
`crates/ocelli-render/src/cpu.rs` and the overlay test file are this
story's alone among the S48 drafts.

### Files that cannot have concurrent writers

`page.html` and the worker scripts are F-202's until it lands, then this
story's, then the cohort's by the table above. `overlay.rs`, `mask.rs` and
the overlay test file are this story's alone. `cpu.rs` is sequenced with
F-246 as stated above, never concurrent.

### Exclusive resources

The browser suites run one started viewer at a time on one port and the
`viewer-browser` arm runs its suites serially (`bin/ocelli.sh:236` onward,
read this session). No GPU device is opened by this story, so no adapter
slot is taken. The bench before and after runs need the host idle, per the
F-245 acquisition procedure.

## Verification and evidence reuse

Focused checks while implementing, exit codes read from the commands
themselves.

```bash
bin/ocelli.sh check ocelli-pixel
bin/ocelli.sh check ocelli-dicom
bin/ocelli.sh check ocelli-render
bin/ocelli.sh test  ocelli-dicom overlay
bin/ocelli.sh test  ocelli-pixel
bin/ocelli.sh test  ocelli-render
bin/ocelli.sh clippy ocelli-render
npm run lint && npm run typecheck && npm run test
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate wasm
```

The final required profile is the feature profile on the staged tree at
completion, plus `viewer-browser`, `wasm`, `prose` and `docs`. The sprint
profile runs once at sprint close.

Input and tool identities. The fixtures are synthetic Part 10 objects built
by the tests and the browser suite, with no patient attributes and no
corpus writes. The browser suite uses the pinned Playwright from
`tools/bench/package.json` and the standing viewer harness
`tools/bench/src/viewer_work.mjs`. The cornerstone facts were re-read from
the pinned 5.8.2 dist at the main checkout this session and are recorded in
the normative section with their commands. The CIELab fixture values were
computed in f32 against the printed matrix this session and are shown in
the AC8 note.

What invalidates evidence. A change to the mask type, the builder, the
raster's masked paths, the post-pass or the worker message fields
invalidates the affected observations. The bench records are valid only for
the tree they name, so any later change to the decode or render paths needs
a new run. The More snapshot is invalidated by any row text change.

Performance. The mask build is once per held frame and once per remote
decode, never per draw, and the draw's cost when no mask exists is one
probe over the parsed object. The registered viewer subjects are
re-measured before and after per AC19 because the decode and render paths
both change. No new timing axis is registered. If a mask polygon cost ever
needs a number, the subject row is registered first and measured on an
idle host, per `tools/bench/subjects.json`'s own rule.

Semantic RED and GREEN. Each fixture is written before its code and
observed failing for the named reason, then passing after the repair, then
killed by one constant mutation. The records name the source identities at
each step.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only, and only for the remote route's two
  mask exports after F-202. No other crate gains an edge.
- Pixels across the boundary: no. The mask crosses decode-to-render inside
  the worker pair, the same leg the section 24 frame already rides, and no
  mask byte or bit reaches the main thread.
- Render-loop allocation: none. The mask is built at decode or stage time,
  pre-sized to its pixel count, and the draw paths allocate nothing new.
  The preview post-pass writes into the existing grey buffer, and
  `set_mask`'s clone happens at accept time, outside any draw.
- unsafe: none. The two permitted files are untouched.
- Tier A (WebGPU): the CPU raster draws the mask, identical answer, no
  device opened by this story's local route, the remote route's existing
  no-device contract kept.
- Tier B (WebGL2): the CPU raster, identical answer.
- Tier C (CPU): the CPU raster and the native preview, identical answer.
  There is no CPU-specific second arithmetic and no counterfeit fallback.

All three rows required and answered with the same route. The refusal paths
are tier-independent.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1, AC2, AC5, AC9, AC10 and AC11's builder rows, hand packed bits citing PS3.3 C.9.2, C.7.6.11 and C.7.6.15, written before the code and mutation killed | `crates/ocelli-dicom/tests/overlay.rs` |
| fixture | AC3, AC4, AC6, AC7, AC8, AC21 through the whole mask path, including the invert, colour and CIELab rows | `crates/ocelli-render/tests/mask.rs` and `crates/ocelli-pixel/tests/mask.rs` |
| property | The wire codec round-trips every field for masks of zero, one and several planes, and `display_value` agrees with the reader's `hides` and `bit` on the same pixels | `crates/ocelli-pixel/tests/mask.rs` |
| unit | The refusal and keep rows: a bad wire form including the `Flags` refusal, a wrong pixel count, the absent presentation value, the charged bytes, the request flag default and the probe's three shapes | `crates/ocelli-pixel/src/mask.rs`, `crates/ocelli-dicom/tests/overlay.rs`, `examples/folder-viewer/src/preview.rs`, `crates/ocelli-wasm/src/session.rs` |
| behavioural browser contract | AC1 to AC5, AC7 to AC11, AC13, AC16, AC23 and AC24 through the real page, the real viewer binary and real canvas bytes read through a scratch canvas, and the notice text | `examples/folder-viewer/tests/browser/overlays.mjs` |
| differential | AC12, AC14, AC15 and AC22's remote palette row, the two routes agree, the resident hit restores the mask, the refused accept leaves the new frame unmasked and the palette frame draws the mask value | `examples/folder-viewer/tests/remote_route.rs` and `worker.mjs`, after F-202 |
| guard and gate | AC17, AC20, the existing suites, the deviations check and the bindgen and unsafe gates | `bin/ocelli.sh`, `scripts/deviation_check.py` |

`fixture` is mandatory for the mask arithmetic and is present, with the
DICOM section each hand-computed value cites. The fixtures derive from the
transcribed sections, never from reading the implementation.

## Parity surface covered

None. `docs/hld/B-parity-surface.md`'s rows are viewport types, tool
classes, blend modes, VOI LUT functions, transfer syntaxes, segmentation
representations, core events and adapters, read this session. This story
establishes no new row and closes none. It names a divergence from the
reference instead of a parity claim, per D-14, and F-262 owns the
inventory.

## Deviations

None. The mask is display-space presentation drawing that no HLD section
forbids and no HLD section names, the mask's worker-to-worker leg rides the
transfer F-202's approved D-34 already records, and no tolerance, gate or
budget changes. `scripts/deviation_check.py` passes unchanged and prints 35
declared rows this session. The register ends at D-35 on this base and
gains no row.

## LLD impact

`docs/lld/overlays.md`, the "does not draw" sentence at line 6 and the
"Example viewer" section at line 44 move to the delivered answer, with the
mask's public surface, the wire form, the two routes and the D5 repair's
rule that a top-level overlay on a multi-frame image applies to every
frame. The F-IDs line gains F-247.

`docs/lld/pixel-pipeline.md`, the mask's place after the chain, the
P-value scale through `display_index`, and the decision function.

`docs/lld/feature-availability.md`, the overlay and shutter row moves from
reader-only to drawn on all three tiers, with the divergence named.

`docs/lld/build-targets.md`, the new browser suite registration and the
decode export list's two names.

`docs/lld/public-api.md`, the new `ocelli-pixel` and `ocelli-dicom` exports
and the note that `@ocelli/core` gains nothing.

`docs/lld/README.md`, the index entries.

## User-facing documentation impact

`README.md`, the example viewer section gains one sentence that the viewer
draws DICOM overlay planes and display shutters with a toggle, and the
pointer readout paragraph near line 624 gains the sentence that a
shuttered pixel still reports its image value. The boundary demo's overlay
panel paragraph at `README.md:200` stays as it is.

`examples/folder-viewer/src/use.html`, the Use book. The LUT chain section
gains the sentence that the overlay and shutter mask applies after the
chain and is not inverted, and the crate table's `ocelli-dicom` row names
the drawing. The Use book also notes that an `R` plane is a region bitmap
drawn filled, per the closed OQ2.

`examples/folder-viewer/src/more.html`, the F-247 row at line 159 moves to
the delivered state and names the divergence from cornerstone3D 5.8.2, and
the section at lines 244 to 275 replaces "Not yet in the viewer" with the
drawn workflow, the toggle, the absent-value notice, the R-plane sentence
and the tier rows, keeping the reader example. This is where the viewer's
control documentation lives, which corrects round 1's pointer to a
"toolbar and controls section" in the Use book, a section that file does
not have.

The inline script and style hashes of all three pages are re-derived
automatically by `csp.rs` and are never written by hand.

## Open questions

None are open. The four round-1 questions are closed by the lead's
rulings, recorded under "Lead amendment after design round 1" and landed in
the decisions and rows they name: the CIELab colour value is implemented
with its fixtures (OQ1, D6, AC8), one toggle draws `G` and `R` alike with
the Use book's R-plane sentence (OQ2), the linear edge substitutes the
masked texels' display values before the blend with AC21's hand-computed
row (OQ3, S2), and the session keeps the mask and the enable flag behind
one export with a flag-only toggle path (OQ4, S7, D8). Independent design
confirmation is recorded in F-247-design-codex-pass-3.md. The local-route
wording now names the controlling finish_preview path for both channels.

## Carried to S49, 2026-11-23

The operator closed S48 with the ready set and carried F-247's remote half.
The local half is integrated. AC12, AC14, AC15, AC19 and AC24, the remote
rows, are open and wait on F-202's remote route. Until they land every remote
frame states that its shutter or overlay is not applied. Video frames carry no
shutter or overlay mask, which this plan does not yet name.

## Lead rulings after the remote half's review pass 1, 2026-11-25

- **The video module stays inside its budget.** The remote mask path is kept
  out of the video build, because no video worker reaches it and this plan
  already says video frames carry no shutter or overlay mask: the
  `accept_presentation_mask` export and the resident-show mask restore are
  `#[cfg(not(feature = "video-worker"))]`, and the video build clears the
  displayed mask on a resident show. No budget moves.
- **The facts record's reserved word carries a closed notice code.** The
  76-byte record may not grow and its reserved word was zero under F-202, so
  this plan's "overlay bit count and shutter state" travels as one closed code
  of the shutter-state notice the page's sentences consume, each outcome its
  own code. This replaces F-202's reserved-is-zero rule for that word, and
  F-202's record table is amended to name it.
- **The remote notice is written to the remote cell's corner.** `#remote-state`
  is the DICOMweb panel's progress line, so the per-frame, self-clearing corner
  the local route already uses carries the remote notice. Every sentence of this
  plan that names `#remote-state` for the mask notice reads as the remote
  cell's corner.
- **AC15's browser retry.** The browser case retries with a fresh decode of
  the refused frame and observes that retry's settled draw. The same-frame
  retry on the session is pinned by the Rust test.
- **One mask builder and one held copy.** The route glue that builds a frame's
  mask exists once, shared by the local and remote routes, and an accepted
  mask is held once and shared by reference, with the cache charging that one
  holding.

## Video re-baseline after integration, 2026-11-27

The integrated tip's video module built at 3,092,466 bytes, 1,504 over its
ceiling, with no source cause: a names-kept twiggy diff between ac7cf5fb and
the tip shows zero changed rows, and the same commit e932dbf8 rebuilt on
2026-11-27 measures 2,021 bytes larger than when first measured. The
operator approved one `--accept-video` re-baseline at 3,092,466 on
2026-11-27, recorded with that cause in `ci/wasm-video-size.json`. The
mechanism of the host drift is F-290. F-247's integration floor run had
reported the wasm gate green, so that run measured a video build older than
the integrated source, and the integration checklist now rebuilds all four
modules before the size check.
