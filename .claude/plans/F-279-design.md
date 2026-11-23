# F-279, S46 review hygiene

**Status**: approved
**Epic ref**: E38.69
**Sprint**: S48
**Estimate**: 1w

Historical original story row before the2026-11-14 operator decision,
from BACKLOG.md at0f6e4558: "S46 review hygiene: a linked
region window drops its region label, the region window tool says by name that
it does not apply to a colour frame, the palette ICC arm looks its profile up
once, and ContentId refuses a sample shape that disagrees with the frame
description". Layer All, estimate 1w, depends on F-209, F-213, F-224, F-239,
F-240 and F-245. `docs/sprints/allocation.json` line 6187, the F-279 row's
notes, verbatim: "Filed from the S46 whole-sprint review pass 1 nitpicks N1,
N2, N3 and N4. Nitpicks named by the closing S46 review pass, in its review
file, fold in as well. Estimate 1w is a provisional lead suggestion, not
measured and not capacity-approved."

The closing S46 passes name nothing further in these four areas. Pass 5 N1
(line 15) and N6 (line 25) are carried into F-280 by name, and pass 6 N1 to N3
(lines 15 to 19) are review-file and test-reader corrections. Verified this
session against `.claude/reviews/S46-sprint-pass-1.md` line 47, pass 4 line
33, pass 5 lines 15 and 25, and pass 6 lines 15 to 19.

All tree facts below were checked at this worktree's HEAD,
`0f6e455843abd6e35ed82b0da1fd1242adba009a`, branch `work/s48-design`, on
2026-11-14. The command is named beside each claim. Design round 3 re-ran
every command its changed facts rest on. The pinned cornerstone 5.8.2 tree is
installed at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs`
and every cornerstone citation below is from that tree, read this session.
Both `@cornerstonejs/tools/package.json` and `@cornerstonejs/core/package.json`
carry `"version": "5.8.2"`.

## Lead amendment after design round 2

The independent confirmation of round 2 found 3 defects, 9 smells and 7
nitpicks. It confirmed D1 (AC1 RED today by trace), D2 (twelve call sites),
every D4 luminance and window value (18.596, 117.65, centre 68.123, width
99.054, and the three wrong alternatives), that cornerstone's GPU colour render
applies one window to all three channels so D-29 per-channel LINEAR with one
pair is equivalent, D5, S3, S4, S6, AC3, the S1 reasoning and the tiers. The
coordinator's rulings for this round, each with what this revision does:

- **DEF1, the stride-4 arm is cornerstone's CPU path only.** The default GPU
  path loads with `useRGBA` false (`StackViewport.js` 1551), so a colour
  frame's scalar data is three bytes per pixel (`createImage.js` 156 to 159),
  and `getLuminanceFromRegion` still steps four. On the 2 by 2 rgb-region
  fixture cornerstone's own default path reads misaligned bytes and ends with
  a NaN window, reproduced numerically this session and shown under Normative
  source. The oracle renders on that GPU path. Applied: the transcription is
  restated per path, a named-difference paragraph lands under Parity, and the
  README sentence names the CPU rendering path. **D4 stands**: Ocelli's
  luminance values match cornerstone's CPU-path values on this fixture, and
  the GPU path's NaN is a defect of cornerstone's, not a target for Ocelli.
- **DEF2, the three tests that build mismatched frames are named and
  disposed of.** `image_cache.rs` 99 to 101 and 278 to 281, and
  `construct.rs` 337 to 340. Applied: each has a disposition under Approach
  item 11, and `test ocelli-cache` and `test ocelli-volume` staying green
  with the rewritten rows is their evidence. The test helpers' error types
  are updated because `ShapeRejection` does not convert from `PixelError`,
  and `ShapeRejection` derives `Debug`.
- **DEF3, LEAD RULING on order.** F-279 lands before F-248 and F-263 on
  `measure.rs` and `page.html`, and after F-274 (D3 stands). F-248's plan is
  being told that its colour refusal rationale must not rest on
  `region_extent`'s refusal, which this story deletes. Applied: the
  concurrent-writer list under Dependencies is corrected to the ruled set and
  the order is stated.
- **SM1, the AC2 greys are pinned and the helper claim is corrected.** The
  greys per row are `[0, 4, 30]` and `[255, 212, 82]`, recomputed this
  session from `((x - 67.623) / 98.054 + 0.5) * 255` with the pipeline's own
  `round_ties_even` byte rule and confirmed. There is no C.11.2.1.2.1 helper
  in colour.mjs, the greys there are literal hand values, and AC2 now says
  that. The fixture is symmetric, so its mean equals its mid-span and the
  control says nothing about F-213's centre divergence, which AC2 now states.
- **SM2, the ICC difference is named.** Cornerstone applies no ICC profile.
  Ocelli's stage 4 RGB is after the profile, D-30, so a profiled image gets a
  different window from the same drag. Named under Parity and in README.
- **SM3, the padding rationale cites the decoder's own value handling.** The
  native Pixel Data value carries the trailing NULL itself:
  `native.rs` 76 to 128 validates at the Value level and 130 to 134 makes the
  per-frame output the unpadded length, `produce.rs` `first_frame` 1618 to
  1636 strips a lone trailing zero, and `unpack`'s source check is
  `stored_pixel.rs` 322 to 326. AC5's "74 views" argument is dropped. The
  unpadded-length decision stands.
- **SM4, the stale sentence is deleted.** "Until F-274 integrates, the same
  edit lands on today's line 7836" is gone. The edit lands inside F-274's
  rewritten body only.
- **SM5, dispositions stated in the ACs.** AC1 and AC2 state the
  library-missing disposition and fail closed. AC4 states the overflow case
  for both word widths.
- **SM6, the undrawable-frame refusal gets a reachable fixture.** The branch
  is reachable and AC8 tests it, with the reachability trace under Problem.
- **SM7, LEAD RULING, the committed tier is checked at admit.** The check
  needs no samples-per-pixel fact on the wire: refuse at admit a commit whose
  sample count is neither the extent's pixel count nor three times it, since
  the session draws only Mono and Rgb shades. The follow-up row is dropped
  because this closes it. A new `SessionError` variant, a test beside
  `commit_stored`, and the excluded-tier sentence removed.
- **SM8, the backlog row amendment is a coordinator action.** The row's
  wording "says by name that it does not apply to a colour frame" is replaced
  by wording that says the tool windows a colour region by luminance. Named
  under Dependencies as a coordinator action, because `docs/sprints/` is not
  this plan's write set.
- **SM9, prose.** The split code span at 331 to 333 and the semicolon at 541
  are gone. This revision is checked by hand for em-dash, en-dash, prose
  semicolon and split code spans, because the plan is untracked and
  `scripts/prose_check.py` reads `git ls-files`.
- **N1, round 1's offset claim was wrong.** The pinned tree has the width and
  centre pair at 196 to 197, the same lines the unpkg copy has. There was no
  offset. `calculateMinMaxMean` 6 to 11 returns the image's global maximum as
  `min` and the global minimum as `max`, swapped, and that is now said where
  the walk is transcribed.
- **N2, the luminance precision is stated.** Cornerstone's per-pixel
  luminance and its sum are f64. Ocelli's stage 4 RGB is f32
  (`color.rs` 36 to 42) and `RegionExtent` is f32 (`measure.rs` 373 to 381),
  so the colour arm sums in f64 and narrows the two extremes to f32 for the
  reply. No exactness is claimed for that narrowing, because an extreme of a
  computed sum is itself a computed sum. The monochrome arm's comment stays
  true, because each of its extremes is one sample.
- **N3, zero contained centres returns `PreviewError::Region`.** Stated in
  the colour arm's contract, matching the monochrome arm's mapping at
  `measure.rs` 437 to 447.
- **N4, one scratch.** The colour arm builds its own local
  `ColourScratch::default()`, the same thing `measure_json` does at
  `measure.rs` 304.
- **N5, the check order and the plane row's buffer length are stated.** The
  constructor checks the description first, then the buffer length, then the
  plane. The plane row's buffer agrees with the description, so only the
  plane check fires.
- **N6, one constant for the undrawable sentence.** The new constant replaces
  the inline string at `page.html` 4790 so both sites share it.
- **N7, tests are not product callers.** The remaining callers of
  `has_icc_profile` and `icc_profile` after this story are the ocelli-dicom
  tests, and that is said as tests, not as product callers.
- **F-274's line numbers moved twice.** The override branch with
  `from: win.from` in F-274's rewritten `copyWindow` is found by grep at
  `.claude/plans/F-274-design.md` line 826 this session, and F-280's own
  cross-reference records the same line. F-274's numeric branch already
  writes `from: "manual"` at line 843. The one-line change is to line 826
  and does not touch 843.

## Operator decision, 2026-11-14

The operator confirmed colour region windowing through the pinned Cornerstone luminance behavior, with Ocelli's existing region centre/width rule retained. It is not refused merely for colour. The existing named GPU-reference divergence remains explicit.

## Normative source, transcribed

**HLD section 18, the stage table**, `docs/hld/15-lut-chain.md`. Line 27 is
the stage 4 row, quoted exactly:

```text
| 4\. Palette / ICC | Display → RGB | Palette colour LUT, or the display colour pipeline |
```

The paragraph above it, line 20 of the same file:

```text
This is the highest-risk arithmetic in the project. It is specified in DICOM
PS3.3 C.11 and the stages apply strictly in order. Implement it once, in
ocelli-pixel, and let the shader read the parameters — do not let a second
copy of this logic appear anywhere.
```

The once rule is why the palette depths are computed once in `with_icc`
instead of once per pixel, and why the shape check lands on the one
constructor rather than beside every caller.

**HLD section 18.2, the LINEAR formula**, `docs/hld/15-lut-chain.md` lines 44
to 48, quoted exactly:

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
```

The tree's implementation is `apply_window` in
`crates/ocelli-pixel/src/lut.rs` 802 to 819, which computes
`adjusted_center = center - 0.5` and `adjusted_width = width - 1.0` and maps
the middle branch as `((x - adjusted_center) / adjusted_width + 0.5) * range + ymin`.
With centre 68.123 and width 99.054 that is
`((x - 67.623) / 98.054 + 0.5) * 255` between the bounds 18.596 and 116.65,
which is the form AC2's hand values use. The byte rounding is
`byte_from_channel` at `crates/ocelli-render/src/cpu.rs` 1162 to 1171,
`round_ties_even` clamped to the container.

**HLD section 8, memory and cache**, `docs/hld/06-memory-and-cache.md` line
20, quoted exactly:

```text
One budget, three tiers, explicit eviction. Encoded bytes are transient and dropped as soon as a frame decodes. Decoded frames sit in an LRU sized by the caller. GPU textures are their own tier with their own pressure signal, because evicting a texture and evicting a frame have very different costs.
```

**HLD section 20, cache and allocation discipline**,
`docs/hld/17-cache-and-allocation.md` lines 20 to 30:

