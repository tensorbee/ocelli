# Overlays

**F-IDs that contributed:** F-193, F-247
**Last updated:** 2026-12-02

`read_overlays` reads top-level overlay groups and the display shutter for one frame. It does not decode Pixel Data. Since F-247 the viewer draws what it reads: the frame's display mask is built beside the reader, applied after the whole LUT chain, and never inverted by the user's invert toggle.

## Public boundary

```rust
pub fn read_overlays(parsed: &ParsedDicom, frame: u32) -> Result<OverlaySet, OverlayError>
pub fn has_presentation_mask(parsed: &ParsedDicom, frame: u32) -> bool
pub fn presentation_mask(
    set: &OverlaySet,
    overlay_display: MaskDisplay,
    colour_frame: bool,
) -> Result<PresentationMask, MaskError>
```

`OverlayPlane::bit` takes a 1-based image row and column. The origin shift is image equals overlay plus origin minus 1. A coordinate outside the image is clear. A set bit that lands outside the image stays in the plane and increments `outside_count`.

`Shutter::hides` is true when any shape hides the pixel. Rectangular edges are inclusive. A circle includes a pixel whose squared distance equals the squared radius. A polygon includes its boundary. Shapes combine by intersection of their openings.

`OverlaySet` also reports the image rows and columns from `(0028,0010)` and `(0028,0011)`, the Shutter Presentation Value `(0018,1622)` and the raw Shutter Presentation Color CIELab Value `(0018,1624)`, read as US VM 3 and refused as `Shutter` otherwise.

`has_presentation_mask` is the presence probe. It reads the parsed object directly with no metadata copy, and covers the even overlay groups carrying `(60xx,0010)`, the presence of `(0018,1600)`, and an overlay-group element inside the requested frame's item of `(5200,9230)`. A frame that names none of the three has nothing to draw and nothing to refuse, and no metadata copy runs.

## The mask

`PresentationMask` lives in `ocelli-pixel` beside the chain, because both `ocelli-dicom` and `ocelli-render` depend on it. It carries the packed overlay bits, the packed shutter bits, the overlay display value and the shutter display value. `display_value(pixel)` is the one decision: the shutter value wins over the overlay value, because C.7.6.11's combination rule shows the least image. `hit(pixel)` is the same decision as a tag, `MaskHit::Shutter` or `MaskHit::Overlay`, so a consumer that resolved its display bytes once never re-derives the precedence from the value the decision returned. Values are raw. `MaskDisplay::PValue` carries a raw `(0018,1622)` P-Value and `MaskDisplay::LinearRgb` the linear sRGB channels of the C.10.7.1.1 decode of `(0018,1624)`, computed once per builder call beside the landed D50 matrix. No crate below the rendering consumers quantizes a mask value for the screen.

The wire form is little endian, 44 header bytes: `u32` columns, rows and flags, then two fixed 16-byte display slots, each a kind byte, a reserved zero byte, a raw `u16` and three `f32` channels. The packed overlay bits and the packed shutter bits follow, each `ceil(pixels / 8)` when present. An absent shutter display sends no shutter bits at all, and on the remote route, after F-202, the notice rides the facts object. The wire never reaches the main thread.

The builder resolves the shutter display once: on a monochrome frame `(0018,1622)` alone, on a colour frame `(0018,1624)` when present, otherwise `(0018,1622)` raw, otherwise `None`, C.7.6.11's undefined case, which hides nothing and still lets an overlay draw. The overlay display is the viewer's chosen maximum, `255`, a policy C.9.2's retired display note leaves undefined outside a presentation state.

## Groups

Even groups from `6000` through `601E` are walked. A group with no rows attribute is skipped. A later group is still read. A present rows attribute with a missing required sibling is an error. A refusal returns no planes.

Number of Frames in Overlay absent means one frame. Image Frame Origin absent means 1. Origin 0 is an error. The selected plane is the requested frame plus 1 minus the origin. A later image frame with no covering overlay contributes nothing. A frame index at or past the declared frame count is `FrameOutOfRange`.

When Number of Frames in Overlay and Image Frame Origin are both absent, the overlay is not a Multi-frame Overlay and C.9.2.1.4 applies it to all frames in the image: the plane answers on every frame with plane index 0 and a one-plane bit total. When either attribute is present, the defaults and the arithmetic above stand.

