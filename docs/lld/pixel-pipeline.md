# Pixel pipeline

**Area**: `crates/ocelli-pixel`
**Normative source**: `docs/hld/13-core-types.md` sections 16 and 16.1,
`docs/hld/15-lut-chain.md` sections 18 through 18.3, DICOM PS3.3 C.7.6.2,
C.7.6.3, C.7.9 and C.11
**F-IDs that contributed:** F-018, F-029, F-030, F-041, F-044, F-046, F-216, F-229, F-239, F-240, F-227, F-271, F-279, F-247, F-241, F-277, F-300, F-303, F-314, F-325, F-145, F-146
**Last updated:** 2026-12-26

Living current-state document. It describes what the code does today.

## Ownership

`ocelli-pixel` owns all interpretation between decoded DICOM sample containers
and display values. No decoder interprets Bits Stored or signedness.

**No shader re-makes a LUT DECISION, and one shader does evaluate the window
formulas.** That sentence read "no shader reimplements modality or VOI
arithmetic" until F-041, which made it false: `crates/ocelli-render/shaders/voi.wgsl`
evaluated stage 1, all three window functions and stage 3, because HLD section
18.4's uniform hands a shader `slope`, `intercept`, `center`, `width` and
`fn_kind`, and a shader given those has to evaluate something. F-235 moved
stage 1's evaluation back out of the shader: `voi.wgsl` now reads stage 1's
RESULTS, from a folded modality table the graph fills with this crate's own
`modality` outputs or from bytes a CPU pre-apply staged, and the shader reads
neither of the uniform's `slope` and `intercept`. The
window functions and stage 3 are still evaluated there, from `center`,
`width` and `fn_kind`.

What exists once is every decision. The shader receives a resolved `invert`
flag and no Photometric Interpretation, one selected window pair and no
multiplicity, rescale values and no sequence, and a width this crate already
validated. It cannot re-decide any of them, which is a property of what the
uniform does not carry. `VoiParams::from_chain` refuses outright when a LUT
Sequence makes the uniform inexpressible, rather than substituting values the
sequence overrode.

The stages are:

```text
decoded container bytes -> Stored -> Modality -> Display -> Display
```

All four of PS3.3 C.11's stages are implemented. Stage 4 is **not** a fourth arm
on the chain above, and deviation **D-23** records why: no arm of it takes a
`Display` input. Palette colour maps the **stored** value through the palette
descriptors, per C.7.6.3.1.5's "the first stored pixel value mapped", and the
`RGB` and every `YBR_*` route map decoded samples that never entered the chain
at all. ICC, which HLD section 18's table names beside palette, is implemented
for the matrix and tone-curve subset and the RGB lookup profiles described
below. The unmanaged cases are recorded under deviation **D-30**.

```text
decoded container bytes -> Stored -> Modality -> Display -> Display    stages 1 to 3
decoded container bytes -> Stored ------------------------> Rgb        stage 4
```

**Stage 3 and stage 4 partition the photometric interpretations exactly.**
`PresentationTransform::new` refuses every colour space with
`PresentationLutNotApplicable`, and `ColorTransform::resolve` refuses both
monochrome ones with `ColorTransformNotApplicable`. A frame therefore reaches
exactly one of the two, never both and never neither, and that is asserted from
both sides rather than left as a reading of the two match statements.

The crate is `no_std`. It uses `alloc` only while a LUT descriptor takes
ownership of setup-time data and constructs its input keys. Scalar mapping,
slice mapping, stored-value extraction and transform application allocate
nothing. Slice mapping and stored-value extraction write into storage supplied
by the caller and reject a length mismatch before the first write.

`LutChain::stored_sample_table` builds one display value for every integer
stored sample a `StoredBits` width of at most 16 allows. Each entry is
`LutChain::apply` of that bit pattern, so the table adds no arithmetic.
`StoredSampleTable::map_containers` selects the caller's already quantised
byte for each container. `StoredBits::meaningful_bits` and
`StoredBits::stored_sample` are the PS3.3 C.7.6.3 mask and signed reading
that the table and the per-sample path already used. Bits Stored above 16
returns no table. F-216 uses the table so a window change does not walk
`display_index` once per pixel.

## Image-plane evidence

Four validated types keep equal-shaped DICOM attributes distinct:

| Type | Validation |
|------|------------|
| `ImagePositionPatient` | Three finite LPS-mm components |
| `ImageOrientationPatient` | Two finite, unit-length and mutually orthogonal direction vectors within a dimensionless `2e-6` input tolerance |
| `PixelSpacing` | Finite nonnegative row and column spacing with named accessors |
| `ImageDimensions` | Nonzero Rows and Columns |

`ImagePlane::index_to_world` implements DICOM PS3.3 C.7.6.2.1.1. Transform
column one is the row direction vector multiplied by column spacing. Transform
column two is the column direction vector multiplied by row spacing. The
translation is Image Position Patient, which is the centre of index
`(0, 0, 0)`.

Image Orientation Patient values are dimensionless direction cosines. If each
component is rounded to six decimal places, its error is at most `0.5e-6`.
Cauchy-Schwarz bounds the accumulated dot error below
`2 * sqrt(3) * 0.5e-6 + 3 * (0.5e-6)^2`, about `1.733e-6`. The constructor's
`2e-6` input tolerance is a conservative bound for both unit-length error and
the absolute row-column dot product. Accepted vectors are normalised, then the
column vector is orthogonalised against the row vector before storage.
Accepted rounding noise therefore cannot survive as scale or shear in the
transform.

DICOM PS3.3 section 10.7.1.3 permits a zero spacing value only for its
corresponding singleton image dimension. `PixelSpacing` admits zero
provisionally because it has no dimensions. Fallible `ImagePlane::new` permits
zero row spacing only when Rows is one and zero column spacing only when
Columns is one. Negative and non-finite spacing is always refused. Spacing and
dimensions are private fields so construction and later mutation cannot bypass
the contextual invariant.

The third matrix column is the normalised cross product of the two direction
vectors. DICOM's image-plane equation has no slice step, but the nonzero normal
makes the four-by-four transform invertible without changing any point whose
slice index is zero. A later volume builder remains responsible for replacing
that unit normal with measured inter-slice geometry.

A legal zero spacing belongs to a singleton axis whose only valid index is
zero. The transform uses a unit vector on that otherwise unused axis. This
does not move any valid voxel centre and keeps the transform invertible for
typed coordinate conversion.

The fixture uses row spacing `2.0` and column spacing `0.5`. This is deliberate.
A square-pixel fixture cannot observe a spacing-index swap.

## Stored values

`SampleLayout` validates the relationship between Samples per Pixel,
Photometric Interpretation and Planar Configuration. Monochrome and palette
layouts require one sample and no Planar Configuration. RGB and YBR evidence
require three samples and an explicit planar layout.

`StoredBits` accepts only 8, 16 and 32-bit containers. Bits Stored must be
nonzero and no wider than the container. High Bit must equal Bits Stored minus
one, which is the current PS3.3 C.7.6.3.3 rule. The legacy left-aligned corpus
case remains interoperability evidence and is not an accepted descriptor.

`StoredPixelDescription::unpack` reads little-endian or big-endian containers,
shifts to the High Bit alignment, masks Bits Stored and sign-extends from
`BitsStored - 1`. The destination is `Stored`, whose HLD-defined representation
is `f32`. Every integer through 24 significant bits is exact. Wider 32-bit
integers round to the nearest representable `f32`, which follows the chosen
value-space type rather than an extra conversion policy.

The unpacker operates on decoded sample containers. A codec that expands
subsampled colour or converts YCbCr to RGB must describe its actual output
layout before this stage. It must not pass an on-wire subsampled byte count as
three expanded samples per pixel.

**`sample_count` is sized from `SampleLayout::stored_samples_per_pixel`, not
from Samples per Pixel**, and the two differ for 4:2:2. PS3.3 C.7.6.3.1.2
subsamples the chroma two to one horizontally and stores each pair of pixels as
`Y1 Y2 Cb Cr`, so a frame is `Rows * Columns * 2` and not `* 3`. Samples per
Pixel stays 3, because that is what the data set carries and what
`SampleLayout::new` validated. Before F-030 the count was three per pixel, so
the `synthetic/us_ybr_full_422.dcm` corpus row could not be unpacked at all:
`unpack` demanded three bytes per pixel from a source holding two, and nothing
observed it. An odd `Columns` with a 4:2:2 interpretation is refused with
`SubsampledChromaAlignment`, before any length arithmetic, because half a
chroma group cannot be stored. `ColorTransform::map_into` applies the same
refusal to the column count it is given. An even pixel count with odd columns
still pairs the last pixel of one row with the first pixel of the next.

## Modality stage

`ModalityTransform::new` selects a `LutDescriptor` immediately when one is
present. Rescale Slope and Rescale Intercept are ignored in that case. Without
a LUT, both finite rescale values are required and the mapping is exactly:

```text
Modality(stored * slope + intercept)
```

A LUT Descriptor validates an 8 or 16-bit entry size, the DICOM zero-means-
65,536 entry count, finite data and a first mapped input in the signed or
unsigned 16-bit range. Each LUT Data value must be an unsigned integer no
greater than 255 for an 8-bit descriptor or 65,535 for a 16-bit descriptor.
Negative, fractional and overflowing values are refused. Lookup clamps below
the first mapped input and above the last entry. Descriptor construction owns
its data. Lookup borrows it.

### No Modality LUT Sequence for XA and XRF, F-314