```rust
pub trait Budgeted { fn bytes(&self) -> usize; }
pub struct Lru<K, V: Budgeted> {
    budget: usize,
    used: usize,
    /* ... */
}
impl<K, V: Budgeted> Lru<K, V> {
    /// Returns the entries evicted to make room, so the caller can emit events.
    pub fn insert(&mut self, k: K, v: V) -> Vec<(K, V)> { /* ... */ }
}
```

And its first two rules, same file lines 33 and 35, quoted exactly:

```text
- **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

- **Decode into caller-provided buffers** — fn decode(&self, src: &\[u8\], out: &mut \[u8\]), never a Vec returned per frame.
```

The second rule is why the shape error hands the caller's buffer back. Note
that the deviation register is a different file from this one:
`docs/hld/DEVIATIONS.md`, line 41 for D-24, line 46 for D-29, line 47 for
D-30.

**HLD section 31, the honesty rule**, `docs/hld/26-differentiating-capabilities.md`
line 74, quoted exactly:

```text
- **Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.
```

**Deviation D-29**, `docs/hld/DEVIATIONS.md` line 46: a colour frame is
windowed and inverted per channel after stage 4 by `ColourWindow` in
`ocelli-pixel`, applying the existing `VoiTransform` with `VoiFunction::Linear`
over `0 ..= 255`, and the initial window of every colour image is width 256
and centre 128 whatever the file says, only LINEAR offered. The tree enforces
it at `examples/folder-viewer/src/colour.rs` 321 to 328, where `draw` refuses
a preset, an index, a series window or a non-LINEAR function with
`PreviewError::ColourNotApplicable`, and at page.html 7369, where
`dragWindow` seeds a colour image at centre 128, width 256, LINEAR
(`dragWindow` spans 7364 to 7375, read this session).

**Deviation D-30**, `docs/hld/DEVIATIONS.md` line 47: after F-240 a matrix and
tone-curve profile is applied, and only a profile outside the subset is drawn
without it, with the page naming the profile kind. The presence test is "the
element alone, whatever its length, because the claim it supports is 'this
file asked for colour management and did not get it'"
(`crates/ocelli-dicom/src/frame_open.rs` lines 457 to 464, read this session,
and pinned by `crates/ocelli-dicom/tests/frame_open.rs` lines 1258 to 1273).

**cornerstone3D 5.8.2, the colour region path, per rendering path.** All five
files are from the pinned tree named in the header, quoted with its line
numbers. The round 1 claim of a one-line offset between copies was wrong, as
N1 records: the pinned tree has the width and centre pair at 196 to 197.

- `tools/dist/esm/utilities/voi/windowlevel/getLuminanceFromRegion.js`. Lines
  6 to 16 are the colour arm. Line 9 is the stride,
  `spIndex = ((row + y) * imageData.columns + (column + x)) * 4`. Lines 10 to
  12 take red, green and blue, and line 13 is the conversion,
  `luminance[index++] = 0.2126 * red + 0.7152 * green + 0.0722 * blue`. Line
  2 makes `luminance` a plain array, so its values are f64, and the sum in
  `calculateMinMaxMean` is f64 too. Lines 17 to 26 are the greyscale arm.
- `tools/dist/esm/utilities/voi/windowlevel/calculateMinMaxMean.js`. Lines 3
  and 4 initialise `min = globalMax` and `max = globalMin`, each the other
  one, and lines 6 to 11 return exactly that pair with their mid-point as the
  mean when there are fewer than two pixels. **The returned `min` is the
  image's global maximum and `max` is the global minimum, swapped.** Lines 13
  to 18 walk the luminance list and line 22 returns `mean: sum / numPixels`.
- `tools/dist/esm/tools/WindowLevelRegionTool.js`. `applyWindowLevelRegion`
  starts at line 171. Line 191 builds `pixelLuminanceData` with
  `getLuminanceFromRegion`. Line 192 calls `calculateMinMaxMean`. Line 196 is
  the width,
  `Math.max(Math.abs(minMaxMean.max - minMaxMean.min), this.configuration.minWindowWidth)`,
  with `minWindowWidth` defaulting to 10 at line 17. Line 197 is the centre,
  `minMaxMean.mean`. Line 207 builds `voiRange` from that pair and the
  viewport's own VOI LUT function, one range for the image.
- `tools/dist/esm/utilities/voi/windowlevel/extractWindowLevelRegionToolData.js`.
  Lines 27 to 33, `extractImageDataStack`: `scalarData` from
  `viewport.getImageData()` (line 29), `minPixelValue` and `maxPixelValue`
  from it (line 30), and `color` from `viewport.getCornerstoneImage()`
  (line 33). The colour flag selects the stride-4 arm above.

**Which scalar data that walk reads depends on the rendering path.**

- The CPU load path sets `useRGBA: true` (`core/dist/esm/RenderingEngine/StackViewport.js`
  line 1496, inside `_loadAndDisplayImageCPU`, which starts at line 1414), so
  the image's scalar data is one RGBA quadruple per pixel and the stride-4
  walk at `getLuminanceFromRegion.js` line 9 is correct on that path.
- The default load path sets `useRGBA: false`
  (`StackViewport.js` 1549 to 1561, `getLoaderImageOptions`, the false at
  line 1551). With that option the dicom-image loader builds the colour
  frame's data as
  `new Uint8ClampedArray(3 * imageFrame.columns * imageFrame.rows)`
  (`dicom-image-loader/dist/esm/imageLoader/createImage.js` lines 156 to
  159), three bytes per pixel. `getImageDataGPU` (`StackViewport.js` 573)
  returns that same data through its `scalarData` getter (lines 589 to 591),
  `csImage?.voxelManager.getScalarData()`.
- So on the default path `getLuminanceFromRegion` line 9 steps four bytes
  through a three-byte-per-pixel array. On the 2 by 2 rgb-region fixture
  (twelve bytes, `[10, 20, 30, 200, 100, 50, 10, 20, 30, 200, 100, 50]`,
  columns 2) the four reads are bytes 0 to 2, `(10, 20, 30)`, luminance
  18.596, bytes 4 to 6, `(100, 50, 10)`, luminance 57.742, bytes 8 to 10,
  `(30, 200, 100)`, luminance 156.638, and bytes 12 to 14 of a twelve-byte
  array, `undefined`, luminance `NaN`. `calculateMinMaxMean` over
  `[18.596, 57.742, 156.638, NaN]` propagates `NaN` through `Math.min`,
  `Math.max` and the sum, so it returns `min: NaN, max: NaN, mean: NaN`, and
  the tool's line 196 computes
  `Math.max(Math.abs(NaN - NaN), 10)`, which is `NaN`. **Cornerstone's
  default path ends this fixture with a NaN window.** The four reads and the
  NaN were reproduced by running the two functions' own expressions over the
  fixture's array this session.
- The oracle renders on that default path: `tools/oracle/page/app.mjs` calls
  `coreInit()` at line 268 with no CPU mode, and its run record carries
  `useCPURendering: getShouldUseCPURendering()` at line 315.
  `docs/lld/oracle.md` lines 1210 to 1211 record the observed run as
  `effectiveRenderBackend: gpu` and `useCPURendering: false`.

So the behaviour F-279 implements is the one the CPU path defines: convert
every pixel in the rectangle to one luminance value with Rec. 709 weights,
take the luminance min and max, and apply one window. The GPU path is
cornerstone's own defect on this fixture, named under Parity, not a target
Ocelli matches. The mean centre and the width floor remain the two
divergences from Ocelli's region rule that F-213's plan already records
(`.claude/plans/F-213-design.md` lines 88 to 92 and open question 3), and
this story does not claim or change that rule. The rgb-region fixture is
symmetric, so its mean equals its mid-span and the AC2 control cannot
distinguish the two centre rules either way.

**PS3.3 and PS3.5.** No copy of either part exists in the repository or on
this machine's path, so no sentence of either is quoted here. The stored
sample count rule this story relies on is transcribed in the tree's own words
at `crates/ocelli-pixel/src/stored_pixel.rs` lines 127 to 135, which name
PS3.3 C.7.6.3.1.2's subsampled chroma pair and the `Rows * Columns * 2`
length, and at `crates/ocelli-codec/src/native.rs` lines 298 to 302, which
name the same section for the raw decoder's two-samples-per-pixel arm. The
arithmetic itself is `sample_count` at `stored_pixel.rs` 289 to 303 and the
native multiply at `native.rs` 300 to 307. `StoredPixelDescription::unpack`
requires the destination to be exactly the sample count
(`stored_pixel.rs` 316 to 320) and the source to be the sample count times
the container bytes (322 to 326), which is the decode contract a
`DecodedFrame` buffer must satisfy, and the plan's decision that the decoded
buffer is the unpadded length rests on that contract rather than on a reading
of PS3.5. The padding is carried by the native Pixel Data value itself:
`crates/ocelli-codec/src/native.rs` 76 to 128 validates the whole Value,
including the OB trailing NULL at lines 119 to 125, and lines 130 to 134 make
the per-frame decoder output `frame_bits / 8`, the unpadded length.
`tools/oracle/src/produce.rs` `first_frame` 1618 to 1636 strips a lone
trailing zero byte the same way. The sentence that an encapsulated JPEG
YBR_FULL_422 frame decodes to three samples per pixel is keyed to PS3.5 8.2.1
by name and is stated as a citation the tree makes, not a text this session
read.

## What the specification does not cover

The HLD names no folder viewer sentence, no region tool behaviour at all, no
lookup count and no decoded shape check. Every decision below is this plan's,
made under the constraints the cited source does set:

1. **The copied label's word.** D1's ruling gives it: `manual`, the word the
   page's own W/L drag commit already writes (`page.html` 5334,
   `from: "manual"`), so no new word enters `windowWord`'s vocabulary
   (4747 maps everything not `region` to `manual`). F-274's numeric branch
   already writes `manual` at its line 843, so the edit is one branch's one
   field.
2. **The luminance input domain.** Cornerstone reads `imageData.scalarData`,
   the colour image's own bytes. Ocelli's page never holds pixels, so the
   corresponding value the server can compute from is the stage 4 display
   RGB the colour recipe maps, the same domain `colour_statistics` already
   collects for ROI statistics on colour (`measure.rs` 656 to 721) and the
   same domain the D-29 colour window applies to. That is a design decision,
   and it is the only domain the process can compute without moving pixels.
3. **Where the luminance is computed.** In the local process's region walk
   (`measure.rs`), because `fetchRegion` already posts the rectangle there and
   the page derives the window from the returned pair with the library's
   `windowRegion`, exactly as the monochrome route does today
   (`page.html` 4934 to 4948 and `serve.rs` 2202 to 2243).
4. **The luminance precision.** N2's ruling: the per-pixel fold is
   `f64::from` of each f32 stage 4 channel times the f64 coefficients, the
   running min and max are f64, and the reply narrows them to `RegionExtent`'s
   f32. The f32 shortest round-trip text of the fixture's extremes is
   `18.596` and `117.65`, so the JSON the control asserts carries the hand
   values. No exactness is claimed for the narrowing.