A 1-bit overlay is packed low bit first and its bit position must be 0. Overlay Data may be OB or OW. OW words are expanded little-endian into the same packed bits. A 16-bit overlay is accepted only when Overlay Bits Allocated is 16, the bit position is 0 through 15, and Overlay Data is OW. The bit is taken from those words. Pixel Data is not read when Overlay Data is absent. Bits allocated 8 is an error.

## Per-frame groups

If the requested frame's item in `(5200,9230)` contains a tag whose group is even and in `6000` through `601E`, the read returns `FrameOverlayUnsupported`. Nested items count. The probe sees the same shape and calls the read, so the refusal names itself instead of the frame drawing silently unmasked.

## Shutters

Shutter Shape may name rectangular, circular, polygonal and bitmap shapes. Rectangular edges are `(0018,1602)`, `(0018,1604)`, `(0018,1606)` and `(0018,1608)`.

Circle centre is `(0018,1610)` with two integer components, row then column. The radius is `(0018,1612)`. Polygon vertices are `(0018,1620)`, pairs of row then column. The design text named `(0018,1614)` as a third circle attribute. PS3.6 does not define that tag for this module, so the reader does not look for it.

A polygon with fewer than three vertices, an odd component count, a zero-length edge, or a crossing of non-adjacent edges is refused. A zero-length edge is refused even when every pair of edges is adjacent. Adjacent edges that only share a vertex are not a crossing. Adjacent edges that overlap along the same line are refused.

A bitmap shutter uses Shutter Overlay Group `(0018,1623)`. The group must be even and in `6000` through `601E`. The overlay type is G, the bits are packed, the origin is `1\1`, and the rows and columns match the image. Value 1 means the shutter applies. That group is removed from the graphic list.

Shutter Presentation Value absent or empty stays absent. A present value of 0 stays present. The value lives on `OverlaySet` and is not invented.

## Example viewer

The viewer draws the mask behind one toolbar toggle, `Overlays and shutter`, on by default. On the local route the mask is built once at decode, carried on the held frame, and applied as a post-pass on the drawn bytes at source extent, after the chain and the inversion, so it follows every zoom, pan, rotate, flip and device pixel ratio the page applies. The reply names the outcome in `X-Ocelli-Overlay-Bits` and `X-Ocelli-Shutter`, whose value is `applied`, `absent-value`, `none` or `refused-<token>`. The bottom-right corner names the absent presentation value or the reader refusal, and never appears when nothing is wrong. The toggle joins the page's grey cache key, so a toggled redraw cannot serve the other state's reply.

The remote route draws the frame's presentation mask too, through the same decision the local route calls: the decode route builds it from the kept parse beside the frame and transfers the wire, the render session accepts it beside the frame commit, and the CPU raster substitutes it after the colormap, under every zoom, pan, rotate, flip and device pixel ratio the page applies. What the page reads is only the frame's plain presentation notice token on the relayed facts, the same vocabulary the local route's reply header carries, and never a mask byte. Each outcome names itself: a reader refusal or the session's refused wire names its token, a shutter with no resolvable display value names the absent value, a stale accept names `stale-mask`, a length mismatch names `wrong-length`, and a frame with nothing wrong shows no notice. A remote waveform declares no image frame, so no shutter or overlay applies to it and its corner stays empty.

`POST /overlay` accepts the token `synthetic` or one Part 10 object. The query `frame` selects the frame and defaults to 0. The synthetic object is 4 by 4. Image `(1, 1)` is set on the graphic overlay and hidden by the rectangular shutter. The presentation is null. The mask is sixteen graphic bits and the first is 1. The page says the neutral value is absent. It does not print 0 for a missing attribute. The mask is printed as digits. The design text says the preview uses the presentation value when it is present. The page prints that value as its own sentence and does not paint it into the mask digits. A chosen file is posted and discarded.

Tiers A, B and C draw the mask through the same CPU raster and the same preview post-pass, so the answer is identical on all three. cornerstone3D 5.8.2 parses the overlay plane module as metadata and draws neither overlays nor shutters, which is a named divergence and not a parity claim.