`ocelli-dicom` never hands this stage a Modality LUT Sequence for X-Ray
Angiographic (`1.2.840.10008.5.1.4.1.1.12.1`), X-Ray Radiofluoroscopic
(`1.2.840.10008.5.1.4.1.1.12.2`), Enhanced XA (`1.2.840.10008.5.1.4.1.1.12.1.1`)
or Enhanced XRF (`1.2.840.10008.5.1.4.1.1.12.2.1`) Image Storage, read from the
top-level SOP Class UID (0008,0016). Stage 1 is then the declared rescale, or
the identity when neither Rescale Slope nor Rescale Intercept is present,
PS3.3 C.11.1. PS3.3 A.14.3, Table A.14-1, requires the XA Modality LUT module
only for Pixel Intensity Relationship LOG, and C.8.7.1.1.2 says that table maps
the stored values back to values proportional to X-ray beam intensity, so the
stored values are the display ones. Enhanced XA, Table A.47-2, has no Pixel
Value Transformation functional group, and C.7.6.16.2.13.1 keeps its Pixel
Intensity Relationship LUT out of the display pipeline. cornerstone3D 5.8.2
skips the sequence for the first and last classes only, so the other two are
deviation D-39.

The skip lives in one resolver, `modality_lut_element` in
`crates/ocelli-dicom/src/frame_open.rs`, and every reader of the sequence goes
through it: `modality_lut_item` for `open_frame` and `frame_modality_lut`,
`frame_lut_tables` for the remote decode route's staged tables, the VOI LUT
Descriptor's signedness, which reads the VOI input as the pixels' own
signedness once no table applies, PS3.3 C.11.2.1.1, and
`frame_has_modality_lut_sequence` for the folder viewer's preview and the
volume route's Modality LUT refusal. A skipped
sequence is not read, so a malformed one on these classes no longer refuses
the frame. The fixtures are `crates/ocelli-dicom/tests/xa_modality_lut.rs` and
the F-314 cases in `crates/ocelli-wasm/tests/remote_independent.rs`.

## VOI stage

`VoiTransform::new` gives a VOI LUT Sequence precedence over all window
evidence. Without a sequence, Window Center and Window Width must have equal,
nonzero multiplicity and the selected index must exist. `LINEAR` requires
width at least one. `LINEAR_EXACT` and `SIGMOID` require positive width.

The implementation transcribes DICOM PS3.3 C.11.2.1:

- `LINEAR` uses `c - 0.5` and `w - 1`
- `LINEAR_EXACT` uses `c` and `w` directly
- both linear functions use `x <= lower` and `x > upper`
- `SIGMOID` uses exponent `-4 * (x - c) / w`

Deviation D-13 is applied to the HLD section 18.3 fixture.
`LINEAR_EXACT(-160)` at centre 40 and width 400 is `0.000`, not `1.594`.
The formula and boundary comparison both produce zero.

`VoiTransform::output_range` reports the stage's declared output range, which
the presentation stage needs. A window reports the `[ymin, ymax]` it was
validated with. A VOI LUT Sequence reports DICOM PS3.3 C.11.2.1.1's
`0 ..= 2^bits - 1`, taken from the descriptor's third value rather than from the
largest entry present. `LutDescriptor` retains that bound from construction, so
the entry-size-to-range mapping exists once, inside the validation that refuses
every other entry size.

Window presets are not a stage and they do not live in this crate.
`Presentation::apply_preset` and `Presentation::set_window` in
`ocelli-viewport` call `VoiTransform::new` and keep the output range the chain
already has. They add no formula.

### The automatic window

DICOM says nothing about a window for a frame that stores none, and
`open_frame` still invents nothing: `WindowInput::Absent` means the caller
chooses. `crates/ocelli-pixel/src/auto_window.rs` is the one implementation of
that choice, F-227, from the operator's answers of 2026-11-05.

- `series_sample(m)` picks `k = min(m, 16)` images at `i * (m - 1) / (k - 1)`
  in integer division, first and last included. `m = 0` is refused.
- `AutoWindowPool::new(k)` declares the frame count, and each frame's sample
  budget is `2^20 / k`, so the pool never holds more than 2^20 values. A frame
  of `n` samples is read at every `n.div_ceil(budget)`-th sample from index 0.
  The stride depends on the size and the count only, never on content.
- `add_frame` applies that frame's own `ModalityTransform`, PS3.3 C.11.1,
  because a PT series carries a Rescale Slope per image. Stored zero and that
  frame's padding range, PS3.3 C.7.5.1.1.2, are left out as stored-space
  predicates before the rescale, so a CT with intercept -1024 leaves out air
  outside the field of view and keeps water. A refused frame leaves the pool
  as it was, so a caller skips it and continues.
- `finish` takes the nearest ranks `ceil(n / 100)` and `ceil(99 n / 100)` of
  the pooled values, with no interpolation, and returns a `LINEAR_EXACT`
  window, PS3.3 C.11.2.1.3.2. The window is accepted only when the transform
  that draws it maps the 1st percentile to the output minimum and the 99th to
  the maximum, with each moved 16 f32 units toward the other. A narrowing
  search finds that width and refuses with `UnverifiableWindow` when none
  passes.
- `AutoWindowBasis` names the three outcomes. `Percentile` is the ordinary
  case. `Constant` takes percentiles fewer than three f32 units apart, draws
  them within half a grey of the middle, grey 127 or 128, and refuses beyond
  the measured magnitudes recorded on `finish`. `Background` is a pool of
  left-out values only and draws its largest at the output minimum, which
  is black on MONOCHROME2 and white on MONOCHROME1, whose presentation stage
  inverts, PS3.3 C.7.6.3.1.2.
- `auto_window` is a pool of one over unpacked samples. The per-image window
  the folder viewer computes is the frame route, `auto_window_frame`, F-277:
  the same pool of one, reserved once at 2^20 values, whose stride
  `count.div_ceil(2^20)` reads the stored samples straight from the decoded
  bytes, PS3.3 C.7.6.3, so nothing proportional to the frame is ever
  materialised for the window. At or under the cap the stride is one and
  every sample is read, and above it the frame route and `auto_window` read
  the samples at indices 0, stride, 2 x stride, so the window's values are
  `auto_window`'s bit for bit on every frame size. A source that is not the
  one described frame refuses with `AutoWindowError::FrameRead`.
  `auto_window` first tries `auto_window_histogram`, F-325: when every sampled
  stored value is an exact integer in -65,536 through 65,535, a bounded
  histogram counts the stored values, runs the modality stage once per distinct
  value and reads the ranks from the sorted distinct values. Every buffer is
  bounded by the histogram's own size, and a frame over the sample cap is
  strided exactly as the pool strides it. Its window is the pool's answer bit
  for bit. Any other frame falls back to the pool's own path.

The folder viewer is the one caller of `auto_window_frame` today. The remote
decode route computes its per-image automatic window with `auto_window` over
the stored scratch the decode worker holds for the frame's unpacked samples.
The folder viewer sends the series' images in
the page's order to `POST /series-window`, pools the sampled ones that store no
window and no VOI LUT Sequence, skips the rest without replacing them, and
returns the centre and width as `f32` `Display` text that the page sends back
unchanged. Each line carries the id the page already holds, or `-` for a file
the page cannot offer, such as one F-224 marked changed, which is skipped when
sampled. Every sampled id is checked before any is decoded, and a 410 names
every one that is gone, so after a restart or F-216's eviction the page posts
exactly those files again and asks once more, for as long as each round names
an id it has not posted. Each sampled image is then read where the cache holds
it, or decoded from its held bytes with a buffer that never evicts, and
unpacked and folded into the pool in one decode job, under its permit. The
frame is unpacked into the permit's own scratch, which the permit keeps for
its next job inside F-216's permit term, as `GET /held` `workspace` reports.
The decoded samples exist only inside the job, which parks them on the free
list, inside `OCELLI_CACHE_MIB`, when cached and free bytes fit the budget,
and frees them otherwise. The decoded frame is not stored, so a sampled image
the page then shows is decoded again.

The pool moves into each job and back. It reserves at most 2^20 `f32` values,
4 MiB, when it is built, and keeps at most `2^20 / K` of them from each of
`K` sampled images, whatever the frame size. Measured on two 20-file series
of 1024 by 1024, one image kept between 209,712 and 209,716 bytes, under the
262,144 the bound gives at `K = 16`. At most `P` rounds run at once, `P`
F-216's permit count, and a round beyond them waits rather than being
refused. The pools are therefore the series rounds' half of F-216's widened
named term `2 * P * 4 MiB`, outside `OCELLI_CACHE_MIB`, the per-image decodes'
own pools the other half. Four rounds asked for at once over four such series
held 8,388,608 bytes of pool at once, which is the series rounds' half of the
widened term at `P = 2`, and left
the cache's `used`, `files` and `frames` unchanged and `inflight` 0. When the
sampled files cannot all be held at once the rounds stop and each image keeps
its own window. An image with any window of its own always draws it. The
oracle injects its own declared default window through `render-params.json`
and the reference sidecar, so this policy changes no LUT chain verdict, and
cornerstone3D 5.8.2's per-image minimum and maximum is not a parity target.

### The range window, F-300

`range_window` forms a stage 2 window for a pair-less monochrome frame from
its post-modality minimum and maximum, the values `ModalityTransform::apply`
writes, PS3.3 C.11.1, never the rescaled stored extremes, which swap under a
negative slope and ignore a Modality LUT Sequence. Its centre is the midpoint
and its width starts at `max - min`, drawn LINEAR_EXACT, PS3.3
C.11.2.1.3.2. The window is checked in `f32` to draw the minimum at exactly
0 and the maximum at exactly 255, and when rounding would draw an extreme
just inside either, the width is narrowed with the centre kept until both
draw exactly. An empty frame refuses `Empty`, a non-finite value
`NonFinite`, and `Constant` covers an all-equal frame, one whose maximum is
the next `f32` above its minimum, and a search that finds no width. The browser decode route records it as
`window_source` 3 when a pair-less frame's automatic window refuses, and for
every pair-less monochrome frame the PET rule does not window once
`set_window_rules` selects the range rule. A frame with a VOI LUT Sequence
item records `window_source` 5 and no window, whatever pair stands beside
it. The render boundary scales a VOI LUT's output to bytes once, in
`ocelli-render`'s `colour.rs`, by the item's declared range,
`round(v * 255 / (2^bits - 1))`, PS3.3 C.11.2.1.1, so a 16-bit item's 1024
draws 4 rather than the incumbent's shifted 64 in a table whose largest
entry is 4095. `LutChain` itself is not
normalised, because the GPU path and the local route read it too.