5. **Padding on the colour arm.** Not excluded. Cornerstone's luminance walk
   reads every pixel in the rectangle, and `colour_statistics` pushes every
   contained pixel with `padding_excluded: 0` (`measure.rs` 709). The
   monochrome arm's padding exclusion is a modality-value rule and colour
   frames have none.
6. **The colour arm's count.** The pixel centres inside the rectangle, the
   same count `colour_statistics` reports, rather than the monochrome arm's
   padding-excluding count.
7. **The shape error's shape.** `ocelli-cache` has one error precedent,
   `HandoffError::Length { expected, actual }` (`image.rs` 138 to 141). The
   new refusal follows it, adds a named plane-dimensions variant, and returns
   the caller's buffer beside the reason, because HLD 20's rule is that a
   caller's buffer is not thrown away.
8. **The committed tier's rule.** SM7's ruling gives it: the admit check
   accepts a commit whose sample count is the extent's pixel count or three
   times it, because the session's two shades are Mono and Rgb
   (`session.rs` 54 to 63, drawn at 964 to 986 and read at 1168 to 1169),
   and refuses everything else. No wire field is added.
9. **The oracle stop reasons.** The two `produce_current` call sites need
   names for errors that today cannot arise but must be handled. Named under
   Scope.
10. **How the once-ness of the depths is evidenced.** A behavioural test
    cannot distinguish a cached depth from a per-pixel recompute of the same
    pure function, so the evidence is a cache-population test plus a stated
    review-only claim, not a pretended measurement.

## Problem and reproducer

**Item 1, a linked region window keeps its region label, and the story wants
it dropped.** S46 review pass 1 line 47, verbatim: "N1 a linked region window
keeps its region label". The story restates the defect as the drop: the region
was measured on the source cell's pixels, so the word is false on the target.
Reproducer: window.mjs's folder fixture, layout 2 by 1, the window link on,
cell 1 and cell 2 on two different CT images of the CT series, region tool,
drag columns 8 to 24 in cell 1. Cell 1 commits `WW 840  WL -380` with the word
`region` (`applyRegion`, page.html 4981, `from: "region"`). The copy at 7836
assigns each shown same-kind target
`{ center: win.center, width: win.width, fn: win.fn, from: win.from }` and
repaints it through `showIndex` (7841), so cell 2's corner, painted by
`paintOverlays` (4412 to 4417) and tile labels (3946) through `windowWord`
(4744 to 4755), ends `region` (4747) on an image whose pixels the rectangle
never touched. The link is off by default (`page.html` 1414,
`const links = { scroll: false, window: false, zoom: false }`), which is why
no existing control saw it: `observeWindows` never turns the link on before
its region drag. Expected after the fix: cell 2 ends `manual`. Today:
`region`.

**Item 2, a region window on a colour frame is silent.**
`applyRegion` begins with the guard at `page.html` 4956 to 4957,
`const image = currentImage(vp);` then
`if (!image || !image.info.monochrome) return;`, verified with
`sed -n '4955,4958p'`, and the local process refuses colour regions too
(`measure.rs` 424 to 426, `PreviewError::ColourNotApplicable`). Cornerstone
5.8.2 does neither on its CPU path: it converts the region to luminance and
windows it, transcribed above. Reproducer: colour.mjs's `rgb-region` fixture
(`colour.mjs` line 141, a 2 by 2 RGB image with `samples` and `rgb` both
`[...RGB, ...RGB]`, `RGB` being `[10, 20, 30, 200, 100, 50]` at line 28),
region tool, drag over the image. Expected after the fix: the window derived
from per-pixel luminance, centre 68.123 and width 99.054 by the hand
computation under AC2, applied to all three channels, the corner ending
`region`. Today: nothing is shown and nothing changes, which is the defect
the S46 pass 1 line names: "N2 the region tool is silent on colour".

**Item 3, the palette ICC arm repeats work per pixel, and the recipe's
profile read looks the element up twice.**
`crates/ocelli-pixel/src/color.rs` lines 812 to 825 is the literal palette
ICC arm of `ColorTransform::pixel`: for each pixel it calls
`palette_icc_depths(palette)` (line 825, the function at 867 to 871) to name
the depths the profile normalises by. `with_icc` already computes exactly
those depths once per frame at color.rs 682 to 699 (the palette arm of the
`depths` match is line 686). S46 pass 1 line 47 names it: "N3 the palette ICC
arm repeats a lookup". The story's restatement is that the arm looks its
profile up once. Beside that, the held recipe's profile read looks the same
element up twice: `examples/folder-viewer/src/colour.rs` lines 78 to 84,
verified with `sed -n '78,84p'`:

```rust
pub(crate) fn read_profile(metadata: &MetadataSet) -> (IccStatus, Option<IccProfile>) {
    if !has_icc_profile(metadata) {
        return (IccStatus::Absent, None);
    }
    let Some(bytes) = icc_profile(metadata) else {
        return (IccStatus::NotApplied("malformed"), None);
    };
```

`has_icc_profile` is `metadata.get(ICC_PROFILE).is_some()`
(`frame_open.rs` 465 to 466) and `icc_profile` is
`match metadata.get(ICC_PROFILE)?.value()` (479 to 480). One call to
`read_profile` looks the same element up twice.

**Item 4, ContentId trusts the caller's sample shape.**
`DecodedFrame::new` is infallible (`crates/ocelli-cache/src/image.rs` lines
253 to 258, verified with `sed -n '253,258p'`):

```rust
pub fn new(description: StoredPixelDescription, plane: ImagePlane, samples: Vec<u8>) -> Self {
    Self { description, plane, samples }
}
```

A frame whose sample buffer length disagrees with its own description is
assembled without refusal, admitted by `ImageCache::insert` under its
`ContentId` (`image.rs` 582), and served by `ImageCache::get` as a hit,
because the decoded lookup matches only `content`, `description` and `plane`
(`image.rs` 707 to 719). The disagreement surfaces later, at
`StoredPixelDescription::unpack`'s `SourceLength` refusal
(`crates/ocelli-pixel/src/stored_pixel.rs` 322 to 326), after the frame is
counted resident and charged to the budget. The plane's dimensions are
likewise never compared with the description's. S46 pass 1 line 47 names it:
"N4 ContentId trusts the caller's sample shape".

**Item 5, the committed tier admits any sample count.** The session's
`cache_committed_frame` (`crates/ocelli-wasm/src/session.rs` 393 to 406)
clones `self.stored_samples` into a `CommittedFrame` with
`meta.columns` and `meta.rows` and no check that the count is the extent's
pixel count or three times it. `CommittedFrame::new` is infallible
(`image.rs` 300 to 308). The only shape check is at draw,
`accept_committed_layout` (session.rs 1160 to 1171) through
`CpuRaster::accept_mono_source` and `accept_rgb_source`
(`crates/ocelli-render/src/cpu.rs` 438 to 447 and 456 to 469). A commit whose
count is neither of the two draw shapes is resident until a draw refuses it.
This is the S1 gap round 2 excluded and SM7's ruling now closes.

## Scope, API and compatibility

**In scope.** Seven repairs and their permanent tests:

1. The linked region window's label: one line inside F-274's rewritten
   `copyWindow` in `examples/folder-viewer/src/page.html`. In F-274's shape
   the override-copy branch found at `.claude/plans/F-274-design.md` line 826
   becomes
   `vp.overrideWindow = { center: win.center, width: win.width, fn: win.fn, from: "manual" };`.
   The source keeps `from: "region"` and its own corner word. F-274's
   `shown` branch at line 843 already writes `manual` and is not touched.
2. A region window on a colour frame, through luminance:
   `examples/folder-viewer/src/measure.rs`'s `region_extent` gains a colour
   arm that maps the region's rows through the existing `map_band` and
   returns the least and greatest per-pixel luminance
   `0.2126 * r + 0.7152 * g + 0.0722 * b` over the recipe's stage 4 RGB,
   with `count` the contained pixel centres, and page.html's `applyRegion`
   lets colour frames through to the same fetch, derive and commit route the
   monochrome tool uses. The commit is one pair through `chooseWindow`, which
   the D-29 colour route applies to all three channels.
3. One element lookup in `read_profile`, via one new accessor in
   `crates/ocelli-dicom/src/frame_open.rs` beside the two existing ones.
4. The palette depths computed once: a private field on `ColorTransform`,
   set by `with_icc` from the depths it already computes at color.rs 682 to
   699, read by `pixel`'s palette ICC arm (color.rs 812 to 825) instead of
   calling `palette_icc_depths` per pixel.
5. A checked `DecodedFrame::new` in `crates/ocelli-cache/src/image.rs`,
   refusing a sample length that disagrees with the description, a
   description that admits no frame at all, and a plane whose dimensions
   disagree with the description's, returning the caller's buffer with the
   reason.
6. A committed-tier admit check in
   `crates/ocelli-wasm/src/session.rs`'s `commit_current_frame` (304 to 333):
   after the ticket, bulk, length and viewport checks and before
   `remember_frame`, refuse with a new `SessionError::Shape` unless the
   outstanding buffer's sample count is the extent's pixel count or three
   times it. The extent's pixel count is
   `u64::from(meta.columns) * u64::from(meta.rows)` and the sample count is
   the buffer length divided by four, because `remember_frame` (703 to 720)
   is the one converter and it takes four bytes per `Stored`. A buffer whose
   length is not a multiple of four is neither shape and refuses. Nothing is
   cached, nothing is drawn from, and the error surfaces through the
   existing `Result` the way `SessionError::Length` does today.
7. The two `tools/oracle/src/produce_current.rs` call sites updated with
   named stop reasons.

**Public signatures.**

- `DecodedFrame::new` becomes fallible:

  ```rust
  /// Why a `DecodedFrame` was refused, with the caller's buffer returned.
  ///
  /// HLD section 20's rule is that a caller's buffer is not thrown away,
  /// so the samples move back out unmodified for reuse.
  #[derive(Debug, PartialEq, Eq)]
  pub struct ShapeRejection {
      /// What refused the frame.
      pub error: ShapeError,
      /// The buffer the caller passed, returned unmodified.
      pub samples: Vec<u8>,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum ShapeError {
      /// The sample buffer is not the length the description implies.
      Length { expected: usize, actual: usize },
      /// The description admits no frame at all, so no buffer can agree
      /// with it: an odd column count on a subsampled layout, PS3.3
      /// C.7.6.3.1.2, or a count or container multiply above `usize`.
      Description(PixelError),
      /// The plane's dimensions do not name the description's grid.
      PlaneDimensions {
          /// The description's rows and columns.
          expected: ImageDimensions,
          /// The plane's rows and columns.
          actual: ImageDimensions,
      },
  }
  ```

  with

  ```rust
  pub fn new(
      description: StoredPixelDescription,
      plane: ImagePlane,
      samples: Vec<u8>,
  ) -> Result<Self, ShapeRejection>;
  ```

  The checks run in this order, N5: `description.sample_count()` first,
  because the expected length derives from it and it refuses
  `SubsampledChromaAlignment` and `LengthOverflow` before any comparison
  (`stored_pixel.rs` 289 to 303), then
  `sample_count()?.checked_mul(usize::from(bits.bits_allocated() / 8))`
  against `samples.len()`, then the plane comparison
  `plane.dimensions() == description.dimensions`. `StoredBits::new` accepts
  only 8, 16 or 32 Bits Allocated (`stored_pixel.rs` 182 to 184), so the
  divisor is exact and the multiply is the only unchecked step. On wasm32 the
  `u32::MAX` extent refuses inside `sample_count` itself, because
  `usize::try_from` keeps the value and the first `checked_mul` of rows and
  columns overflows a 32-bit `usize`. On 64-bit the same extent passes
  `sample_count` and reaches the constructor's own `checked_mul`, where
  4,294,967,295 squared times 4 exceeds `u64::MAX`. Both word widths are
  stated in AC4. `PixelError` is already `Clone, Copy, Debug, PartialEq, Eq`
  (`crates/ocelli-pixel/src/error.rs` lines 5 to 6, verified) and
  `ocelli-cache` already names `ocelli-pixel` types in its public signatures
  (`image.rs` line 33). `ImageDimensions` carries `Clone, Copy, Debug`,
  `PartialEq` and `Eq` (`image_plane.rs` 101 to 104).