### The PET percentile window, F-303

`ocelli_pixel::positive_percentile_window` is the migration target's own PET
rule, `dicom-tools` `frontend/src/viewer/cornerstone.ts` `petWindow`, and
DICOM does not define it. It sits beside the automatic window and differs
from it in four ways. It reads indices 0, step, 2 x step with
`step = max(1, floor(len / sample_target))`, so a frame of fewer than twice
the target is read whole and no frame is read at more than twice the target,
400,000 samples at the incumbent's 200,000. It keeps only finite values
above zero after stage 1, PS3.3 C.11.1, where the automatic window leaves
out stored zero and the padding range before the rescale. It takes one rank,
`min(n - 1, floor(n * upper))` with the product one binary64
multiplication, not two nearest ranks. And its window is `0` to that value,
width the value and centre half of it, with no verification search.
`PercentileRule::new` refuses an `upper` outside `(0, 1]`, NaN included, and
a `sample_target` or `min_count` of 0. `INCUMBENT_PET_RULE` is 0.995,
200,000 and 10. Fewer than `min_count` kept values refuse with `TooFew`. The
kept values go into a caller scratch sized by `percentile_scratch_len`, which
is never grown, and a short scratch refuses with `Scratch`.

The decode route applies it only to a monochrome frame whose Modality
(0008,0060) is `PT`, compared ASCII case-insensitively after its spaces are
trimmed, and only while the PET rule of `set_window_rules` is on. It ranks
the frame's stored values through the frame's stage 1 transform, the values
the route writes as samples. It wins over the frame's window pair and
records `window_source` 4, LINEAR_EXACT, PS3.3 C.11.2.1.3.2. A frame with a
VOI LUT Sequence item keeps the item, as cornerstone-core 2.6.1's LUT
generator draws a VOI LUT over any window in the incumbent. A refusal falls
through to F-300's order: the frame's pair, then the default rule's window.
A pair whose VOI LUT Function cannot be read, an unrecognised value among
them, PS3.3 C.11.2.1.3, is refused `attribute` before the percentile is
consulted, with the rule on or off, so the pixels never decide whether a
malformed attribute is refused.
The route reserves the scratch when a PT instance is staged under the rule or
the rule is set over a staged PT instance, so no decode allocates it.

The decode route ranks stage 1's own samples through
`positive_percentile_window_samples` beside the frame route, F-325. It passes
the `4 * stored_count` bytes of stage 1's buffer, one little-endian `f32` per
stored sample, and refuses a buffer of any other length, so a longer buffer is
not truncated. The stride is derived from the slot count the route was given,
`rule.step(slots.len())`, which is the frame route's
`step = max(1, floor(len / sample_target))` over the same values, because the
caller passes exactly one slot per stored sample. It applies the
same `v > 0.0 && v.is_finite()` filter on the bit pattern, the same rank
`min(n - 1, floor(n * upper))` and the same `Scratch` refusal on a scratch that
cannot hold the next kept value, and it does not apply the modality transform a
second time, so the two routes return the same window bits for the same frame.

The incumbent rescales in `f64` and stage 1 in `f32`. For a positive slope
and the zero intercept PS3.3 C.8.9.4 requires of PET, both keep the same
stored values and select the same stored value, and the width differs by at
most `2^-22` of itself. No bound is claimed for a nonzero intercept or a
Modality LUT Sequence, where the ranked values are the table's outputs.

**A measured divergence under decision D14.** The tier C raster quantises
this LINEAR_EXACT window through the cornerstone3D 1024-wide ramp, not
through the incumbent's `Uint8ClampedArray` of `255 * ((x - c) / w + 0.5)`.
At centre 3.25 and width 6.5, modality 0, 0.5, 1, 3, 3.25, 6, 6.5 and 7 draw
0, 19, 39, 118, 128, 236, 255 and 255 through the ramp and 0, 20, 39, 118,
128, 235, 255 and 255 in the incumbent, one byte apart at 0.5 and 6.
`f303_the_percentile_window_draws_the_ramp_bytes_on_tier_c` in
`crates/ocelli-wasm/tests/remote_display.rs` asserts both rows and that
difference. The ramp moves a display value by at most `255 / 1023`, so the
two quantisers never differ by more than one byte.

## Presentation stage

`PresentationTransform` implements DICOM PS3.3 C.11.6. `Identity` is a no-op
rather than an arithmetic round trip, so an identity chain is bit-identical to
the VOI stage alone. `Inverse` is the reflection `ymin + ymax - y` within the
declared output range. Writing `ymax - y` is correct only when `ymin` is zero,
which is why the fixture uses a `16` to `236` range.

**Inversion has two possible sources and is resolved exactly once**, in
`PresentationTransform::new`. `PresentationLutEvidence` names all three states
PS3.3 C.11.6 permits, so "no shape declared" stays distinguishable from "a shape
declared IDENTITY", which is what the rule turns on:

| Presentation LUT Shape `(2050,0020)` | Photometric Interpretation | Resolved |
|---|---|---|
| `INVERSE` | any monochrome | `Inverse` |
| `IDENTITY` | any monochrome | `Identity` |
| absent | `MONOCHROME1` | `Inverse` |
| absent | `MONOCHROME2` | `Identity` |
| any | palette, RGB or any `YBR_*` | refused |

**An explicit shape decides alone and is never composed with `MONOCHROME1`.** A
`MONOCHROME1` frame carrying an explicit `IDENTITY` is therefore not inverted,
which is the presentation state being honoured and reads as a bug to anyone
expecting `MONOCHROME1` to always invert. Composing the two with an exclusive-or
is the shape that can invert twice, and a double inversion is invisible at the
midpoint of the output range, which is exactly where `LINEAR_EXACT` maps the
window centre. The fixtures therefore assert an input away from the centre.

`LutChain` composes stages 1 to 3 in PS3.3 C.11's order and adds no arithmetic
of its own. Its reason to exist is the resolution above, plus `inverts()`, which
is the single flag HLD section 18.4's `invert : u32` uniform carries. A shader
reads the resolved flag and does not combine evidence itself.

**F-041 built that shader and the accessors it reads through.**
`ModalityTransform::rescale` returns section 18.4's `slope` and `intercept`,
`VoiTransform::window` returns its `center`, `width` and function, and
`LutChain::modality` and `LutChain::voi` expose the two stages as shared
borrows. **All four add no arithmetic**: each returns state the type already
holds, which is the reading half of section 18's "implement it once, in
ocelli-pixel, and let the shader read the parameters".

Both accessors return `None` for a LUT Sequence, and that is not a gap.
Section 18.4's uniform has `slope`, `intercept`, `center` and `width` and no
field for a sequence, while section 18's stage table says a sequence TAKES
PRECEDENCE over those values. So there is nothing honest to return, and
`ocelli_render::VoiParams::from_chain` turns the `None` into a refusal rather
than substituting the values the sequence overrode. That is HLD section 31's
rule generalised by deviation D-07: the GPU path reports unavailable and tier C
runs the sequence through `LutChain::map_into` as it always did.

### The measured divergence between the shader and this crate

**0.000030517578**, the maximum absolute difference between
`ocelli_render::VOI_WGSL` on a real adapter and `LutChain::map_into`, over 4096
stored values spanning both clamps, all three VOI functions, inverted and not.
That is two `f32` ULP at 255, or one at 256, against an asserted bound of
`1e-4`. Recorded on `aarch64-apple-darwin`, Metal, tier A, by
`crates/ocelli-render/tests/voi_shader.rs::the_shader_agrees_with_ocelli_pixel_over_a_sweep`,
which prints it on every run.

**It is a measured divergence and not a bit-exactness claim**, which is decision
D14. WGSL's `exp` is not required to be correctly rounded and this crate's comes
from glam's libm backend, so SIGMOID can legitimately differ in the last places
on other hardware.

**And it is weaker than an oracle verdict.** Both sides are ours, so a shared
misreading of PS3.3 would agree with itself. What stops the comparison being
circular is that the section 18.3 rows, the boundary rows, the width-one rows
and the SIGMOID row are asserted on the GPU against values hand-computed from
PS3.3 rather than against anything this repository produced.

### An open finding against this crate's own arithmetic, found by F-041

**A legal LINEAR chain can return a value outside its declared output range, at
one input per window, on the CPU and the GPU identically.**

Measured in `f32`, centre `1024.5`, width `1.0003662109375`, range `[0, 255]`.
Both are accepted by `VoiTransform::new`. Then
`c' = 1024`, `w' = 0.00036621094`, and the upper breakpoint `fl(c' + w'/2)`
rounds to `1024.0002`. The body evaluated there is **297.50003** against a
declared `ymax` of 255, an overshoot of 42.5. The comparison `x > c' + w'/2` is
false at that input, so the clamp does not fire and the body runs.

**The cause is that PS3.3 C.11.2.1.2's formula in single precision does not
reproduce its own breakpoint.** `(fl(c' + w'/2) - c') / w'` is not exactly
`0.5` when `w'` is small relative to `c'`. At the parameters above the quotient
is `0.6666667`.