- One new `SessionError` variant in `crates/ocelli-wasm/src/session.rs`
  beside `Stale`, `Length`, `Viewport` and `Selection` (session.rs 39 to 46):

  ```rust
  /// The committed samples are neither one nor three per pixel of the
  /// committed extent, so no draw of the session's two shades can read them.
  Shape,
  ```

  `SessionError` is already `Debug, Clone, Copy, PartialEq, Eq`.
- One new accessor in `ocelli-dicom`, exported beside the other two
  (`lib.rs` 44 to 48):

  ```rust
  /// The `(0028,2000)` element itself, present or not.
  pub fn icc_profile_element(metadata: &MetadataSet) -> Option<&MetadataElement>;
  ```

  `has_icc_profile` and `icc_profile` stay public and unchanged. After this
  story their only remaining callers are the ocelli-dicom tests at
  `crates/ocelli-dicom/tests/frame_open.rs` 1258 to 1273, which are tests
  and not product callers. `has_icc_profile` stays because it is D-30's
  named presence test.
- `ColorTransform` gains a private depths field. No public signature moves,
  and `with_icc`'s and `pixel`'s signatures are unchanged.
- No TypeScript signature changes. `windowRegion` in
  `packages/core/src/manipulation.ts` lines 60 to 90 is untouched, and the
  colour region uses it exactly as the monochrome one does.

**The colour refusal that remains, named.** `applyRegion` refuses by name
only a frame that is neither monochrome nor colour, that is, a frame
`drawable` (`page.html` 2947 to 2949) rejects, before any request, with the
existing wording "This image has no window to set." The wording becomes one
constant defined beside `WINDOW_HINT` at page.html 1116 and used at both
sites, the new guard and today's inline string at page.html 4790, N6. A
colour frame whose recipe the process cannot build is refused by the reply's
own message: the held frame's recipe error propagates from `region_extent`
through `region_route`'s `error_reply` (`serve.rs` 2223 to 2243), and
`fetchRegion` puts that text in the sentence (`page.html` 4972). A region of
one value keeps the existing `ONE_VALUE` notice (`page.html` 1119, 4976 to
4978). No colour case refuses with a special sentence, because every
drawable colour frame accepts one window over all three channels.

**Compatibility.** Every `DecodedFrame::new` caller is in this workspace.
Verified with `grep -rn 'DecodedFrame::new' crates examples tools`: twelve
call sites. Seven are the `ocelli-volume` test constructors
(`assembly.rs` 38, 323 and 514, `construct.rs` 33 and 392, `levels.rs` 142,
`tilted.rs` 30), one is `crates/ocelli-viewport/tests/scroll.rs` line 39, one
is `crates/ocelli-cache/tests/image_cache.rs` line 68, one is the product
site `examples/example-server/src/tilt.rs` line 98, whose 3 by 4 16-bit
synthetic buffer of 24 bytes already agrees with its description
(`tilt.rs` 86 to 99, read this session), and two are
`tools/oracle/src/produce_current.rs` 767 and 825. The two volume sites that
pass `vec![0_u8; 36]` (`construct.rs` 392, `assembly.rs` 514) are three
samples per pixel over twelve pixels and agree. No wasm or TS surface
carries `DecodedFrame`: `crates/ocelli-wasm/src/session.rs` caches
`CommittedFrame` values, and the committed tier gets its own check in item 6
rather than this constructor.

**Refusal policy.** The shape refusal builds nothing, admits nothing and
emits no cache event, unlike `Admission::Refused`, which is an insert
outcome for an entry the budget cannot hold. Here nothing reaches insert at
all, so nothing is charged, staged or half-admitted. The committed-tier
refusal happens before `remember_frame`, so no bad `stored_samples` is
staged, and before `cache_committed_frame`, so nothing is inserted. The
colour refusal for an undrawable frame changes no window state and issues no
`/region` request. A refused profile keeps the colour stage's own route byte
for byte, as D-30 already states.

**Defaults.** None change. The region tool keeps the function already shown
(`page.html` 4980, `knownFunction(dragWindow(vp).fn)`), which on a colour
frame is LINEAR because the colour route offers only LINEAR (D-29) and
refuses the rest (`colour.rs` 321 to 328). The colour initial window stays
256 and 128.

**Explicit non-goals.**

- The window link's numeric copy content. F-274 owns sending the numeric
  window and integrates before this story. Only the `from` word of the
  override-copy branch is this story's.
- F-280's one window-change entry point. Every window setter this story
  touches is in F-280's declared scope, and this story must not pre-empt it.
- `inspect_json`'s icc fields. They are written for non-colour frames too
  (`preview.rs` 3617 and 3631, read this session) and stay as they are.
- The palette ICC arm's GPU route. `ColourLut::palette` refuses a frame
  under an accepted profile today (`crates/ocelli-render/src/colour.rs`
  146 to 166, verified with grep) and stays refused.
- The showcase viewer. F-245 owns it and is in progress.
- The region rule itself. The mid-span centre, the span-0 refusal and the
  missing width floor are F-213's recorded divergence from cornerstone's
  mean centre and floor of 10, and this story derives the colour window by
  the same Ocelli rule rather than changing it.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Region tool drag end, `onPointerUp` mode `wlregion` (`page.html` 5345 to 5348) | `applyRegion` (`page.html` 4955) | Active viewport, current image, before the choice bump | Monochrome frame, today's route unchanged. Colour frame, the same route, the reply carrying luminance extremes. Frame neither, the pinned sentence, no request |