**Only the UPPER breakpoint can escape**, because the comparisons are
asymmetric. The lower one is `<=`, so at `x == lower` the clamp fires and the
body is never evaluated. The upper one is `>`, so at `x == upper` it does not.
That is one input per window.

**NO PERCENTAGE IS GIVEN HERE, DELIBERATELY.** An earlier version of this
paragraph said 83 per cent of randomly drawn legal parameter pairs, which was a
figure measured for a different question, how often the lower OPERATOR is
observable, and which cannot describe this one, because the lower side never
leaves the range. The F-041 review then measured the right question at 28.3 per
cent and this author measured it at 50.0 per cent, both over 1,500,000 draws,
differing only in how `c` and `w` were distributed. A rate that moves by that
much with the sampling frame is a fact about the sampler, and quoting one
without its frame is the shape `CLAUDE.md` names as this repository's repeating
failure. The worked example above is exact and reproduces, and that is the claim
this section makes.

**It is not F-041's and F-041 did not touch it.** The shader reproduces
`LutChain::apply` to within two `f32` ULP over F-041's sweep, and **at these
particular parameters the two agree bit for bit**, `0x4394c001` on both, so both
sides overshoot together and by the same amount. The arithmetic is this
crate's, from F-018.

**It is not fixed here and no tolerance was widened to hide it.** Fixing it
means clamping the result to `[ymin, ymax]` after the body, or evaluating the
comparison in a wider type, and either is a change to the pixel arithmetic that
needs its own design plan, its own fixtures and its own oracle verdict. What
exists today is this paragraph and the numbers to reproduce it.

**The uniform's layout is `ocelli-render`'s and its values are this crate's.**
`ocelli-pixel` stays `no_std`, gains no `#[repr(C)]` struct and learns nothing
about bindings. What stops the two halves disagreeing is that `ymin` and `ymax`
reach the uniform from `VoiTransform::output_range`, which is the same range
`LutChain::new` constructed the presentation stage with, so the shader's
reflection is about the range the inversion flag was resolved against.

A declared Presentation LUT Sequence `(2050,0010)` reports
`PresentationLutSequenceUnsupported` rather than falling back to the shape. No
corpus row carries one, so an implementation would be judged only by a fixture
asserting what the code does.

`PresentationTransform::new` reports three refusals in a fixed and asserted
order: a malformed output range, then a non-greyscale photometric
interpretation, then an unsupported sequence.

## Colour stage

`ColorTransform` implements PS3.3 C.7.6.3.1.2, C.7.6.3.1.3 and C.7.9. Its
output is `Rgb`, three `f32` channels, declared in `ocelli-pixel` beside its
only producer rather than added to HLD 16.1's listing of three scalar spaces.

### The resolution, which is what stops a second conversion

Two rules, each with one place to read them:

```text
colour space = Rgb                      when the decoder reports Rgb
               the data set's value      otherwise

layout       = Interleaved              when the decoder reports Interleaved
               Interleaved              when the encoding is Encapsulated
               the data set's value      otherwise
```

The first line is the guard. A JPEG decoder usually outputs RGB even though the
data set still says `YBR_FULL_422`, and a second conversion on top of the
decoder's own darkens and shifts hue on an image that still looks like an image.
F-024 added `DecodePhotometricInterpretation` and `DecodeSampleLayout` to
`ocelli-codec` to make that observable, and until F-030 every use of them was a
decoder declaring its own behaviour. **Nothing read them to decide anything.**
F-030 is the first stage that does, through the mirrored types below.

The second layout line is C.7.6.3.1.3's "required to be 0 when the Pixel Data is
encapsulated", so a data set declaring `1` for a JPEG frame is ignored. The
third is the same attribute honoured for a native syntax. Both directions are
asserted, because a test of the first alone cannot tell "ignored correctly" from
"never read at all".

`DecodedPhotometric` and `DecodedLayout` mirror the two `ocelli-codec` enums.
The crates do not depend on each other, `ocelli-pixel` carrying portable
arithmetic and `ocelli-codec` carrying five codec libraries, so the mapping
between them is owed by whichever story first wires a decoder's output into this
stage. `PixelRepresentation` already has this shape for the same reason.

### The routes, and the three that are refused

| Resolved space | What happens |
|---|---|
| `PALETTE COLOR` | three `LutDescriptor` lookups over the **stored** value |
| `RGB` | layout only |
| `YBR_FULL` | inverse full-range matrix |
| `YBR_FULL_422` | chroma replicated across the pair, then the full-range matrix |
| `YBR_PARTIAL_422` | chroma replicated, then the partial-range matrix |
| `YBR_PARTIAL_420` | no stored form at all, PS3.5 8.2: the stored-sample route refuses it with `VideoPlanesRequired`, and the route is the decoded planes, below |
| `YBR_ICT`, `YBR_RCT`, `XYB` | refused, `CodecOwnedColorTransform` |
| `MONOCHROME1`, `MONOCHROME2` | refused, `ColorTransformNotApplicable` |

PS3.3 permits `YBR_ICT` and `YBR_RCT` only with JPEG 2000, where the
codestream's own multiple component transform carries them. Both JPEG 2000
adapters invert that transform inside the decoder and report `Rgb` for the
two codes, and refuse a codestream whose own transform contradicts the
descriptor, so neither reaches this stage still in that space. RCT is an
integer lifting transform and not a matrix at all, so applying the full-range
matrix to it would produce a plausible image in the wrong colours. Under a
decoder reporting `Rgb` the question does not arise, because the resolution
has already replaced the space.

**`XYB` is a recognised colour space that this crate owns no transform for.**
PS3.3 C.7.6.3.1.2 defines it as the LMS-based model JPEG XL uses and gives no
matrix to or from it, so `ColorTransform::resolve` refuses it with
`CodecOwnedColorTransform` exactly as it refuses `YBR_ICT` and `YBR_RCT`.
F-229 added the variant, which expects three samples like the other colour
spaces. The one legitimate route is the codec's own conversion, reported
through a decoder that answers `Rgb`: the JPEG XL adapter does that for every
three-sample frame, because `jxl-oxide` renders XYB into the declared
encoding before the adapter sees a grid. A decoder that answered `Preserved`
for an `XYB` frame would be refused here rather than passed through as RGB.

**`XYB` is a recognised colour space that this crate owns no transform for.**
PS3.3 C.7.6.3.1.2 defines it as the LMS-based model JPEG XL uses and gives no
matrix to or from it, so `ColorTransform::resolve` refuses it with
`CodecOwnedColorTransform` exactly as it refuses `YBR_ICT` and `YBR_RCT`.
F-229 added the variant, which expects three samples like the other colour
spaces. The one legitimate route is the codec's own conversion, reported
through a decoder that answers `Rgb`: the JPEG XL adapter does that for every
three-sample frame, because `jxl-oxide` renders XYB into the declared
encoding before the adapter sees a grid. A decoder that answered `Preserved`
for an `XYB` frame would be refused here rather than passed through as RGB.

**`XYB` is a recognised colour space that this crate owns no transform for.**
PS3.3 C.7.6.3.1.2 defines it as the LMS-based model JPEG XL uses and gives no
matrix to or from it, so `ColorTransform::resolve` refuses it with
`CodecOwnedColorTransform` exactly as it refuses `YBR_ICT` and `YBR_RCT`.
F-229 added the variant, which expects three samples like the other colour
spaces. The one legitimate route is the codec's own conversion, reported
through a decoder that answers `Rgb`: the JPEG XL adapter does that for every
three-sample frame, because `jxl-oxide` renders XYB into the declared
encoding before the adapter sees a grid. A decoder that answered `Preserved`
for an `XYB` frame would be refused here rather than passed through as RGB.

The 4:2:2 upsample **replicates** rather than interpolating. PS3.3 names no
filter, so interpolation would invent values the standard does not define.

### The 4:2:0 video route, F-241

The macOS folder viewer crops eligible VideoToolbox surfaces to the
visible rectangle from the coded stream. It copies NV12 at eight bits and
unpacks P010 into little-endian planar I420P10 at ten bits. Both feed
`ColorTransform::map_video_planes`, with the same declared range and the
same per-channel window and invert as the portable path.

`YBR_PARTIAL_420` is the one colour space whose samples never arrive as
stored values: PS3.5 8.2 forbids a native encoding of it, so the route is
the three decoded planes, and the stored-sample entry points refuse the
space by name. `video_planes_from_copy` builds `VideoPlanes` from the tight
decoded-plane formats the browser and native video routes share: `I420`,
separate 8-bit luma, Cb and Cr planes, `Nv12`, 8-bit luma followed by
interleaved Cb, Cr pairs, and `I420P10`, separate little-endian 16-bit words
with 10 meaningful bits.

`ColorTransform::map_video_planes` converts one frame. It refuses a
non-420 transform with `VideoPlanesRequired`, refuses an odd column count or
an odd row count with `SubsampledChromaAlignment`, because 4:2:0 chroma is
half the luma resolution on both axes, and checks each plane's length
against the pixel count before a sample is read. Luma is read per pixel and
one Cb, Cr pair is shared by each 2 by 2 block. The 8-bit offsets scale by
`2^(n - 8)` in both ranges: the studio rule of ITU-R BT.709 Part 4 and
BT.601, and the full-range chroma offset `128 * 2^(n - 8)` is exactly
Rec. ITU-T H.273 8.3's `2^(n - 1)`, so one scale serves both.

The inverse matrix and range come from the stream's own colour description
through `VideoMatrix::select`, and from PS3.3's equations when the stream
signals none: `matrix_coefficients` 1 selects BT.709, 5 and 6 select BT.601,
and 2, the unspecified code point, selects PS3.3's equations, which are the
studio-range form of BT.601, PS3.5 8.2.8. Any other value, BT.2020 among
them, is refused with `UnsupportedMatrixCoefficients` naming the value
rather than drawn through a matrix it does not signal. A full-range flag of
1 selects the full-range form of the signalled matrix. The description is
attached once through `with_video_colour`, which refuses a transform that is
not the 4:2:0 space with `VideoColourNotApplicable`.

On this route the display scale is the shift applied after the matrix,
F-241 item 8, because that matrix runs at the planes' own depth. Studio
range returns to 8 bits by the display scale's exact division. Full range
quantises by Rec. ITU-T H.273 (V4) 8.3, equations 36 to 38, whose n-bit
excursion is `2^n - 1` and not `255 * 2^(n - 8)`, so the output is
normalised by the excursion's reciprocal gain `255 / (2^n - 1)`, which only
equals the display scale's division at 8 bits, where both are 1. No ICC
profile attaches to this space: its matrix and range are the stream's own
description, F-240's device-profile subset does not attach, and `icc`
answers `None` there so the caller names the omission instead of it staying
quiet, D-30. The measured divergence from the browser's own colour, AC16,
is recorded under "F-241 candidate Chrome video colour observation" below.

### The inverse matrices, and a measured divergence

PS3.3 C.7.6.3.1.2 states the `RGB -> YBR` direction only. Decoding needs the
inverse of a matrix whose coefficients the standard rounded to four decimals.
**The implementation inverts the matrix the standard states**, in exact rational
arithmetic, rather than using the textbook BT.601 inverse. Inverting the stated
equations is self-consistent by construction, because those equations are the
standard's definition of the encoding.

The two differ by at most **0.020028 of 255** over the 8-bit cube, at
`(Y, Cb, Cr) = (0, 0, 0)`. That is below one quantisation step and it is
measured rather than claimed to be zero, which is decision D14. The fixtures run
at a tolerance of `0.001`, twenty times tighter, so substituting BT.601
constants makes them red. That was verified by mutation rather than reasoned
about.

Two coefficients in each matrix are near zero and are not typographical. They
are the residue of the standard's rounding, and writing them as zero would be a
second rounding decision this stage is not entitled to make.

**Nothing is clamped to `[0, 255]`.** The rounded forward matrix is not exactly
normalised, so a saturated primary encodes to `Cb = 255.5`, and three of the
eight `YBR_FULL` fixture rows are negative on at least one channel. A stage that
clamped would hide that. Clamping belongs with the rounding decision at the
render or export boundary, which HLD 27.3 makes a review item wherever it lands.

### Palette adds no lookup arithmetic

`PaletteColorLut` is three `LutDescriptor`s and one cross-check. `LutDescriptor`
already validates all three of C.7.6.3.1.5's descriptor values, including the
zero-means-65,536 entry count, and its lookup already clamps below the first
mapped input and above the last entry, which is C.7.6.3.1.5's stated clamping.
HLD section 18 requires that arithmetic to exist exactly once and this was the
one place in stage 4 where a second copy was available for free.

The cross-check refuses three descriptors that disagree on entry count or first
mapped input. A palette whose channels mapped different input ranges would shift
hue against luminance, which no shape check on the result reveals.

**A known cost, recorded rather than fixed.** `LutDescriptor` materialises an
`inputs` ramp and binary-searches it, so a 16-bit palette holds 65,536 `f32`
inputs per channel beside its values, about 1.5 MB for three channels where
index arithmetic would need none of it. F-030 did not change it: the ramp is
shared with the modality and VOI stages, and replacing the search with index
arithmetic changes those two stages' behaviour at a fractional input. That is a
change to validated pixel arithmetic and needs its own story and its own
fixture.

### Display scaling above 8 bits, F-239

`DisplayScale` is the one rule that brings a colour sample or a palette entry
above 8 bits to the display's 8. A value of `n` bits is shifted right by
`n - 8` for `9 <= n <= 16` and taken as it is at 8. Every other depth is
`PixelError::UnsupportedColourDepth`, by name. The shift truncates, as
cornerstone3D 5.8.2's `>> 8` does, and is `floor(value / 2^(n - 8))` in `f32`,
exact for every integer the rule accepts. The identity returns the value
untouched, so an 8-bit frame is bit-identical to one that was never scaled.

For a sample the depth comes from the header, the operator's answer to F-239's
question 8. It is Bits Stored, PS3.3 C.7.6.3.1's range of each sample.
`ColorTransform::with_sample_scale` applies it at the one place a sample
enters stage 4, before the YCbCr matrix, so the 8-bit matrix and its `+ 128`
offset meet an 8-bit value. It refuses a palette transform with
`SampleScaleNotApplicable`, because a palette's stored value is an index
C.7.6.3.1.5 keys on the raw value. `resolve` leaves the identity.

For a palette, the one rule below decides the scale. `PaletteColorLut::new`
takes each channel's declared depth from its `LutDescriptor`, and
`with_entry_bits` takes a declared depth apart from the container, so a 12-bit
descriptor arrives as a 16-bit container. It refuses a depth above the
container with `InvalidLutBits` and an entry above `2^n - 1` with
`LutValueOutOfRange`. `channel_entries` yields the scaled entries, which are
the values the stage emits. cornerstone instead shifts all three channels by 8
only when a red entry exceeds 255, which the fixtures in
`crates/ocelli-pixel/tests/palette.rs` reject.

**The one palette rule**, the operator's ruling R1 after F-239's library
review pass 1, decided once for the whole palette by the lead's ruling: a
palette is read as 8-bit only when at least one channel is declared above 8
bits and every entry of every such channel fits in 8 bits, otherwise each
channel is shifted by its own declared depth minus 8. `with_entry_bits` takes
the identity for all three channels in the first case, as cornerstone reads
such a palette, and `PaletteColorLut::entries_read_as_8_bit` reports it so the
page can state it. Strictly by C.7.6.3.1.5 such a palette would shift to
black. Decided per channel, a near-zero channel of a conforming 16-bit palette
would be read as 8-bit, about 256 times too bright beside its shifted
neighbours. A channel declared 8-bit takes no part in the decision.

Before F-239 a 16-bit entry left stage 4 as its raw value, so tier C and the
GPU bake refused any entry above 255 and drew one at or below it as itself.
Both now read the scaled value, so a palette with an entry above 255 in a
wide channel draws where it was refused, and a palette whose wide channels
hold only entries of at most 255 draws as before. The corpus rows
`synthetic/sc_palette_color.dcm` and `synthetic/sc_palette_color_16.dcm` both
declare 16 bits and hold entries of at most 255. Measured on 2026-11-07 with
`ocelli-compare produce`, base 699a5148 and the tip each built in its own
source tree and target directory: 102 views, 0 bytes differ, the two palette
views holding 634,212 and 649,735 non-zero RGB bytes on both sides.

### RGB input lookup profiles

ICC.1:2022 sections 10.10 to 10.12 describe the supported device-to-PCS
forms. The colour stage admits three-channel RGB A-to-B lookup profiles
in legacy 8-bit Lab, legacy 16-bit XYZ or Lab, and v4 A-to-B XYZ or Lab.
It chooses the forward table for the encoded intent, with A2B0 as the
default when the optional matching table is absent. The output stage
encodes the decoded PCS values in sRGB. The parser reports an unsupported
rendering intent for absolute colorimetry and an unsupported lookup when
the selected intent requires float D-to-B processing. A declared lookup never falls
through to matrix/TRC. Matrix profiles and their existing 16 KiB cap
remain available. Lookup profiles have a 4 MiB encoded cap.

The three-dimensional CLUT is traversed with tetrahedral interpolation.
The first input channel varies least rapidly in the encoded samples.
Legacy and v4 PCS encodings are decoded before the shared D50
XYZ-to-sRGB function, which clips gamut and encodes each channel once.
Native and Wasm stack preparation reuse the same profile parser and
colour transform. For RGB frames, the whole-slide native tile cache
stores the converted sRGB bytes after profile and frame admission.

### Whole-slide channel composition

Unsigned monochrome samples use the full 8-bit or 16-bit sample range.
An assigned pseudocolour is decoded from sRGB into linear RGB before
multiplying by normalized intensity and gain. An optical-path palette
instead maps the original stored sample to RGB device values, then its
ICC converts those values to linear sRGB before gain. Each palette
channel keeps its declared 8-bit or 16-bit depth. The native compositor adds the selected contributions in channel order. It clips
the sum and encodes it into sRGB once, with the slide byte rounding
rule. The cache retains monochrome inputs, while the composite belongs
to the active slide plan.

### The matrix and tone-curve subset, F-240

`crates/ocelli-pixel/src/icc.rs` parses the matrix and tone-curve subset of
ICC.1:2022 (profile version 4.4.0.0, the color.org PDF read before any
fixture was written) and converts through it to sRGB, IEC 61966-2-1 as
amended. The subset is a profile of class `mntr` or `scnr`, data colour space
`RGB `, PCS `XYZ `, carrying all six of `rXYZ`, `gXYZ`, `bXYZ`, `rTRC`,
`gTRC` and `bTRC`, each TRC a `curv` or a `para` of function type 0 to 4. The
sRGB colourants of the fixtures are the ones the ICC's own sRGB
characterisation note publishes for matrix/TRC profiles, and the columns sum
to the D50 media white, so a neutral device code stays neutral.

`IccProfile::parse` recognises the lookup forms above. A lookup tag
excludes the matrix route even when all six matrix tags are present.
For matrix profiles the parser still requires all six tags, XYZ PCS,
and an understood curve type. The matrix size constant is
`IccProfile::max_bytes`, 16,384 bytes, set from the largest matrix/TRC
profile read on the developer host, the 3,144-byte sRGB profile that
ships with macOS. The corpus retains F-239's 44-byte placeholder in
`synthetic/sc_rgb_icc.dcm`, named malformed, and adds five generated matrix,
tone-curve, colourant-swap and lookup profiles. The held colour recipe retains
both an accepted transform and a refused profile's closed kind. A held redraw
does not parse the profile again. The scan classifies the same bytes for
`icc_applied` and `icc_kind` without tabulating device codes.