| `POST /region` (`serve.rs` 567, 2211) | `region_extent` (`measure.rs` 420) | One held frame, the rectangle's closed pixel centres | `{"min":..,"max":..,"count":..}`, luminance extremes for colour, modality extremes for monochrome |
| Colour region walk | `map_band` and `ColourScratch` (`colour.rs` 285 to 311), already the ROI colour path | Band-wise, bounded by `BAND_PIXELS` (65,536, colour.rs 177) | Stage 4 display RGB per pixel, luminance folded in f64 from the f32 channels |
| `applyRegion` commit (`page.html` 4981) | `chooseWindow` (`page.html` 4814), then `copyWindow` (F-274's rewrite) | One pair, function already shown, per-channel application by D-29 | Source corner ends `region`, the colour greys change under one window |
| Linked target after the copy | `copyWindow`'s override branch (F-274 line 826), `from: "manual"` | Only shown same-kind targets | The target's corner ends `manual`, its own grey fetched with the copied pair |
| Corner paint, `paintOverlays` (4412 to 4417) and tile labels (3946) | `windowWord` (4744) | Reads the viewport's own state against the image being painted | `region`, `manual`, the preset name, the file label, or the fallback numbers |
| Colour recipe build, per frame decode (`finish_decode`, `preview.rs` 992 to 1036) | `ColourRecipe::new` (`colour.rs` 123 to 169) and `read_profile` (78) | One `MetadataSet` per frame decode, profile parsed once per read | Same three-way `IccStatus`, one element lookup instead of two |
| Palette pixel with a profile | `ColorTransform::pixel` palette arm (color.rs 812 to 825) | Depths from the private field set by `with_icc` (682 to 699) | Byte-identical output, the depths computed once per frame |
| Decoded tier admission, `ImageCache::insert` (`image.rs` 582) | `DecodedFrame::new` (image.rs 253), now checked | Budgeted admission, events per D-24 | A disagreeing shape is refused before any admission, no event, nothing charged, the buffer returned |
| Committed tier admission, `commit_current_frame` (`session.rs` 304 to 333) | The new `SessionError::Shape` check | One bulk slot per session, `FrameMeta` carrying the extent | A commit whose count is neither shape refuses before `remember_frame`, nothing cached, the shell sees the error |
| Oracle candidate production, `produce_current.rs` 767 and 825 | `DecodedFrame::new`, now checked | Volume placement and the decoded slice | A named stop reason instead of a compile error, and no change while every corpus frame agrees |
| Volume assembly, `SliceEvidence::new` (`crates/ocelli-volume/src/lib.rs` 106 to 108) | The `DecodedFrame` it is handed | No change, the frame it receives can no longer disagree | Unchanged replies |

Unchanged consumers affected by changed providers: `tilt_reply` in
`examples/example-server/src/tilt.rs`, which constructs the only product
`DecodedFrame` and whose buffer and plane already agree (tilt.rs 86 to 99).
The scan JSON's field values are pinned by
`examples/folder-viewer/tests/preview.rs` 8529 and the ICC tests at 8690 and
8752. Units, rounding and selection ownership do not move. The window's
numbers stay the local process's. The corner word stays the page's own
label, read from viewport state. The luminance is unitless display
arithmetic over 0 to 255, the same units the D-29 colour window applies.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Region drag ends on a colour frame (`applyRegion`, any window state) | `pointerup` with `drag.region.a` and `.b` set | The bump at 4958, the library load, `POST /region` answered from the colour walk, `windowRegion` derives one pair, `chooseWindow` commits it and `copyWindow` propagates it | A frame neither monochrome nor colour is refused before the bump with the pinned sentence. A recipe the process cannot build arrives as the reply's message through `setWindowNotice` (4972). A superseded `still()` at 4966 and 4974 leaves the previous state |
| Region drag ends on a monochrome frame (today's behaviour, restated) | same | Unchanged: extent, derive, commit `from: "region"`, copy | As today, per F-213 and the pass 3, 4 and 6 repairs |
| Region drag ends on an undrawable frame (`applyRegion`, reachable only after the cell drew another image, see AC8) | same | The pinned sentence through `setWindowNotice`, no request, no bump | The shown fault and the "Window not applicable" corner word (4420) are unchanged |
| Linked target after the copy (F-274's `copyWindow`, override branch at its line 826) | The copy assignment | `overrideWindow` with `from: "manual"`, `activePreset` null, `windowIndex` 0, own `windowChoice` bumped, repaint | A target of another kind is skipped and keeps its own window, per F-209 AC19's rule |
| Colour recipe build, per frame decode | `ColourRecipe::new` with the frame's own description and decoder facts | Same recipe as today, one profile element lookup, depths cached at `with_icc` | A profile outside the subset keeps device RGB and is named, D-30, unchanged |
| `DecodedFrame::new` with a buffer that disagrees | The constructor call | `Err(ShapeRejection { error: Length { expected, actual }, samples })`, the buffer returned | Nothing is built, nothing admitted, no event, no budget charge, unlike `Admission::Refused`, which is an insert outcome |
| `DecodedFrame::new` with an unstorable description | The constructor call | `Err` with `Description(PixelError)`, naming `SubsampledChromaAlignment` or `LengthOverflow` | Nothing is built, the buffer returned |
| `DecodedFrame::new` with a plane of other dimensions | The constructor call | `Err` with `PlaneDimensions { expected, actual }` | Nothing is built, the buffer returned |
| `commit_frame` or `commit_selected_frame` with a buffer of neither shape | The commit call | `Err(SessionError::Shape)` before `remember_frame` | No `stored_samples`, no cache insert, no draw state move, the bulk dropped as today's post-take refusals do |

Invariants that span consumers: the decoded tier's lookup answers only for
(content, description, plane) and now every held value also satisfies its own
description's sample length and its plane's grid, so `ImageCache::get` never
serves a frame whose buffer or plane contradicts the metadata it answers
for. The committed tier never holds a frame the session's two draw shapes
cannot read. The window state rules of F-213, the last-choice rules of the
S46 repairs and the copy rules of F-209 and F-274 are unchanged and
re-asserted by the existing controls. The colour window stays one window
over all three channels (D-29), which the region window does not change.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Window override and its corner word | `chooseWindow` on the source, `copyWindow` per target | The viewport record's own `windowChoice` counter, not the object identity | A successful `/preview` trial reply, already the page's commit point | A refused or superseded trial leaves the previous window and the sentence carries the reason. A repeat region drag re-runs the same fetch and commit, and the corner shows the same word |
| The undrawable-frame refusal notice | `setWindowNotice` | The page's one `windowNotice` string | `showSentence` renders it at once | It clears at the next successful window commit (4845) or notice reset (5340, 7607). A repeated drag shows it again. No state to recover |
| A resident decoded frame | `ImageCache::insert` | `FrameKey` beside the `ContentId` of the bytes | Insertion into the `Lru`, events per D-24 | The shape refusal happens in the constructor, before any insertion, so a bad shape cannot be staged, charged or half-admitted. The buffer comes back for reuse. A retry with an agreeing buffer inserts normally |
| A resident committed frame | `cache_committed_frame` | `FrameKey` beside the commit's `ContentId` | Insertion into the `Lru`, events emitted and counters noted | The shape refusal happens in `commit_current_frame` before the cache is touched, so a bad commit leaves the cache and the counters untouched. A retry with an agreeing buffer commits normally |
| The cached palette depths | `with_icc`, once per recipe | The recipe held beside the frame | `ColourRecipe` returned to `finish_decode` | No failure path. A repeated build from the same metadata builds the same recipe, because `read_profile` and `IccProfile::parse` are pure functions of their inputs |
| The parsed ICC profile | `read_profile` at recipe build, before admission (`preview.rs` 992 to 1036) | The recipe held beside the frame | `ColourRecipe` returned to `finish_decode` | A refused profile keeps device RGB by D-30. The same bytes parse to the same refusal, for the same purity reason |
| The oracle's produced frames | `produce_current`'s two constructors | The run's staged tree | The reply written to the run directory | A shape refusal stops the row with its named reason in the run report, the same channel every other producer refusal uses |

Browser or device setters touched: none. No `wgpu` call, no canvas call, no
worker message changes. The page edits are DOM text, one fetch guard and one
copied word. There is no cached settled output whose validity inputs change.
The window grey cache's key inputs are the file serial, the frame, the
window, which is the override's centre, width and function, or the preset
token, or the file window index with the series header, and the invert flag
(`page.html` 3220 to 3226, read this session). None of them moves. `from`
was never part of the key, so a copied region window and its source share
one grey where their pairs agree, and the D1 edit changes no grey at all. A
valid draw, an incompatible request and a valid retry behave as today: an
undrawable frame's drag is refused before any request, the shown image and
window stay, and a retry on a drawable frame runs the normal fetch and
commit path.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | In a 2 by 1 layout with the window link turned on by the control, cell 1 and cell 2 showing two different CT images of the window.mjs folder fixture, a region drag in cell 1 over columns 8 to 24 commits `WW 840  WL -380` in cell 1 with the corner word `region`, and cell 2's corner first line ends `manual` | New control `observeLinkedRegionDropsLabel` plus `linkedRegionDropsLabelProblems` in `examples/folder-viewer/tests/browser/window.mjs`, run by `bin/ocelli.sh gate viewer-browser`. The control turns the link on through `#link` and `#link-window` and asserts it `aria-checked="true"`, in the style of colour.mjs 317 to 321, and sets the two cells by the drag-to-cell pattern of colour.mjs 557 to 562. RED today: cell 2 ends `region`, from `copyWindow` 7836 carrying `from: win.from` into `windowWord` 4747. Library-missing disposition, SM5: the control asserts a served `/region` request and a committed pair, and `windowProblems` treats the `LIBRARY_MISSING` sentence as a pass at window.mjs 194 to 195, so with no library build the control's own assertions fail rather than pass. The control fails closed | Copying `from: win.from` verbatim, today's code, or painting the target's word from `shownWindow` or the file label so it ends neither `manual` nor the copied numbers | integrated, the implementer runs the gate, the reviewer replays the control |
| AC2 | A region drag over the whole `rgb-region` image (2 by 2, RGB rows `[10, 20, 30]` and `[200, 100, 50]` twice) replies `{"min":18.596,"max":117.65,"count":4}` from luminance, derives centre 68.123 and width 99.054, sends ONE window pair on the `/preview` request, and the greys of all four pixels become the luminance window applied to all three channels, `[0, 4, 30]` and `[255, 212, 82]` per row, the corner ending `region` | New assert-style control in `examples/folder-viewer/tests/browser/colour.mjs`, reading the instrumented request headers and the corner line, in the file's existing style. The greys are literal hand values written in the file's own way, as colour.mjs 324 and 336 to 338 write theirs, with the arithmetic in a comment. There is no C.11.2.1.2.1 helper in colour.mjs, SM1. Hand values, recomputed and confirmed this session against `apply_window` (lut.rs 802 to 819) and `byte_from_channel` (cpu.rs 1162 to 1171): per-pixel luminance `0.2126*10 + 0.7152*20 + 0.0722*30 = 18.596` and `0.2126*200 + 0.7152*100 + 0.0722*50 = 117.65`, min 18.596, max 117.65, mid-span centre `(18.596+117.65)/2 = 68.123`, span `117.65-18.596 = 99.054`, and the greys from `((x - 67.623)/98.054 + 0.5)*255` clamped, which gives 0 for 10, 4 for 20, 30 for 30, 255 for 200, 212 for 100 and 82 for 50. The reply carries the f32 shortest round-trip text of the f64 extremes, which is these values, per N2. The fixture is symmetric, so its mean equals its mid-span and this control says nothing about F-213's centre divergence, which stays F-213's recorded divergence. RED today: `applyRegion` 4957 returns silently and `region_extent` 424 to 426 refuses. Library-missing disposition as AC1, SM5 | An unweighted channel mean, which derives centre 68.333 and width 96.667. Rec. 601 weights, which derive centre 71.175 and width 106.05. Per-channel windows, which would send three pairs or window one channel, R centre 105 width 190, G 60 over 80, B 40 over 20. Any of these turns the greys or the request headers wrong | integrated, same gate |
| AC3 | `read_profile` returns the same three-way `IccStatus` for absent, present-and-parsed, present-but-empty and present-but-not-bytes, through one `(0028,2000)` lookup | New unit test module in `examples/folder-viewer/src/colour.rs` beside `read_profile`: a `MetadataSet` with no element gives `(Absent, None)`, `MetadataValue::Bytes` that parses gives `(Applied, Some(_))`, `MetadataValue::Empty` (metadata.rs 294) gives `(NotApplied("malformed"), None)`, and a `Text` or `Tags` payload gives `(NotApplied("malformed"), None)`. The existing ICC suites and `tests/preview.rs` 8529, 8690 and 8752 stay green. The one-lookup count itself is review-only evidence, stated here: the body names `icc_profile_element` once and no other `get(ICC_PROFILE)`, and no behavioural test can count a map lookup | Deriving `Absent` from `icc_profile` alone, which turns a present element projected as words into absent and breaks D-30's element-alone presence test pinned at `frame_open.rs` 1258 to 1273 | implementation |
| AC4 | `DecodedFrame::new` refuses a buffer whose length is not the description's sample count times its container bytes, refuses a description that admits no frame, refuses a plane of other dimensions, and returns the caller's buffer each time, with expected and actual named | New test file `crates/ocelli-cache/tests/shape.rs`, one file, these rows, dimensions written as `ImageDimensions::new(rows, columns)`. `ImageDimensions::new(3, 3)` MONOCHROME2 1 sample 8-bit against a 10-byte buffer is `Err` with `Length { expected: 9, actual: 10 }`, and against 9 bytes is `Ok`. `ImageDimensions::new(2, 4)` YBR_FULL_422 8-bit accepts 16 bytes and refuses 24 with `Length { expected: 16, actual: 24 }` and refuses 8 with `Length { expected: 16, actual: 8 }`. `ImageDimensions::new(4, 3)` 1 sample 16-bit accepts 24 bytes, the tilt shape. `ImageDimensions::new(4, 3)` with a subsampled layout is `Err` with `Description(SubsampledChromaAlignment)`. `ImageDimensions::new(u32::MAX, u32::MAX)` 1 sample 32-bit is `Err` with `Description(LengthOverflow)`, on both word widths, SM5: on wasm32 `sample_count` refuses first, on 64-bit the constructor's `checked_mul` does. A `ImageDimensions::new(2, 2)` description with a plane over `ImageDimensions::new(3, 3)` and an agreeing 4-byte buffer is `Err` with `PlaneDimensions`, the buffer length stated so only the plane check fires, N5. Semantic RED is the mutation control: after the fix, mutate the length comparison to accept `actual <= expected` and the 8-against-16 row goes red, mutate it to accept `actual >= expected` and the 10-against-9 and 24-against-16 rows go red, then restore. The 3 by 3 expected 9 is the unpadded decoded length, per `unpack`'s exact-destination contract (`stored_pixel.rs` 316 to 320), and the even pad is a transfer-layer rule about encoded fragments, which the decoder strips per `native.rs` 130 to 134. No copy of PS3.5 was read this session, so this decision cites the tree's decode contract and says so | Admitting the frame and catching the disagreement later at `unpack`'s `SourceLength`, after the frame is resident and budget-charged, refusing without naming expected and actual, or consuming the caller's buffer on refusal | implementation |
| AC5 | The twelve call sites compile against the fallible constructor, the tilt route still replies, and the oracle's two sites carry named stop reasons, `volume-frame-refused` at 767 and `frame-shape-refused` at 825 | `bin/ocelli.sh check ocelli-cache`, `check ocelli-volume`, `check ocelli-viewport`, `check ocelli-example-server`, `check ocelli-oracle`, `check ocelli-folder-viewer`, `bin/ocelli.sh clippy ocelli-cache`, and `cargo test -p ocelli-example-server`. The comparison verdict is expected not to move: every corpus frame agrees with its own description, because the decode contract `unpack` enforces (`stored_pixel.rs` 322 to 326) and the decoder's own output length is the description's (`native.rs` 130 to 134), so the new refusal fires nowhere, and a new stop reason appearing in a run IS the finding. The padding argument is the decoder's own Value handling per SM3, not a view count | A wrapper that keeps the old infallible `new` beside a new checked form, which fails AC4's test to compile against `DecodedFrame::new` returning `Result`, or a caller `.unwrap()` or `.expect()`, which clippy denies, or a panic in an exported path, which HLD 23 forbids | implementation, then the oracle gate at integration |
| AC6 | The palette depths are computed once, in `with_icc`, and `pixel`'s palette ICC arm reads them from the private field | New unit test in `crates/ocelli-pixel/src/color.rs`'s test module asserting the private field equals the hand-computed depths: a palette whose descriptors declare 16 bits per entry gives `[16, 16, 16]`, and a palette read as 8 bit gives `[8, 8, 8]`, per ruling R1's shift-plus-8 rule. `crates/ocelli-pixel/tests/icc.rs` 922 and 998, which pin palette ICC output byte for byte, stay green. That the per-pixel arm reads the field and not a recompute is review-only evidence, stated here: `palette_icc_depths` is a pure function of the palette, so a per-pixel recompute is behaviourally identical and no behavioural test can distinguish it. No bench subject is added, because the harness's runners drive the wasm module and the viewer, which cannot reach `ocelli-pixel`'s transform directly without a new export | Recomputing the depths per pixel, the hygiene the story names, or caching depths from the wrong source, which the hand-computed assertion catches | implementation |
| AC7 | The page's other window setters, the presets, drag, Reset, series window and the held controls, are unchanged by the page edits, and the monochrome region controls keep their source-cell `region` word | The existing `viewer-browser` controls pass unchanged: `windowProblems` with its region step, `heldRegionThenPresetProblems` (window.mjs 893), `heldPresetDuringDragProblems` (705), `heldPresetThenResetProblems` (723), `observeHeldLoad` (734), F-239's AC28 `linkedWindows` (colour.mjs 297, its CT reset assertion rewritten by F-274 first), and `auto.mjs`, `corners.mjs`, `changed.mjs` and `one-to-one.mjs`'s own assertions | An edit to `applyRegion` or `copyWindow` that moves a choice bump ahead of a refusal or drops a guard the S46 passes added, which the held controls catch because their held request would then commit or refuse wrongly | integrated, the gate |
| AC8 | A region drag on a frame that is neither monochrome nor colour shows the pinned sentence "This image has no window to set." and sends no `/region` request, before the choice bump | New control in `examples/folder-viewer/tests/browser/window.mjs`, with a new undrawable fixture: a synthetic file whose Photometric Interpretation is RGB and whose Samples per Pixel is 1, written by the suite's existing writer with those two fields changed. The scan writes `"monochrome":false,"colour":false` for it, because `monochrome` requires a MONOCHROME photometric with one sample (`preview.rs` 3491 to 3495) and `colour` requires samples to match the space (`preview.rs` 3608 to 3616), and `inspect_json` decodes nothing. The control draws a drawable image in the cell first, selects the undrawable one, region-drags, and asserts the sentence, an empty request list, and an unchanged `vp.windowChoice`. Reachability, verified this session: `showIndex`'s undrawable branch (3092 to 3103) returns before `drawGrey`, and `drawGrey` at 3865 to 3867 is the only assignment of `vp.imageWidth` and `vp.imageHeight`, so they stay stale from the drawn image, `clampedImagePoint` (5438 to 5445) still returns a point, the drag starts at 5188, and `applyRegion` runs at 5347 | Refusing silently, today's shape, caught by the sentence assertion, or showing the sentence for a colour frame, which AC2's control catches because a colour frame must window by luminance, or bumping `windowChoice` before the refusal, caught by the unchanged-choice assertion | integrated, the gate |
| AC9 | A committed frame whose sample count is neither the extent's pixel count nor three times it is refused at admit with `SessionError::Shape`, and commits of both shapes still commit. Checked byte products reject a 2147483648 by 2147483648 extent with an empty buffer on 32-bit and 64-bit hosts | New test in `crates/ocelli-wasm/src/session.rs`'s test module beside `commit_stored` (2450): a 2 by 2 extent with a 20-byte buffer, five samples, is `Err(SessionError::Shape)`, 16 bytes and 48 bytes are `Ok`, and a non-multiple-of-four buffer is `Err(SessionError::Shape)`. The refusal is observed before `remember_frame`: fresh state stays empty. Repeat after a valid published frame, then refuse a malformed replacement through both commit routes, compare prior samples, metadata, cache visibility, generation and visible output unchanged, and retry a valid replacement successfully. The consumed rejected bulk ticket is released exactly once. Include the overflow extent with zero bytes, which must refuse without panic, as the existing `a_mismatched_commit_releases_the_slot_and_keeps_no_bytes` (1685) asserts for `Length`. Semantic RED is the mutation control: after the fix, mutate the new comparison to accept any multiple of four and the five-sample row goes red, then restore | Checking only at draw, today's shape, which leaves the frame resident until a draw refuses it, or refusing a three-samples-per-pixel commit because the check assumes mono, or staging the bad samples before refusing | implementation |

AC1's, AC2's and AC8's RED dispositions are observations on the unedited
page, recorded in the progress notes. AC3 and AC6 say plainly which part of
their claim is review-only evidence rather than a pretended measurement.

## Approach

1. `crates/ocelli-cache/src/image.rs`: add `ShapeError` and `ShapeRejection`
   beside `HandoffError`, make `DecodedFrame::new` return
   `Result<Self, ShapeRejection>`, and run the three checks in the order N5
   states. Update the twelve call sites the grep above names.
2. `tools/oracle/src/produce_current.rs`: map the two results to
   `volume-frame-refused` and `frame-shape-refused`, matching the file's
   existing `map_err(|_| "...")` style at 422, 427 and 431.
3. `crates/ocelli-dicom/src/frame_open.rs`: add `icc_profile_element` beside
   `has_icc_profile` and `icc_profile`, reusing the private `ICC_PROFILE`
   tag at frame_open.rs 64. Export it from `lib.rs` beside the other two
   (line 44 to 48).
4. `examples/folder-viewer/src/colour.rs`: rewrite `read_profile` to one
   `metadata.get` through the new accessor, matching `MetadataValue::Bytes`
   for the parse and every other present value for
   `NotApplied("malformed")`. The `IccStatus` type, its `present`, `applied`
   and `kind` methods and the scan's fields are unchanged.
5. `crates/ocelli-pixel/src/color.rs`: add the private depths field, set it
   in `with_icc` from the `depths` the match at 683 to 692 already computes,
   and read it in the palette arm at 817 to 825. `palette_icc_depths` stays,
   now called once per frame from `with_icc`.
6. `examples/folder-viewer/src/measure.rs`: in `region_extent`, replace the
   colour refusal at 424 to 426 with a colour arm: build a local
   `ColourScratch::default()` as `measure_json` does at 304, walk the
   rectangle's rows band-wise through `rows_per_band` and `map_band` as
   `colour_statistics` does, and fold
   `f64::from(channel) * coefficient` per contained pixel centre into a
   running f64 min and max, `count` the contained centres. The pixel's
   offset in the band is `(row - first) * width + column`, the same offset
   `colour_statistics` computes at measure.rs 686 to 691, and the band
   bounds come from the same `checked_region` the monochrome arm shares.
   Zero contained centres returns `PreviewError::Region`, N3, the same
   mapping the monochrome arm makes at 437 to 447. The reply narrows the two
   f64 extremes to `RegionExtent`'s f32, and its comment states that an
   extreme of a computed sum is a computed sum, so no exactness is claimed,
   N2. The monochrome arm is unchanged.
7. `examples/folder-viewer/src/page.html`: in `applyRegion`, replace the
   4957 guard with one that returns silently only for a missing image, and
   for a frame that is neither monochrome nor colour shows the sentence
   constant, defined beside `WINDOW_HINT` at line 1116 with the exact
   existing wording and replacing today's inline string at 4790, N6, and
   returns before the bump. Colour frames fall through to the existing
   fetch, derive and commit route. In `copyWindow`, set the copied
   override's `from` to `manual` inside F-274's integrated shape, one field
   of the branch at F-274's line 826, leaving the `shown` branch at 843
   alone.
8. `crates/ocelli-wasm/src/session.rs`: add `SessionError::Shape`, and in
   `commit_current_frame` after the viewport check and before
   `remember_frame` refuse unless the outstanding buffer's length is four or
   twelve times the extent's pixel count, using checked `u64` multiplication for both the pixel count and each byte count. Overflow is `SessionError::Shape`, before `remember_frame`. Never compare a wrapped byte count.
9. `examples/folder-viewer/tests/browser/window.mjs`: add
   `observeLinkedRegionDropsLabel`, `linkedRegionDropsLabelProblems` and the
   AC8 control in the file's existing observe and problems pattern, new
   `alone` observations in `main`, and one console line each. Extend the
   `viewer-browser.window` guard entry's `refuses` text in
   `scripts/guards/catalogue.py` to name the new branch, and add a level 1
   probe over the pure problems function in the style of the existing
   `window-stale-grey` probe at catalogue lines 16333 to 16355. The entry's
   `silent` field already states why no scan finds the refusal: examples
   files are not scanned by `scripts/guards/discover.py` (catalogue lines
   16328 to 16331).
10. `examples/folder-viewer/tests/browser/colour.mjs`: add the colour region
    control in the file's assert style. No catalogue entry is added, because
    no entry exists for this file today and `examples/` files are not
    scanned.
11. The three existing tests that build mismatched frames, DEF2:
    `crates/ocelli-cache/tests/image_cache.rs` 92 to 104, where the
    malformed half at 99 to 101 becomes an assertion of the constructor
    refusal with expected 524,288 and actual 100, because the buffer report
    it asserts is now the refusal's field. The second site,
    `crates/ocelli-cache/tests/image_cache.rs` 265 to 284, has the 251-byte
    frame at 278 to 281 replaced by an agreeing frame above the 250 budget,
    for instance `make_frame(10, 13, 16, vec![0_u8; 260])`, so
    `CacheEvent::Refused` still fires from the budget and the shape is
    sound. The third, `crates/ocelli-volume/tests/construct.rs` 328 to 350,
    has its 3-byte frame at 337 to 340 removed, because it can no longer be
    built, so the test moves to the reachable refusal: `Volume::assemble`
    with agreeing frames, then a direct `place` of a wrong-length slice
    asserting `SliceSizeMismatch`, the branch at lib.rs 641 to 645. `decode_container`'s three
    `SliceSizeMismatch` branches at lib.rs 785, 795 and 816 become untested
    defence through any public route, because `prepare` refuses
    `InconsistentDimensions` when frames disagree, `place` checks the
    length before writing, and the store therefore only ever holds slices
    of the grid's own length. That is stated in the test file's comment.
    The helpers `make_frame` and `frame` return a test-local error
    combining `PixelError` and `ShapeError`, because `ShapeRejection` does
    not convert from `PixelError`, and `ShapeRejection` derives `Debug` for
    the assertions.
12. Fixture order per the workflow: write the AC4 shape test first, watch it
    fail to compile against today's infallible constructor, implement, watch
    it pass, then run the two AC4 mutations and confirm red, then restore.
    The three browser controls are written before their page edits and
    observed red on the unedited page. The AC3 and AC6 unit tests are
    written beside their rewrites. The AC9 test is written with the
    `SessionError::Shape` variant.

Rejected alternatives:

- A `DecodedFrame::try_new` beside an infallible `new`. It leaves the wrong
  shape constructible and the nitpick live. The story says refuse.
- An error that drops the samples. HLD 20's caller-owned-buffer rule says
  the buffer comes back, which is `ShapeRejection`.
- Deriving the profile status from `icc_profile` alone. It collapses D-30's
  element-alone presence test and changes the scan JSON for a present
  element projected as words.
- Refusing colour regions by name, round 1's answer. It is below the
  cornerstone floor the project holds, transcribed under Normative source,
  and the lead ruled it out.
- Computing the luminance in the page. The page holds no pixels, decision
  D3, and the recipe's stage 4 output is the process's to compute.
- A per-channel colour region window. D-29's route is one window over all
  three channels, and cornerstone applies one range to the colour image.
- Caching the parsed profile across frames of a file. `ColourRecipe::new`
  is per frame because decoded facts are per frame, the parse is bounded by
  `MAX_PROFILE_BYTES` at 16,384 bytes, and no measured cost is on record.
- Matching cornerstone's GPU path stride behaviour. It ends the fixture
  with a NaN window, transcribed under Normative source, and matching a NaN
  is not a target any tier rule asks for. The CPU path is the defined
  behaviour.

## Dependencies, write ownership and resources

Declared dependencies from the backlog row: F-209, F-213, F-224, F-239 and
F-240 are done. **F-274 integrates first** (D3): its plan rewrites
`copyWindow` in full and keeps `from: win.from` in the override branch at its
line 826, and this story's label edit is one line inside that rewritten body.
**F-271 integrates before this story** by its own S3 ruling
(`.claude/plans/F-271-design.md` lines 767 to 772): F-279's pixel-pipeline
sentence names `with_icc`, whose behaviour F-271's adoption branch could
change, so F-279 rebases on it. **F-279 lands before F-248 and F-263**
(DEF3's ruling): both write `measure.rs` and `page.html`
(F-248 names `REGION_SAMPLE_CAP` at `measure.rs:35` and page.html throughout,
F-263's D9 records F-279 joining its writers). F-245 is in progress,
carried from S47, and its plan's write set
(`.claude/plans/F-245-design.md` line 278) includes
`examples/folder-viewer/src/page.html`, the three user-facing documents and
`crates/ocelli-dicom/src/lib.rs`. F-279's page edits are confined to
`applyRegion`, the sentence constants and the copied word, which are
different regions of the file, so the merge is clean, and F-279's
`frame_open.rs` accessor is a different region of its file from F-245's
`lib.rs` export edits.

F-280, also S48, owns every window setter through one entry point and
explicitly carries pass 5 N1 and N6. Its write set overlaps this story's
`applyRegion` and `copyWindow`, and its own plan records the order
F-274, then F-279, then F-280. This story lands its edits first, and F-280
wraps them. Neither edits the other's controls.

**Coordinator actions this plan asks for, not writes of its own, SM8.** The
backlog row for F-279 is amended to remove "says by name that it does not
apply to a colour frame" and to say the tool windows a colour region by
luminance. F-248's plan is being told that its colour refusal rationale must
not rest on `region_extent`'s refusal at `measure.rs` 424 to 426, which this
story deletes.

Source-level dependencies: `ocelli-cache` already depends on `ocelli-pixel`
for the description types, and `tools/oracle` already depends on
`ocelli-cache` (`tools/oracle/Cargo.toml` line 19). No manifest changes are
needed, so the bindgen pins gate is not expected to move.

Files that cannot have concurrent writers, the corrected list per DEF3:
`examples/folder-viewer/src/measure.rs` (F-248, F-263, this story first),
`examples/folder-viewer/src/page.html` (F-202, F-246, F-247, F-263, F-275,
F-248, with F-274 integrated before all of them and F-280 after),
`README.md` and `examples/folder-viewer/src/use.html` (F-274, F-275, F-277,
F-248, F-245), `docs/lld/cache.md` (F-248, F-277, plus this story),
`crates/ocelli-dicom/src/lib.rs` (F-245),
`crates/ocelli-dicom/src/frame_open.rs` (no other S48 story names it),
`crates/ocelli-pixel/src/color.rs` (F-271 writes `icc.rs` and
`tests/icc.rs`, not `color.rs`, per its write set at F-271-design.md 1079
to 1088), `crates/ocelli-cache/src/image.rs` and its tests (no other S48
story names them), `crates/ocelli-wasm/src/session.rs` (no other S48 story
names it), `tools/oracle/src/produce_current.rs` (no other S48 story names
it), `examples/folder-viewer/tests/browser/colour.mjs` (F-274 edits its
345 to 348 assertion first, this story appends a new control),
`examples/folder-viewer/tests/browser/window.mjs` (this story only, F-274's
new file is `window-link.mjs`), `scripts/guards/catalogue.py` (shared,
conditional edits only, per the implement-feature rule that a new refusal
arrives with its claim). **`F-273-design.md` is never opened and is excluded
from every grep in this plan.**

Resources: no GPU, no corpus access, no `corpus/data` read, no browser
install beyond what `gate viewer-browser` already needs, no new dependency.
That gate needs its own existing prerequisites, a release build of the viewer
and `packages/core/dist` (`bin/ocelli.sh` line 70 and the gate body at 605
onward), and window.mjs's `ensureViewerBinary("release", true)` builds it.
The shipped wasm module does change, because `ocelli-wasm` depends on
`ocelli-cache` (`crates/ocelli-wasm/Cargo.toml` line 105), so
`bin/ocelli.sh wasm` runs in Verification and the recorded budget is not
moved unless the ceiling is hit, which a few hundred bytes will not be.

## Verification and evidence reuse

The changed commit boundary also requires the explicit target checks from
`/verify`, rebuilt against the final source:

```bash
wasm-pack build crates/ocelli-wasm --dev --target web --out-dir target/boundary-wasm
npx vitest run --config vitest.boundary.config.ts
```

Update `packages/core/src/boundary.wasm.test.ts`'s malformed success
fixtures at the sites currently around 438, 443, 450 and 482, and both grownLen/META success writes in its
address-reuse and copied-state/ring-growth tests (currently around 471 and
500). Preserve each original purpose with matching
metadata: 8 bytes is two monochrome pixels, empty buffers use a 0 by 0
extent where that existing no-op remains permitted, and the 64 MiB commit
uses a matching 4096 by 4096 monochrome extent. The oversized 1 by 1 cases
become explicit Shape refusals. Update the native `session.rs` test around
1663 to carry an agreeing 32-byte buffer for 2 by 4. Keep its 0 by 0 empty
case rather than accidentally imposing a new nonempty-frame rule.
The actual wasm suite additionally performs the overflow and valid draw,
malformed replacement, valid retry sequences through the generated exports
and public bulk adapter, covering both commit routes. It checks old pixels,
metadata, generation and cache visibility, plus single ticket consumption
and address reuse, rather than using native-only counters as a substitute.
`boundary.wasm.test.ts` joins the write set. F-202 and F-246 also write
`session.rs`, so its writer is serialized with this story.


Focused checks while iterating, reading each exit code from the command
itself:

```bash
bin/ocelli.sh check ocelli-cache
bin/ocelli.sh test  ocelli-cache
bin/ocelli.sh clippy ocelli-cache
bin/ocelli.sh check ocelli-dicom
bin/ocelli.sh clippy ocelli-dicom
bin/ocelli.sh check ocelli-pixel
bin/ocelli.sh test  ocelli-pixel
bin/ocelli.sh check ocelli-oracle
bin/ocelli.sh clippy ocelli-oracle
bin/ocelli.sh check ocelli-example-server
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh test  ocelli-wasm
bin/ocelli.sh check ocelli-volume
bin/ocelli.sh test  ocelli-volume
cargo test -p ocelli-folder-viewer
npm run lint
npm run typecheck
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate prose
bin/ocelli.sh gate guards
bin/ocelli.sh gate bindgen pins
bin/ocelli.sh wasm
```

Final profile once at the integration tree, after F-274, F-271 and F-245
have integrated and before F-248 and F-263. Evidence identity: the gate's
own printed control lines, the mutation record for AC4 and AC9, and the
catalogue probe ids. Evidence invalidates on any later change to
`applyRegion`, `copyWindow`, `windowWord`, `region_extent`'s colour arm,
`read_profile`, the `ColorTransform` depths field or `with_icc`, the
`DecodedFrame` constructor or its description arithmetic,
`commit_current_frame`'s shape check or `remember_frame`, each of which
re-runs the owning test. The existing ICC suites are the reused evidence
that the one-lookup rewrite and the depths cache are behaviour-identical,
and the scan JSON assertion at `tests/preview.rs` 8529 is the reused
evidence for the JSON surface. `bin/ocelli.sh wasm` re-measures the shipped
module against the recorded budget, and the budget file moves only if the
ceiling is hit, which is a design-plan decision and not a silent one. The
oracle's comparison verdict is expected not to move, and the `gate oracle`
run at integration is the observation that says so. No performance claim is
made, so no workload, release configuration or threshold is named beyond
the size budget above. AC1's, AC2's and AC8's RED observations are recorded
either way in the progress notes and reported to the coordinator, because a
hygiene story that finds nothing to fix is a finding, not a silence.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. The luminance is computed in the local
  process, which is where the pixels already are, and the page receives two
  numbers and a count
- Render-loop allocation: none. The shape check is a length comparison at
  construction, the colour region walk is a bounded request-time path with
  the same band scratch the ROI path uses, and the page edits are event
  handlers
- unsafe: none
- Tier A (WebGPU): n/a. No GPU feature is touched. The palette ICC arm's GPU
  route stays refused as it is today
- Tier B (WebGL2): n/a, same reason
- Tier C (CPU): full. The region window, its colour luminance walk, the
  colour recipe, the decoded tier and the committed tier all run on the CPU
  route, and the region walk reuses the band scratch that route already
  pre-sizes

All three rows are answered. Nothing becomes unavailable and nothing quietly
differs by tier, which is D-07's honesty rule.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| browser | AC1, the linked target's corner carries `manual` after a copied region window | `examples/folder-viewer/tests/browser/window.mjs`, new control, run by `bin/ocelli.sh gate viewer-browser` |
| browser | AC2, the colour region window derives one window from Rec. 709 luminance and applies it to all three channels, with the hand-computed greys | `examples/folder-viewer/tests/browser/colour.mjs`, new control, same gate |
| browser | AC8, the undrawable frame's pinned sentence and its absent request | `examples/folder-viewer/tests/browser/window.mjs`, new control with the new fixture, same gate |
| unit | AC3, the three-way profile status through one accessor, with the present-but-empty case | A unit test module in `examples/folder-viewer/src/colour.rs`, with `tests/preview.rs` 8529 and the ICC suites as the behaviour receipts |
| unit | AC4 and AC5, the shape, description, plane and overflow refusals and their agreeing controls, hand-computed lengths from the description rules at `stored_pixel.rs` 127 to 135 and 289 to 303 and `native.rs` 298 to 307 | `crates/ocelli-cache/tests/shape.rs`, one file |
| unit | AC6, the depths cached once at `with_icc` and matching the hand-computed declared depths | `crates/ocelli-pixel/src/color.rs` test module, with `tests/icc.rs` 922 and 998 as the behaviour receipts |
| unit | AC9, the committed tier's admit refusal for both wrong counts and the agreeing shapes | `crates/ocelli-wasm/src/session.rs` test module, beside `commit_stored` |
| regression | AC7, the existing window, held, tile, linked and colour controls stay green | The existing `viewer-browser` files, unchanged |

`fixture` is the category for the AC2 hand computation: the RGB region's
per-pixel luminance and the derived centre and width are hand-computed from
the coefficients cornerstone transcribes, and the greys follow from
C.11.2.1.2.1's LINEAR over 0 to 255, computed in the plan against the tree's
own `apply_window` and byte rounding. The AC4 lengths are hand-computed from
the tree's transcriptions of PS3.3 C.7.6.3.1.2, and the plan states plainly
that no copy of PS3.3 or PS3.5 was read. No geometry arithmetic is
introduced, so no 18.3-style geometry fixture is claimed.

## Parity surface covered

`docs/hld/B-parity-surface.md` has no per-capability rows, only the summary
table at lines 22 to 31. The nearest row is "Tool classes, about 63, 25
manipulation and utility". This story claims no parity row. The region
window tool row is not claimed, and F-213's plan already records the centre
and floor divergences from cornerstone's rule. What this story does is move
the colour region FROM a recorded departure TO the cornerstone behaviour,
transcribed under Normative source with lines: the colour arm of
`getLuminanceFromRegion`, the stride-4 scalar data, the
`calculateMinMaxMean` walk and the single `voiRange` applied to the image.
The value domain maps cornerstone's `scalarData` to Ocelli's stage 4 display
RGB, stated as a decision rather than a measurement. No new divergence is
claimed measured, and none is claimed bit-exact: the luminance coefficients
are transcribed, the window derivation stays Ocelli's own rule, and the
oracle's colour rows are class two, whose verdicts are not re-baselined by a
viewer-side change.

**Named difference from cornerstone 5.8.2, DEF1.** Ocelli matches
cornerstone's CPU rendering path, the path whose `useRGBA: true` load makes
the stride-4 luminance walk correct. Cornerstone's own default GPU path
loads three bytes per pixel, walks four, and on the 2 by 2 rgb-region
fixture reads `(10, 20, 30)`, then `(100, 50, 10)`, then `(30, 200, 100)`,
then out of bounds, and ends with `min: NaN, max: NaN, mean: NaN` and a NaN
window, as transcribed with the reads under Normative source. Ocelli's
colour region window is measurably better than that path on this fixture,
because it produces the finite window the CPU path produces. The README
says "as cornerstone3D 5.8.2's CPU rendering path does", naming the path,
and the divergence is a named difference of the reference, not an Ocelli
defect.

**Named difference from cornerstone 5.8.2, SM2.** Cornerstone applies no ICC
profile. Ocelli's stage 4 RGB is after the profile, D-30, so on an image
whose profile is in the applied subset a region drag derives its luminance
window from profiled RGB where cornerstone derives it from device RGB, and
the two windows differ. That is the D-30 disposition applied to a new
surface, stated in README beside the colour region sentence.

## Deviations

None. The colour luminance route follows D-29's existing per-channel colour
window and D-30's existing profile disposition, the shape refusal follows
HLD 20, and no new `D-NN` row is needed and none is drafted.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/cache.md`: the `DecodedFrame` row and a short paragraph on the
  shape refusal, `ShapeError`, `ShapeRejection` and the returned buffer, the
  S5 sentence that the description is the decoded output's layout, with the
  encapsulated JPEG YBR_FULL_422 example, and the committed tier's
  admit-time shape rule with the `SessionError::Shape` name. F-248 and
  F-277 also write this file, per DEF3, so the edits are appends to
  different sections.
- `docs/lld/pixel-pipeline.md`: the ICC read path note, one lookup through
  `icc_profile_element`, and the palette depths cached at `with_icc`. F-271
  lands first and F-279 rebases, per its S3.
- `docs/lld/public-api.md`: the `DecodedFrame::new` signature, the new
  `ocelli-dicom` accessor and the new `SessionError` variant.

No LLD file documents the `/region` route or `region_extent` today
(`grep -ln 'region_extent' docs/lld/*.md` this session returns nothing), so
the colour luminance walk's permanent record is this plan and the README
sentence, and the three files above are the whole LLD write set.

## User-facing documentation impact

`/implement-feature` section 7 updates all three documents F-245's plan
names, `README.md`, `examples/folder-viewer/src/use.html` and
`examples/folder-viewer/src/more.html`:

- `README.md` line 370 to 371, the linked window sentence: gains that a
  copied region window reads `manual` in the target, because the region was
  measured on the source image's pixels.
- `README.md` lines 437 to 438, the corner-word enumeration: gains the same
  linked behaviour beside the `region` and `manual` words it already lists.
- `README.md` lines 440 to 451, the region window paragraph: gains that a
  region window on a colour image derives its window from Rec. 709
  luminance of the display RGB over the rectangle and applies that one
  window to all three channels, as cornerstone3D 5.8.2's CPU rendering path
  does, and that an applied ICC profile is part of that RGB, so a profiled
  image windows differently from cornerstone, which applies no profile. It
  also adjusts the "least to the greatest modality value" sentence to name
  the colour case.
- `examples/folder-viewer/src/use.html` line 778, the stage 4 sentence: the
  D-29 per-channel colour window sentence gains the region-on-colour
  behaviour, because that is where the Use book describes the colour route.
  Round 1 named lines 275 and 778 for the region tool, and that was wrong:
  275 is the library-build sentence and describes no region behaviour,
  verified with grep this session.
- `examples/folder-viewer/src/more.html`: no change. Verified with grep this
  session: its `region` hits are two `role="region"` wrappers, an overlay
  plane sentence and the ROI statistics paragraph, none of which describes
  the region window tool or the linked label.

The search for every name the story adds, removes or changes covers
`region window`, `colour`, `linked`, `read_profile`, `with_icc` and
`DecodedFrame`. Only `region window`, `colour` and `linked` appear in
user-facing prose, at the README lines above.

## Open questions

None. Round 1's two questions were closed by the lead's rulings: question 1
by D1, which makes the defect live and names the repair, and question 2 by
S3, which names the literal arm, adds the depths cache, and leaves
`inspect_json` alone. Round 2's one exclusion, the committed tier, is
closed by SM7's ruling and is now item 6 of Scope with AC9. Round 3's SM6
is closed by AC8 with its reachability trace. The F-213 region rule stays
as F-213 recorded it. The luminance precision is decided under What the
specification does not cover, item 4.

Preserve the operator's answers here when they are given, with where they
were said.

## Coordinator test placement amendment, 2026-11-18

The colour-region public-route controls live in the new
`examples/folder-viewer/tests/colour_region.rs`, with the existing
`tests/measure.rs` retained as an adjacent regression suite. The committed-tier
AC9 controls use the new public-API integration test
`crates/ocelli-wasm/tests/committed_shape_independent.rs` beside the existing
session unit tests. The latter migrate two legacy fixtures: an arbitrary
four-byte commit uses an agreeing one-pixel extent, and a partial-f32 commit
now expects the planned early Shape refusal. The valid contentless selected
commit keeps its no-cache expectation.

Colour-route coverage also includes both palette depth readings and an
applied gamma-one ICC profile. The ICC routing control checks independently
specified integer intervals. The existing pixel ICC fixtures still own the
precise transform arithmetic. No tolerance, product signature or numbered
acceptance criterion changes. Per-pixel versus final-extreme rounding is
source-inspection evidence, since monotone rounding commutes with finite min
and max. It is not a claimed behavioral mutation discriminator.

The additional `examples/folder-viewer/src/page-region.test.ts` controls
execute the actual extracted page functions at the protocol seam. They pin
both drawable kinds, refusal ordering, region provenance on copies and stale
held-result suppression. Actual pointer, HTTP, pixel and canvas acceptance
remain in the browser controls, which these unit tests do not replace.

## Coordinator pending-region ownership amendment, 2026-11-18

A real region drag uses retained painted geometry. If a newer drawable image
is selected but has not published, that rectangle must not be sent with the
new image's file/frame identity. After the existing selected-image absence
and undrawable checks, `applyRegion` discards the gesture while
`displayedImage(vp) !== currentImage(vp)`, before changing windowChoice,
loading the library or requesting region extrema. The loading selection and
last committed window remain. The undrawable notice still precedes this
guard, preserving AC8. Once the selected image publishes, a fresh gesture
uses that image and the ordinary region path.

Add a real browser combination holding the exact selected drawable file/frame
preview while another image remains physically painted. Observe both
identities and actual armed region geometry, require zero region requests
and unchanged windowChoice, then release and await the new paint. A second
gesture must send the new file/frame identity and successfully commit its
region window. Unit controls additionally exercise the early return before
any choice/library/request work. Independent review precedes implementation.
No luminance arithmetic, window ownership rule, tolerance or gate changes.

Independent review additionally requires the rectangle to capture its painted
image and viewport load token at pointer-down. The end handler passes that
owner into `applyRegion`, which rejects a changed image or token before any
choice or request. This also rejects publication during an armed gesture and
an intervening reload of the same image object. Capture the request generation
before awaiting the library and recheck before requesting extrema, so a source
change during library loading cannot send stale coordinates. The undrawable
notice still wins before all owner checks. Browser coverage includes both a
fully pending gesture and publication before pointer-up, then a successful
fresh gesture on the newly painted image.