The folder viewer's `read_profile` reads presence and value through one
`ocelli_dicom::icc_profile_element` lookup. A present empty or non-byte value
remains present and malformed under D-30. Absence is the element's absence.

`ColorTransform::with_icc` attaches the parsed transform once per held frame,
after `with_sample_scale`. It retains the resolved palette channel depths for
the per-pixel ICC call, including R1's read-as-eight-bit rule. No palette depth
is recomputed in that pixel arm. The place is item 4 of the plan: in place of
F-239's display scaling, before the colour window. With a transform attached
the sample scale is bypassed and the device codes are normalised by the
encoding range `2^n - 1`, which is `n = Bits Stored` for an RGB frame, `8`
for the YCbCr routes whose matrices consume 8-bit samples and return 8-bit
device RGB, and each palette channel's declared entry depth for palette
colour, ruling R1 included. The output is the linear sRGB encoding scaled by
255 as `f32`, so the window and the tier C byte rule are unchanged. A frame
without `(0028,2000)`, or with a refused one, keeps F-239's route byte for
byte, and `resolve` leaves no transform attached.

The PCS to linear sRGB matrix is the inverse of the D50 colourant matrix that
the ICC's sRGB characterisation note publishes for matrix/TRC profiles, the
same printed values the fixtures' colourant constants encode. The note derives
and prints the device to PCS direction, the colourants themselves, by
combining the recommended D65 to D50 chromatic adaptation with the inverse of
A.7's matrix from `XN, YN, ZN` to `RL, GL, BL`. ICC.1:2022 Annex F.3 makes
the PCS the colourant matrix times the linear device RGB, so inverting the
published colourants is the PCS to sRGB direction, and a D50 PCS white maps
to linear `1 1 1` within the printed matrix's own precision. The inverse is
computed in `f64` from the printed values and rounded once to `f32`, as
`color.rs` rounds its YCbCr inverse, and a unit test in `icc.rs` recomputes
the inverse from the printed values and asserts the constant entry by entry.
At parse time that matrix is multiplied once with the profile's own
colourant columns. The colourants are s15Fixed16, so the product is not
exactly the identity. For the note's colourants as the fixtures encode them,
each entry of the product is within `1.34e-5` of the identity's entry, and
the largest linear move the product gives a device triple in the unit cube is
`2.66e-5`, at the white vertex, green channel. Encoded, the gap between the
fixtures' hand values and the pipeline's replies reaches at most `0.0029` of
255 over the sRGB-colourant rows they assert, `0.0026` where the only
quantisation is the colourants and `0.0029` on the parametric rows, whose
curve parameters are s15Fixed16 too. The wide-gamut Adobe rows carry more,
`0.0054` of 255 at the red row's green channel: the quantisation moves that
channel by only `1.6e-6` linear against the printed decimals, but it answers
at `1.1e-4` from zero, where the `12.92` slope is `3294.6` codes per linear
unit. The unit cube's worst case, a black channel beside two saturated ones,
reaches about `0.044` of 255. The fixture tolerance is `0.05`, and the
smallest wrong implementation it must reject moves a row by about `0.31`.

The surviving, fully retained AC12 comparison is the 2026-11-09 re-observation of product tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`. It uses the current Rust fixture builders, not the recovered historical Python builder. All six actual profile headers encode version 4.4.0.0 as `04400000`. The same profile bytes go through the public `ColorTransform` consumer and the external tool. Each profile has 22 rows, 12 at 8 bits and 10 at 12 bits, giving 132 native triples and 264 references across both modes. Raw decimal tool output and exact native `f32` bits are retained.

All fifteen recorded commands exit 0. Little CMS accepts the six minimal matrix/TRC profiles without adding tags or replacing profiles. The tool is `transicc` 5.1 over Little CMS 2.18, binary SHA-256 `8b54599cdced07536b7a8b882a2a63b508d42351b02433ac33ad244697d8c3eb`. Each invocation is `transicc -t1 -n [-s] -i <exact-profile> -o '*sRGB'`. Device inputs use the 0 to 255 tool scale, with 12-bit codes multiplied by 255/4095 and printed to ten decimal places. Tool, profiles, product inputs and the native test executable remain unchanged through the observation. The native executable SHA-256 is `8b9997a7f06573aea2dfa7088922cad2f5023dc0d2f28376f66405ea539c006c`.

All 264 reference observations remain present, including six unbounded differences above one code. They are the Adobe-like primaries at both depths. The largest is 1312.3506 codes for the red channel of device green: the unbounded reference is negative while Ocelli clips to zero. Each of these six bounded tool replies exactly equals clipping its unbounded reply to 0 through 255. The installed tool's help identifies `-s` as bounded mode that clips negatives and highlights. Ocelli's linear sRGB clipping is the existing approved pass 1 ruling, not a new tolerance or exclusion. This resolves those six flags as a difference in output policy. Across all 132 bounded references the maximum remains 0.3534772098 codes, at Adobe-like red's green channel. The 84 rows whose unbounded replies are in gamut have maximum 0.0055186096, at table2's 12-bit grey 102. The printed-matrix divergence and its non-identity-window consequence below remain open facts under D14. F-271 measures the alternative matrix separately.

The initial new helper failed compilation because it formatted a Debug-only error with Display. It produced no samples and remains a failed instrument attempt. A reviewed one-line private correction preceded this fresh observation. No product source, matrix, expected value or threshold changed. The complete run record SHA-256 is `fd44b6d5e6394a764a82488faa01c059fcc05222a0fc0b5850cb3e494798732b`, and the 264-row observation file SHA-256 is `397d7b49524328179c49a720818086f8b9c125456d6feb071fb92feb4f431997`. Root independently reparsed the native bits and all reference inputs and outputs, recomputed every error and investigated all six flags. This establishes the current comparison observation, with no timing, whole-story completion or alternative-matrix claim.

Under `-s` the largest difference over the whole row set is `0.3535` of 255,
at the Adobe-like profile's device red row's green channel at 8 and 12 bits
alike. That row is a
measured divergence from Little CMS under decision D14, stated with its
cause. Adobe RGB 1998 and sRGB share the red chromaticity `0.64, 0.33`, so
the colorimetric answer for Adobe device red in sRGB is green and blue
exactly 0. The two engines answer on opposite sides of that zero because
their PCS to sRGB matrices differ: Ocelli's is the note's printed matrix and
Little CMS's is the one its built-in sRGB profile carries. On that row Ocelli's green is `+1.073e-4` linear,
`0.3535` of 255 encoded, and Little CMS's is `-2.3e-6` linear, `-0.0077` of
255 unbounded and `0.0000` under `-s`, both within `1.1e-4` linear of zero
and Ocelli's the further side, the same near-zero class pass 1 recorded on
the primary rows. The same row's blue differs by `0.102` of 255, `+3.8e-5`
linear against `+7.1e-6`. No stored byte differs on any row at the identity
window, which is below AC12's one-code investigation threshold there. A
non-identity D-29 colour window does see the gap, because tier C's
`map_colour` windows the unrounded `map_into` output before `rgb_bytes`:
driven through `ocelli-render`'s `colour_bytes_into`, the window at centre
10 width 20 stores Ocelli's red row as `[255, 5, 2]` and Little CMS's `-s`
values, put through the same window and byte step, as `[255, 0, 0]`.

### F-271, the PCS to sRGB inverse measured both ways, 2026-11-15

The alternative matrix was measured and the printed one kept. The instrument
is `crates/ocelli-pixel/examples/verify_icc_inverse.rs`, behind the
`icc-instrument` feature, and its committed run is
`docs/benchmarks/f271-icc-inverse.tsv`, SHA-256
`af467fe75b25b890f364efd3b8c2ed3c18ac6d87e21ccae2a2f924ec1c9d6db3`. It
derives the candidate at run time in `f64` from the sRGB note's A.1
primaries and A.3 chromaticity white, ICC.1:2022-05 Annex E's linearized
Bradford cone matrix and 7.2.16's four-decimal D50, rounds each entry once to
`f32`, asserts the derivation's check values, and maps every AC12 row of six
committed fixtures through the production route for both candidates: the
shipped constant through `IccProfile::parse`, the derived one through
`IccProfile::parse_with_pcs_to_srgb`, each into `with_icc` and `map_into`,
with `with_sample_scale` at 12 bits. The instrument computes no product of
its own. The pre-clip linear light the D4 judgement needs comes from
`IccTransform::linear`, the pipeline's own matrix rows exposed behind the
same feature, with `apply` running those exact rows itself, so there is one
arithmetic and no second copy. Both methods compile out of every product
target: the wasm build passes no features and the normal dependency edge to
`ocelli-pixel` is `ocelli-cache/Cargo.toml`'s, which does not name the
feature. `cargo doc` without the feature carries neither method on
`IccProfile`'s or `IccTransform`'s generated pages, measured.

The derived candidate's `f32` check values are
`3.1341863, -1.617209, -0.49069408` over `-0.9787485, 1.9161301,
0.0334334` over `0.07196393, -0.22899388, 1.4057537`, asserted by bit
pattern, and its `f64` colourants are `0.436041251616, 0.385112910798,
0.143045837586` over `0.222484540229, 0.716905078608, 0.060610381162` over
`0.013920187471, 0.097067238697, 0.713912573832`, held within an absolute
`1e-9` of those printed values. The colourant check is an auxiliary
absolute `1e-9` comparison against the listed decimals, not a
twelve-decimal assertion. The candidate inverse is checked by exact `f32`
bits. A reversed Bradford fails the bit-pattern assertion and exits
non-zero, measured, exit 1 against exit 0 restored. The shipped constant
maps the D50 white to `0.99999999, 1.00000003, 0.99999989` in its own
`f64` precision.

The decision rule is the lead ruling R1 as amended by D4: counted per
`(profile, depth, row, channel)`, judged against colorimetric truth in
linear light before the A.7 clip, encoded values as a secondary column,
known answers voting, reported channels not voting, adoption all or
nothing, ties keeping the printed matrix. The voting truths are the identity
for the sRGB-colourant and swap profiles' rows and Adobe device red's green
and blue zeros, Adobe red's red being reported because its pre-clip value
has no candidate-independent truth. At the `5e-5` linear threshold the
measurement gives, per depth, 25 discriminating units, 21 of them voted,
shipped closer on 20, derived closer on 1, Adobe device red's green, the
recorded D14 row, and 4 reported, no ties. In encoded light, 29
discriminating units per depth, winners judged in linear: shipped 20,
derived 7, reported 2. The measured counts equal the design's restated
prediction at both depths and the instrument refuses a mismatch. No grey
row discriminates: over every grey code of all six profiles at both depths
the largest linear difference between the two candidates is `3.576e-7`,
against the threshold of `5e-5`. The wrong rules are printed beside the
verdict: `any-row` would adopt on the Adobe row alone, and the majority,
encoded and Little-CMS-agreement rules all keep. The verdict is keep, ties
0: the printed matrix stays and the fixture tolerances and the
printed-inverse unit test are untouched. The keep is not a claim that no
product file changed. The diff refactors `crates/ocelli-pixel/src/icc.rs`:
the parse body moves into the private `parse_with_matrix` that `parse` and
the featured `parse_with_pcs_to_srgb` both delegate to, and `apply`'s
tone-curve and matrix rows move into the private `linear_values` that the
featured `IccTransform::linear` accessor shares, so the shipped arithmetic
runs the same rows and the same one code path. The two accessors sit behind
the `icc-instrument` feature and compile out of every product target. The
shipped constant, `product`, `encode_srgb`, the clip and every refusal are
unchanged, so the shipped behaviour is identical.

The Adobe row keeps its D14 standing with the derived figures beside it:
device red's green is `+1.0728987e-4` linear, `0.3534772` of 255, under the
shipped constant, and `-2.3114262e-6` linear, `0` clipped, under the
derived one, whose blue is `+7.0836395e-6` linear, `0.02333776` encoded,
against the shipped `+3.8139522e-5`, `0.12565446`. Adobe red's red reports
`1.3982843` shipped and `1.3983564` derived, the Adobe red Y over sRGB red Y
the colorimetric answer does not pin. The derived pair sits further from
the identity than the shipped pair, `1.126e-4` per entry against `1.34e-5`
through the fixture colourant words, so the keep also keeps the pair whose
product is the nearer identity.

Scope. The keep verdict establishes the printed inverse for profiles
carrying the note's printed colourants, the twenty voted units per depth
that belong to them. It establishes nothing for primaries-derived
colourants such as Little CMS's built-in `*sRGB`, whose exact inverse is
the derived construction and which no fixture here carries.

The comparison is Little CMS as a host tool, `transicc` 5.1 over Little CMS
2.18, binary SHA-256
`8b54599cdced07536b7a8b882a2a63b508d42351b02433ac33ad244697d8c3eb`,
identical to the AC12 record's binary, banner `LittleCMS ColorSpace
conversion calculator - 5.1 [LittleCMS 2.18]`, printed on the child's
stderr. Each row is one invocation of `transicc -t1 -n [-s] -i <profile>
-o *sRGB`, the device inputs on the 0 to 255 tool scale with 12-bit codes
multiplied by 255/4095 and printed to ten decimal places. No manifest
gains a dependency: `grep -c lcms Cargo.lock` prints 0 and `cargo tree -p
ocelli-pixel` lists none. The implementer read no Little CMS source and
opened none of dwv, Horos or Grok.

The six fixtures under `crates/ocelli-pixel/tests/fixtures/icc/` are pinned
to the test builders by `icc_fixtures_match_the_test_builders`, byte for
byte, five `curv` profiles of 312 bytes and the `para` type 3 profile of
360, generated by the stdlib-only `scripts/icc_profile_fixtures.py`. Their
SHA-256s: gamma1
`876bce2123fdb14121308fcfafcbdcb9b8bf244c4b8cf3a42105db4b9225d2d0`, gamma22
`316ef060bdeada2467ef405cef456f70e9b884ed89b8f58be9d19eca004d88cd`,
srgb_para
`a1a59bca1a362db6c727d90ab3bfc1695bfa523081abfab02ef8c738bbd0433d`, swap
`0e07501e51b3ac13cd53b81009ff78e291d4e587f5b7c2eb6976798aa548f670`,
table2
`cf7b468052390d315c9fab4ee53d37d0a389087b44a0eda2aa9cc2840b2dad7c`, adobe
`2356e492904b307cb05bcaa9052c3d9499b0e3dbe479483dc5bca77d037ee5c9`.

The record's own 22-row grey code lists are not recoverable, so the
instrument states its row table as data: nine reconstructed 8-bit greys
`0, 5, 16, 32, 64, 128, 192, 254, 255` and seven reconstructed 12-bit greys
`0, 8, 64, 102, 512, 2048, 4095` per profile, beside the three primaries at
each depth, with the primaries, the white rows and table2's 12-bit code 102
marked record-named and the remaining greys marked reconstructed. The
reconstruction is held to the record's published fingerprints and refuses
to run otherwise: 132 native triples and 264 references across both modes,
84 rows whose unbounded replies are in gamut, the in-gamut maximum exactly
`0.0055186096` at table2's 12-bit code 102, red channel, code 136
excluded, the bounded maximum `0.3534772098` at Adobe red's green at both
depths, and six unbounded flags counted per row triple, eight per channel,
all on Adobe's primaries, the largest `1312.3506` at the red channel of
device green. All reproduce through the committed instrument and the pinned
tool. The tool's bounded mode clips and Ocelli's clip is the approved pass 1
ruling, so the six flags stay an output-policy difference, as AC12
resolved them.

The D3 consistency residual, below `3e-15` per entry and measured
`2.220e-15` in the design rounds, is between printed-note matrices: the
inverse of the note's printed B.2 colourants, and the printed A.7 matrix
multiplied by the inverse of the printed B.2 adaptation. All three
operands are the note's printed digits, so the residual is the `f64`
consistency of the printed digits themselves, distinct from any guard
tolerance. It is not a comparison against the primaries-derived candidate,
which differs from the printed-note matrices materially: up to `4.607e-5`
per colourant entry against the printed B.2 colourants and `3.2745e-4` per
inverse entry against the shipped constant, both measured in the design
rounds and re-derived independently in review pass 1, and the printed A.7
matrix differs from the inverse of the primaries-built D65 matrix by
`3.444e-4` at the chromaticity white. The sRGB note's
own B.2 adaptation corresponds to a cone matrix whose first entry is
`0.8950`, one last digit from ICC.1:2022 E.3's `0.8951`: with `0.8950`
and the A.4 white the construction reproduces B.2's printed adaptation
matrix to `4.4756e-16` per entry, and with E.3's `0.8951` it misses by
`5.661e-6`, the recorded cause of the A.4-white residue. That cone-matrix
observation is separate from the printed-digits residual above. The
derivation keeps Annex E as printed, which the `*sRGB` colourant probe pins
at the tool's four decimals. The four corpus ICC rows and the viewer's
`icc-12` row store the same bytes under both candidates, measured in the
design rounds, so a keep changes no stored byte anywhere.

Per draw, each pixel costs three table reads, one 3 by 3 product and three
sRGB encodings. `IccTransform::tabulated` builds a table of each TRC over
every `2^n` device code, at most three tables of 65,536 `f32` entries or 768
KiB, measured by `IccTransform::heap_bytes` and aggregated by
`ColorTransform::heap_bytes`. The folder viewer includes that storage in the
colour recipe's exact allocation claim before cache admission. A channel
reads its table when the sample is a whole code the channel's own table
covers, and evaluates the curve continuously otherwise, which is the YBR
routes' case because their device values leave the matrix fractional. The
sRGB encoding is never tabulated: its input is continuous and a table would
change the values. The linear value clips to 0 and 1 before the encoding, A.7
of the ICC's sRGB note, so an out-of-gamut device colour, a wide-gamut
profile such as ADOBERGB being an expected input of PS3.3 C.11.15.1.2, leaves
display codes at `0 ..= 255` and the colour window and the readout act on
values sRGB has.

Tier A and tier B keep `ColourLut::icc` unavailable in `ocelli-render`, and a
GPU route given a profiled frame reports unavailable rather than drawing
device RGB: the palette bake takes the frame's profile presence,
`IccProfilePresence`, and refuses an accepted profile before any texel is
built. Tier C is full for the subset through `ColorTransform::map_into`.
`docs/lld/feature-availability.md` carries the declaration.

The fixtures are `crates/ocelli-pixel/tests/icc.rs`, hand computed from the
two published texts with the editions named in their module comment. AC11's
mutations were each run against a scratch copy of the sources rather than the
tracked tree. Dropping the sRGB encoding turns thirteen of the sixteen
fixtures red and transposing the colourant matrix turns fourteen red, the two
refusals-only rows staying green in both, the colourant swap joining them
under the dropped encoding because its strong channel is exactly `1.0`
linear, which the dropped encoding maps to itself. Treating `para` type 3's
`c` as type 4's `e` turns only the parametric fixture red. Three neighbouring
mutations of the same kinds needed rows of their own before they died: an
encode knee moved to `0.04045` needed the device `5` row, an encoding range
of `2^depth` needed the unit test that compares the tables with the
continuous curve over real colourants, and a lookup-table list missing
`D2B0` needed the loop over all seven tags.

### The colour window, deviation D-29

`ColourWindow` windows and inverts a colour frame per channel after stage 4,
as cornerstone3D 5.8.2 does, and adds no window arithmetic. The window is
`VoiTransform` with `VoiFunction::Linear` over `0 ..= 255`, which is
cornerstone's `getVOILut.js:3` character for character, and the invert is
`PresentationTransform`'s INVERSE over the same range, `0 + 255 - y`, after
the window. `PresentationTransform::new` still refuses every colour space, so
the invert is reached through the crate-private `inverse_over`, which builds
the same reflection without naming a photometric interpretation the frame
does not have. `LutChain` stays monochrome.

`initial` is width 256 and centre 128 with invert off, every colour image's
first window in cornerstone whatever the file says. `new` returns that same
skipped window when the width is 255 or 256, the centre is 127 or 128 and
invert is off, which is `renderColorImage.js:30` to `:36`. At width 255 and
centre 127 the formula is not the identity, so skipping matters there by a
byte. A width below 1 is the existing `InvalidWindow`.

The fixtures in `crates/ocelli-pixel/tests/color.rs` include the width 10 row,
`125 128 130` to `56.666664 141.66667 198.33334`, which is what rejects `w` in
place of `w - 1`, and an exact tie, `130` at width 511 and centre 128.5 to
`128.5`, whose byte is decided by the render boundary's tie rule alone.

## The presentation mask

F-247. `crates/ocelli-pixel/src/mask.rs` holds `PresentationMask`, one frame's display mask for the overlay planes of PS3.3 C.9.2 and the display shutters of C.7.6.11 and C.7.6.15. The mask is not a chain stage. It is applied to the drawn display bytes after the whole chain, stages 1 to 4 and the inversion included, exactly once, and the user's invert toggle never inverts it.

`PresentationMask::display_value(pixel)` is the one decision of which value a source pixel draws: the shutter value wins over the overlay value, because C.7.6.11's combination rule shows the least image. The type carries raw values only. `MaskDisplay::PValue` holds a raw `(0018,1622)` P-Value, and `MaskDisplay::LinearRgb` the linear sRGB channels of the C.10.7.1.1 decode of `(0018,1624)`, computed by `icc::cie_lab_to_linear_srgb` beside the landed D50 matrix, with `icc::encode_srgb` the one IEC 61966-2-1 encode.

The P-value scale into the drawn byte is the chain's own P-value space: the consumer computes `display_index(v * 255 / 65535, 255)`, with `display_index` the render boundary's rounding rule in `ocelli-render`'s `colour.rs`, reused by the native preview route and the CPU raster through `mask_display_bytes`. The shift alternative `v >> 8` is rejected because it truncates where the chain rounds: `0x01FF` is 2 under the decision and 1 under the shift. A `LinearRgb` value clamps to 0 to 1, encodes, scales by 255 and quantizes through the same `display_index`. Neither is ever colormapped or user-inverted.

The wire form is the decode-to-render leg, little endian, 44 header bytes and the packed bit planes, and it never reaches the main thread. `docs/lld/overlays.md` carries the builder's side.

## Failure boundary

`PixelError` reports malformed plane attributes, stored-pixel descriptors,
LUT descriptors, rescale or window evidence, length overflow and caller buffer
mismatches. These are local typed refusals. Nothing crosses the wasm boundary
and no `wasm-bindgen` type appears in this crate.

## Tiers

The arithmetic is identical for all runtime tiers. Tiers A and B consume the
CPU-prepared parameters and evidence, including `LutChain::inverts`, which is
HLD section 18.4's `invert : u32`. Tier C uses the same implementation as its
authoritative pixel path, entering it through `LutChain::map_into` and
`ColorTransform::map_into`. There is no tier-specific arithmetic copy.

The colour stage in this crate adds no shader and no uniform. HLD 18.4's
uniform covers stages 1 to 3 and stays thirty-two bytes. F-044 keeps that
uniform as the LUT decision, including `invert`, and puts the colour table in
`ocelli-render`.

A preset is indexed by the display value `LutChain::map_into` already
returned. The lookup does not apply greyscale normalisation on top of the
texel, and it does not run modality, VOI, photometric interpretation or a
second YBR conversion of its own. A palette texel is one call to
`ColorTransform::map_into` on the stored sample, baked once into the bytes
the renderer uploads. The shader does not walk the descriptor and does not
run `lut_chain` for a palette. When no colour LUT is bound, the output stays
the greyscale normalisation.

The index clamp is a table address. Values at or below 0 use the first texel.
Values at or above the last texel use that texel. The clamp is not applied to
the value `LutChain` returns. The greyscale path still emits the unclamped
LINEAR value recorded above. ICC stays unavailable on this GPU path and is
not passed through as device RGB, F-240's declaration below. A palette on a
monochrome photometric interpretation is unavailable, matching
`ColorTransform`'s refusal. A preset on a palette image is unavailable.

Tier C uses the same table bytes. A preset indexes them after
`LutChain::map_into`. A palette goes through `ColorTransform::map_into`.
There is no second palette formula. A palette entry that is not an integer
in 0 to 255 after its display scale is unavailable when the tier C colour
transform is accepted, which is the same refusal as the GPU bake. Since F-239
no scaled entry can fail that test, so the refusal is a guard rather than a
route. A later draw does not walk the table again. A colour sample whose value
after the transform's sample scale is outside 0 to 255 is unavailable on tier
C. An in-range sample still rounds to a byte, and a YBR result outside 0 to
255 still becomes 0 or 255. The byte rule rounds to the nearest code and a tie
to the even code since F-239, as `docs/lld/render-graph.md` records. A tier B
colour comparison was not run.

ICC on tier C uses the shared matrix/TRC and lookup profiles above, through `ColorTransform::with_icc`
and `map_into`. On tiers A and B `ColourLut::icc` still returns `Unavailable`,
and a GPU route given a profiled frame reports unavailable rather than drawing
device RGB: the palette bake takes the frame's profile presence,
`IccProfilePresence`, and refuses an accepted profile before any texel is
built. A profile the subset refuses keeps the CPU route's own bytes, which is
D-30, and is not a pass-through of device RGB through a colour table.

`bin/ocelli.sh gate native` proves native linkage and shared-crate wasm
compilation. The focused `cargo check -p ocelli-pixel --all-targets --target
wasm32-unknown-unknown` isolates the pixel crate's wasm compile proof.
`bin/ocelli.sh gate wasm` builds `ocelli-wasm`. That crate depends on
`ocelli-render`, and `ocelli-render` depends on this crate, so the build
compiles `ocelli-pixel`. The gate does not execute this crate's tests.


## Folder viewer colour consumer

The folder viewer resolves its colour recipe once before sample admission,
including the decoder's actual output layout and length, palette scaling and
ICC disposition. It draws through `colour_bytes_into` in whole-row bands of
at most 65,536 pixels. Planar bands gather each plane's corresponding rows.
The three packed display bytes are windowed RGB, with the same pre-window
stage-four output supplying pointer values and each channel's region statistics.
Monochrome retains its single-byte reply and its modality chain.

The page uses the channel header for images, thumbnails, prefetch and tiles.
Colour starts at centre 128 and width 256, offers no file windows or presets,
and links a window only to the same kind. Mixed-kind tiles and prefetches use
their own defaults. An applied matrix/TRC profile has no omission sentence.
Every profile outside that subset retains device RGB and displays its closed
kind. Palette, ICC and retained conversion capacities are charged explicitly.


## F-241 candidate Chrome video colour observation

AC16 was observed on 2026-11-18 with Chrome 157.0.8103.80 over candidate
`c694ff6e4c401207276fa4ae791e6c1a5a7d62a0`. This is an unintegrated
candidate observation, not full F-241 acceptance or a performance result.
The actual Folder canvas was compared with Chrome's HTMLVideoElement drawn
into a 2D canvas in a separately owned reference page. Both sides decoded
the embedded identity of each of the 60 matching 64 by 64 frames before
comparison. Seek time was only a stimulus, never the frame identity.
The default Folder window was width 256, centre 128, invert off.

The input was synthetic `video_h264_mp4.dcm`, SHA256
`1175dac2b126b5baab02121eaa3ff67827e76dea5c007b3e1ac045c8272d1887`,
wrapping the exact stream SHA256
`ca14f449c470b49252305ff0ec1719de87966b98c589b55c701b3640b199be89`.
The native extraction audit binds both hashes. The stream signals matrix 1
from VUI and limited range from VUI. It is the neutral-chroma luma-marker
fixture, so these figures do not establish general chroma-filter agreement.

Absolute byte differences over 245,760 pixels per channel were:

| Channel | Largest difference | Mean difference |
|---------|--------------------|-----------------|
| R | 1 | 0.5142130533854167 |
| G | 1 | 0.00026041666666666666 |
| B | 0 | 0 |

This records measured divergence under HLD decision D14 with no scored limit.
No tolerance was changed. Alpha was opaque on both sides and excluded from
the three channel means. The instrument is
`examples/folder-viewer/tests/browser/video-colour.mjs`. Exact per-frame
sums, largest values, input identities, browser version and cleanup outcomes
are retained in the feature handoff's AC16 colour report. The CPU control
uses two hand-set RGBA pixels with absolute totals 15, 20, 15 and maxima 10, 20, 10.
A signed-difference mutation fails that control. The separate Folder
functional harness establishes lifecycle and selected-frame ownership.
Benchmark, process-memory and Safari observations remain separate.
